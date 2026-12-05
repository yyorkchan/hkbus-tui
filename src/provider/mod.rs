//! Operator adapters: turn each operator's JSON into our model.

pub mod ctb;
pub mod kmb;

use crate::catalog;
use crate::http::Http;
use crate::model::{Eta, Operator, Route, RouteStop, Stop};
use jiff::Timestamp;
use std::time::Duration;

/// Reference data ages slowly; predictions never age at all.
pub const CATALOG_TTL: Duration = Duration::from_secs(7 * 24 * 3600);
pub const STOP_TTL: Duration = Duration::from_secs(30 * 24 * 3600);

#[derive(Debug)]
pub enum Error {
    Http(String),
    Parse(String),
    NoMatch(String),
    UnknownRoute(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Http(message) => write!(f, "{message}"),
            Error::Parse(message) => write!(f, "unexpected response: {message}"),
            Error::NoMatch(message) => write!(f, "{message}"),
            Error::UnknownRoute(route) => write!(
                f,
                "unknown route \"{route}\" — supported operators are KMB, LWB and CTB"
            ),
        }
    }
}

/// One operator's read side.
pub trait Provider {
    fn operator(&self) -> Operator;
    fn routes(&self, now: Timestamp) -> Result<Vec<Route>, Error>;
    fn route_stops(&self, route: &Route, now: Timestamp) -> Result<Vec<RouteStop>, Error>;
    fn stop(&self, id: &str, now: Timestamp) -> Result<Stop, Error>;
    fn etas(&self, route: &Route, stop: &Stop, seq: u32, now: Timestamp)
    -> Result<Vec<Eta>, Error>;
}

/// A transport plus a cache directory. Everything a provider needs.
pub struct Cached<H: Http> {
    pub http: H,
    pub cache_dir: std::path::PathBuf,
    pub ttl: Duration,
}

impl<H: Http> Cached<H> {
    /// Read from the cache when it is fresh, otherwise fetch and remember.
    ///
    /// A cache write failure is not fatal: the body is still returned.
    pub fn get(&self, url: &str, cache_key: &str, now: Timestamp) -> Result<String, Error> {
        self.get_with_ttl(url, cache_key, self.ttl, now)
    }

    /// Reference data ages at different rates: stop names outlive stop orders.
    pub fn get_with_ttl(
        &self,
        url: &str,
        cache_key: &str,
        ttl: Duration,
        now: Timestamp,
    ) -> Result<String, Error> {
        let path = self.cache_dir.join(format!("{cache_key}.json"));
        if catalog::is_fresh(&path, ttl, now) {
            if let Ok(body) = std::fs::read_to_string(&path) {
                return Ok(body);
            }
        }
        let body = self.http.get(url).map_err(|e| Error::Http(e.to_string()))?;
        let _ = std::fs::create_dir_all(&self.cache_dir);
        let _ = std::fs::write(&path, &body);
        Ok(body)
    }

    /// Fetch with no caching at all. Predictions go through here.
    pub fn fetch(&self, url: &str) -> Result<String, Error> {
        self.http.get(url).map_err(|e| Error::Http(e.to_string()))
    }
}

/// Fill in stop names, a few lookups at a time. Names never change.
pub fn fill_names_any<P: Provider + Sync + ?Sized>(
    provider: &P,
    stops: &mut [RouteStop],
    now: Timestamp,
) {
    if stops.iter().all(|route_stop| route_stop.stop.is_named()) {
        return;
    }

    std::thread::scope(|scope| {
        for chunk in stops.chunks_mut(8) {
            scope.spawn(move || {
                for route_stop in chunk.iter_mut() {
                    if route_stop.stop.is_named() {
                        continue;
                    }
                    if let Ok(stop) = provider.stop(&route_stop.stop.id, now) {
                        route_stop.stop = stop;
                    }
                }
            });
        }
    });
}

/// Filler for callers that only have a `&dyn Provider`.
pub fn fill_names(provider: &(dyn Provider + Sync), stops: &mut [RouteStop], now: Timestamp) {
    fill_names_any(provider, stops, now)
}

/// Shared by both adapters: `{"data": ...}` is the only envelope either uses.
pub fn envelope_data(body: &str) -> Result<serde_json::Value, Error> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| Error::Parse(e.to_string()))?;
    value
        .get("data")
        .cloned()
        .ok_or_else(|| Error::Parse("missing \"data\"".to_string()))
}

/// Fields arrive as strings in some endpoints and numbers in others.
pub fn text_field(value: &serde_json::Value, key: &str) -> String {
    match value.get(key) {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        Some(serde_json::Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

/// An empty or absent remark is not a remark.
pub fn optional_field(value: &serde_json::Value, key: &str) -> Option<String> {
    let text = text_field(value, key);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}
