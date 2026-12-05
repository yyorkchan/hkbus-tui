//! CTB: its own API shape and its own stop ids.

use crate::http::Http;
use crate::model::{Direction, Eta, Operator, Route, RouteStop, Stop};
use crate::provider::{
    Cached, Error, Provider, STOP_TTL, envelope_data, optional_field, text_field,
};
use jiff::Timestamp;

const BASE: &str = "https://rt.data.gov.hk/v2/transport/citybus";
const TTL: std::time::Duration = crate::provider::CATALOG_TTL;

pub struct Client<H: Http> {
    pub cached: Cached<H>,
}

impl<H: Http> Client<H> {
    pub fn new(http: H, cache_dir: std::path::PathBuf) -> Self {
        Self {
            cached: Cached {
                http,
                cache_dir,
                ttl: TTL,
            },
        }
    }
}

impl<H: Http + Sync> Provider for Client<H> {
    fn operator(&self) -> Operator {
        Operator::Ctb
    }

    /// CTB publishes one entry per route with no direction, so both directions
    /// are derived from the same origin/destination pair.
    fn routes(&self, now: Timestamp) -> Result<Vec<Route>, Error> {
        let body = self
            .cached
            .get(&format!("{BASE}/route/CTB"), "ctb-routes", now)?;
        parse_routes(&body)
    }

    fn route_stops(&self, route: &Route, now: Timestamp) -> Result<Vec<RouteStop>, Error> {
        let word = match route.direction {
            Direction::Outbound => "outbound",
            Direction::Inbound => "inbound",
        };
        let url = format!("{BASE}/route-stop/CTB/{}/{word}", route.route);
        let key = format!("ctb-route-stop-{}-{word}", route.route);
        let body = self.cached.get(&url, &key, now)?;
        parse_route_stops(&body)
    }

    fn stop(&self, id: &str, now: Timestamp) -> Result<Stop, Error> {
        let url = format!("{BASE}/stop/{id}");
        let body = self
            .cached
            .get_with_ttl(&url, &format!("ctb-stop-{id}"), STOP_TTL, now)?;
        parse_stop(&body)
    }

    fn etas(
        &self,
        route: &Route,
        stop: &Stop,
        seq: u32,
        _now: Timestamp,
    ) -> Result<Vec<Eta>, Error> {
        let url = format!("{BASE}/eta/CTB/{}/{}", stop.id, route.route);
        let body = self.cached.fetch(&url)?;
        parse_etas(&body, route.direction, seq)
    }
}

pub fn parse_routes(body: &str) -> Result<Vec<Route>, Error> {
    let data = envelope_data(body)?;
    let items = data
        .as_array()
        .ok_or_else(|| Error::Parse("CTB route list is not an array".to_string()))?;
    let mut routes = Vec::with_capacity(items.len() * 2);
    for item in items {
        let orig_tc = text_field(item, "orig_tc");
        let orig_en = text_field(item, "orig_en");
        let dest_tc = text_field(item, "dest_tc");
        let dest_en = text_field(item, "dest_en");
        let route = text_field(item, "route");
        routes.push(Route {
            operator: Operator::Ctb,
            route: route.clone(),
            direction: Direction::Outbound,
            service_type: "1".to_string(),
            orig_tc: orig_tc.clone(),
            orig_en: orig_en.clone(),
            dest_tc: dest_tc.clone(),
            dest_en: dest_en.clone(),
        });
        routes.push(Route {
            operator: Operator::Ctb,
            route,
            direction: Direction::Inbound,
            service_type: "1".to_string(),
            orig_tc: dest_tc,
            orig_en: dest_en,
            dest_tc: orig_tc,
            dest_en: orig_en,
        });
    }
    Ok(routes)
}

pub fn parse_route_stops(body: &str) -> Result<Vec<RouteStop>, Error> {
    let data = envelope_data(body)?;
    let items = data
        .as_array()
        .ok_or_else(|| Error::Parse("route-stop is not an array".to_string()))?;
    let mut stops: Vec<RouteStop> = items
        .iter()
        .map(|item| {
            let raw_seq = text_field(item, "seq");
            let seq = raw_seq
                .parse::<u32>()
                .map_err(|_| Error::Parse(format!("bad seq \"{raw_seq}\" in route-stop")))?;
            Ok(RouteStop {
                seq,
                stop: Stop {
                    id: text_field(item, "stop"),
                    ..Stop::default()
                },
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    stops.sort_by_key(|s| s.seq);
    Ok(stops)
}

pub fn parse_stop(body: &str) -> Result<Stop, Error> {
    let data = envelope_data(body)?;
    let id = text_field(&data, "stop");
    if id.is_empty() {
        return Err(Error::Parse("stop lookup returned no id".to_string()));
    }
    Ok(Stop {
        id,
        name_tc: text_field(&data, "name_tc"),
        name_en: text_field(&data, "name_en"),
    })
}

pub fn parse_etas(body: &str, direction: Direction, seq: u32) -> Result<Vec<Eta>, Error> {
    let data = envelope_data(body)?;
    let items = data
        .as_array()
        .ok_or_else(|| Error::Parse("eta list is not an array".to_string()))?;
    items
        .iter()
        .filter(|item| text_field(item, "dir") == direction.code())
        .filter(|item| text_field(item, "seq").parse::<u32>() == Ok(seq))
        .map(|item| {
            let raw = text_field(item, "eta");
            Ok(Eta {
                at: raw
                    .parse::<Timestamp>()
                    .map_err(|e| Error::Parse(format!("bad eta \"{raw}\": {e}")))?,
                remark_tc: optional_field(item, "rmk_tc"),
                remark_en: optional_field(item, "rmk_en"),
            })
        })
        .collect()
}
