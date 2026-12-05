//! Rendering a board as text. Pure: no I/O, no clock beyond `Fmt::now`.

use crate::board::Board;
use crate::model::{Operator, Route, RouteStop, Stop};
use jiff::Timestamp;
use unicode_width::UnicodeWidthStr;

/// Hong Kong has kept UTC+8 with no daylight saving since 1979, so wall-clock
/// times are derived arithmetically instead of from a timezone database.
const HKT_OFFSET_SECONDS: i64 = 8 * 3600;

const RULE: &str = "────────────────────────────────";

/// How to render.
#[derive(Clone, Debug)]
pub struct Fmt {
    pub limit: usize,
    pub en: bool,
    pub color: bool,
    /// The instant the predictions were fetched; the footer reports it.
    pub now: Timestamp,
}

impl Default for Fmt {
    fn default() -> Self {
        Self {
            limit: 3,
            en: false,
            color: false,
            now: Timestamp::now(),
        }
    }
}

/// `12:04` in Hong Kong wall-clock time.
pub fn hhmm(at: Timestamp) -> String {
    let seconds = (at.as_second() + HKT_OFFSET_SECONDS).rem_euclid(86_400);
    format!("{:02}:{:02}", seconds / 3600, (seconds % 3600) / 60)
}

/// `3 分`, or `即將到站` at zero.
pub fn format_minutes(minutes: i64, fmt: &Fmt) -> String {
    if minutes <= 0 {
        if fmt.en {
            "arriving".to_string()
        } else {
            "即將到站".to_string()
        }
    } else if fmt.en {
        format!("{minutes} min")
    } else {
        format!("{minutes} 分")
    }
}

/// The board as it appears on screen.
pub fn format_board(route: &Route, stop: &Stop, board: &Board, fmt: &Fmt) -> String {
    let mut out = String::new();
    let route_label = if fmt.color {
        format!("\u{1b}[1m{}\u{1b}[0m", route.route)
    } else {
        route.route.clone()
    };
    out.push_str(&format!(
        "{route_label}  {} → {}\n",
        route.orig(fmt.en),
        route.dest(fmt.en)
    ));

    let stop_name = if stop.is_named() {
        stop.name(fmt.en).to_string()
    } else {
        format!("#{}", stop.id)
    };
    out.push_str(&format!(
        "{stop_name} · {}\n{RULE}\n",
        route.operator.label()
    ));

    if board.is_empty() {
        if fmt.en {
            out.push_str("  no estimate\n");
        } else {
            out.push_str("  沒有預報\n");
        }
    } else {
        for row in board.rows.iter().take(fmt.limit) {
            let minutes = format_minutes(row.minutes, fmt);
            out.push_str(&format!("{:>7}  {}\n", minutes, hhmm(row.at)));
            if let Some(remark) = remark(row, fmt) {
                out.push_str(&format!("         {remark}\n"));
            }
        }
    }

    let fetched = if fmt.en {
        format!("fetched {}", hhmm(fmt.now))
    } else {
        format!("更新於 {}", hhmm(fmt.now))
    };
    out.push_str(&format!("{fetched} · {}", route.operator.label()));
    out
}

fn remark<'a>(row: &'a crate::board::Row, fmt: &Fmt) -> Option<&'a str> {
    let value = if fmt.en {
        row.remark_en.as_deref()
    } else {
        row.remark_tc.as_deref()
    }?;
    let value = value.trim();
    if value.is_empty() { None } else { Some(value) }
}

/// The numbered stop list for a route.
pub fn format_stops(route: &Route, stops: &[RouteStop], fmt: &Fmt) -> String {
    let name_width = stops
        .iter()
        .map(|s| UnicodeWidthStr::width(s.stop.name_tc.as_str()))
        .max()
        .unwrap_or(0)
        .min(16);
    let seq_width = stops
        .iter()
        .map(|s| s.seq.to_string().len())
        .max()
        .unwrap_or(1);

    let mut out = format!(
        "{}  {} → {}  ({} stops)\n{RULE}\n",
        route.route,
        route.orig(fmt.en),
        route.dest(fmt.en),
        stops.len()
    );
    for route_stop in stops {
        let pad =
            name_width.saturating_sub(UnicodeWidthStr::width(route_stop.stop.name_tc.as_str()));
        out.push_str(&format!(
            "{:>width$}  {}{}  {}\n",
            route_stop.seq,
            route_stop.stop.name_tc,
            " ".repeat(pad + 2),
            route_stop.stop.name_en,
            width = seq_width
        ));
    }
    out.pop();
    out
}

/// A machine-readable stop list, so `--json` never emits prose.
pub fn format_stops_json(stops: &[RouteStop]) -> String {
    let stops: Vec<serde_json::Value> = stops
        .iter()
        .map(|route_stop| {
            serde_json::json!({
                "seq": route_stop.seq,
                "id": route_stop.stop.id,
                "name_tc": route_stop.stop.name_tc,
                "name_en": route_stop.stop.name_en,
            })
        })
        .collect();
    serde_json::json!({ "stops": stops }).to_string()
}

/// A machine-readable board, one object per route+stop.
pub fn format_json(route: &Route, stop: &Stop, board: &Board) -> String {
    let etas: Vec<serde_json::Value> = board
        .rows
        .iter()
        .map(|row| {
            serde_json::json!({
                "minutes": row.minutes,
                "at": row.at.to_string(),
                "remark_tc": row.remark_tc,
                "remark_en": row.remark_en,
            })
        })
        .collect();
    serde_json::json!({
        "route": route.route,
        "operator": operator_label(route.operator),
        "direction": route.direction.code(),
        "service_type": route.service_type,
        "orig_tc": route.orig_tc,
        "dest_tc": route.dest_tc,
        "stop": {
            "id": stop.id,
            "name_tc": stop.name_tc,
            "name_en": stop.name_en,
        },
        "etas": etas,
    })
    .to_string()
}

fn operator_label(operator: Operator) -> &'static str {
    operator.label()
}
