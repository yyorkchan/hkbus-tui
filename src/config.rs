//! Saved stops, in one human-editable JSON file.

use crate::model::{Direction, Operator, Route, Stop};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A route + direction + stop the user cares about.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pin {
    pub operator: Operator,
    pub route: String,
    pub direction: Direction,
    pub service_type: String,
    pub stop_id: String,
    pub stop_seq: u32,
    pub stop_name_tc: String,
    pub stop_name_en: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub pins: Vec<Pin>,
}

impl Config {
    /// The pin a bare `hkbus 1A` should use, if any.
    pub fn pinned_stop(&self, route: &str) -> Option<&Pin> {
        let wanted = route.trim().to_uppercase();
        self.pins
            .iter()
            .find(|pin| pin.route.to_uppercase() == wanted)
    }

    /// The pin that answers for this exact route, if there is one.
    pub fn pinned_stop_for(&self, route: &Route) -> Option<&Pin> {
        self.pins.iter().find(|pin| {
            pin.operator == route.operator
                && pin.direction == route.direction
                && pin.service_type == route.service_type
                && pin.route.eq_ignore_ascii_case(&route.route)
        })
    }

    /// Add or replace the pin for a route + operator + direction.
    pub fn pin(&mut self, route: &Route, stop: &Stop, seq: u32) {
        self.pins.retain(|pin| {
            !(pin.operator == route.operator
                && pin.route.eq_ignore_ascii_case(&route.route)
                && pin.direction == route.direction
                && pin.service_type == route.service_type)
        });
        self.pins.push(Pin {
            operator: route.operator,
            route: route.route.clone(),
            direction: route.direction,
            service_type: route.service_type.clone(),
            stop_id: stop.id.clone(),
            stop_seq: seq,
            stop_name_tc: stop.name_tc.clone(),
            stop_name_en: stop.name_en.clone(),
        });
    }

    pub fn unpin(&mut self, route: &str) -> bool {
        let wanted = route.trim().to_uppercase();
        let before = self.pins.len();
        self.pins.retain(|pin| pin.route.to_uppercase() != wanted);
        self.pins.len() != before
    }
}

/// Keep only the routes some pin points at. No matching pin, no narrowing.
///
/// A route number can be pinned for two operators at once (KMB 2 and CTB 2 are
/// different buses), so every matching pin gets to keep its own route.
pub fn routes_with_pins<'a>(routes: &'a [Route], pins: &[Pin]) -> Vec<&'a Route> {
    let kept: Vec<&Route> = routes
        .iter()
        .filter(|route| {
            pins.iter().any(|pin| {
                pin.operator == route.operator
                    && pin.direction == route.direction
                    && route.route.eq_ignore_ascii_case(&pin.route)
            })
        })
        .collect();
    // A pin for a route that no longer exists must not hide everything.
    if kept.is_empty() {
        routes.iter().collect()
    } else {
        kept
    }
}

pub fn config_path() -> PathBuf {
    std::env::var_os("HKBUS_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::catalog::config_dir().join("config.json"))
}

/// A missing or unreadable file is an empty config, not an error.
pub fn load(path: &std::path::Path) -> Config {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|body| serde_json::from_str(&body).ok())
        .unwrap_or_default()
}

pub fn save(path: &std::path::Path, config: &Config) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let body = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
    std::fs::write(path, body).map_err(|e| format!("{}: {e}", path.display()))
}
