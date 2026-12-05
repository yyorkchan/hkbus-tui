//! KMB and LWB: one API, one stop id space.

use crate::http::Http;
use crate::model::{Direction, Eta, Operator, Route, RouteStop, Stop};
use crate::provider::{Cached, Error, Provider, envelope_data, optional_field, text_field};
use jiff::Timestamp;

const BASE: &str = "https://data.etabus.gov.hk/v1/transport/kmb";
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
        Operator::Kmb
    }

    fn routes(&self, now: Timestamp) -> Result<Vec<Route>, Error> {
        let body = self
            .cached
            .get(&format!("{BASE}/route/"), "kmb-routes", now)?;
        parse_routes(&body)
    }

    fn route_stops(&self, route: &Route, now: Timestamp) -> Result<Vec<RouteStop>, Error> {
        let url = format!(
            "{BASE}/route-stop/{}/{}/{}",
            route.route,
            word(route.direction),
            route.service_type
        );
        let key = format!(
            "kmb-route-stop-{}-{}-{}",
            route.route,
            word(route.direction),
            route.service_type
        );
        let body = self.cached.get(&url, &key, now)?;
        parse_route_stops(&body)
    }

    fn stop(&self, id: &str, now: Timestamp) -> Result<Stop, Error> {
        let url = format!("{BASE}/stop/{id}");
        let body = self.cached.get(&url, &format!("kmb-stop-{id}"), now)?;
        parse_stop(&body)
    }

    fn etas(
        &self,
        route: &Route,
        stop: &Stop,
        seq: u32,
        _now: Timestamp,
    ) -> Result<Vec<Eta>, Error> {
        let url = format!(
            "{BASE}/eta/{}/{}/{}",
            stop.id, route.route, route.service_type
        );
        let body = self.cached.fetch(&url)?;
        parse_etas(&body, route.direction, seq)
    }
}

fn word(direction: Direction) -> &'static str {
    match direction {
        Direction::Outbound => "outbound",
        Direction::Inbound => "inbound",
    }
}

/// The whole route list: one entry per route + direction + service type.
pub fn parse_routes(body: &str) -> Result<Vec<Route>, Error> {
    let data = envelope_data(body)?;
    let items = data
        .as_array()
        .ok_or_else(|| Error::Parse("KF route list is not an array".to_string()))?;
    Ok(items
        .iter()
        .map(|item| Route {
            operator: Operator::Kmb,
            route: text_field(item, "route"),
            direction: Direction::from_code(&text_field(item, "bound"))
                .unwrap_or(Direction::Outbound),
            service_type: text_field(item, "service_type"),
            orig_tc: text_field(item, "orig_tc"),
            orig_en: text_field(item, "orig_en"),
            dest_tc: text_field(item, "dest_tc"),
            dest_en: text_field(item, "dest_en"),
        })
        .collect())
}

pub fn parse_route_stops(body: &str) -> Result<Vec<RouteStop>, Error> {
    let data = envelope_data(body)?;
    let items = data
        .as_array()
        .ok_or_else(|| Error::Parse("route-stop is not an array".to_string()))?;
    let mut stops: Vec<RouteStop> = items
        .iter()
        .map(|item| RouteStop {
            seq: text_field(item, "seq").parse().unwrap_or(0),
            stop: Stop {
                id: text_field(item, "stop"),
                ..Stop::default()
            },
        })
        .collect();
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

/// The endpoint returns every direction and seq at the stop, so filter hard.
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
