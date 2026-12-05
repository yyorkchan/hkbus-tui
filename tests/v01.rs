//! v0.1 acceptance: the ten behaviours agreed before any product code.

use clap::Parser;
use hkbus_tui::board::board;
use hkbus_tui::cli::{Action, Cli, CliError, parse_interval};
use hkbus_tui::config::{self, Config};
use hkbus_tui::format::{Fmt, format_board, format_json, format_stops};
use hkbus_tui::http::{Http, HttpError};
use hkbus_tui::model::{Direction, Eta, Operator, Route, Stop};
use hkbus_tui::provider::{Cached, Error, ctb, kmb};
use hkbus_tui::stop_match::{Selector, parse_selector, select_stops};
use std::sync::Mutex;
use std::time::Duration;

fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap()
}

fn at(s: &str) -> jiff::Timestamp {
    s.parse().unwrap()
}

fn route_1a() -> Route {
    Route {
        operator: Operator::Kmb,
        route: "1A".to_string(),
        direction: Direction::Outbound,
        service_type: "1".to_string(),
        orig_tc: "中環 (港澳碼頭)".to_string(),
        orig_en: "CENTRAL (MACAU FERRY)".to_string(),
        dest_tc: "竹園邨".to_string(),
        dest_en: "CHUK YUEN ESTATE".to_string(),
    }
}

fn stop_ngau_tau_kok() -> Stop {
    Stop {
        id: "52AE04E9C3E77BE1".to_string(),
        name_tc: "牛頭角下邨".to_string(),
        name_en: "LOWER NGAU TAU KOK ESTATE".to_string(),
    }
}

/// 1. `hkbus 1A 12` becomes a board request for seq 12.
#[test]
fn route_and_seq_parse_to_a_board() {
    let cli = Cli::try_parse_from(["hkbus", "1A", "12"]).unwrap();
    assert_eq!(
        cli.action().unwrap(),
        Action::Board {
            route: "1A".to_string(),
            stop: Some(Selector::Seq(12)),
        }
    );
}

/// 2. `hkbus 1A` carries no stop; the pin decides, and parsing stays pure.
#[test]
fn a_bare_route_parses_to_a_board_without_a_stop() {
    let cli = Cli::try_parse_from(["hkbus", "1A"]).unwrap();
    assert_eq!(
        cli.action().unwrap(),
        Action::Board {
            route: "1A".to_string(),
            stop: None,
        }
    );
}

/// 3. A saved pin answers for a bare route.
#[test]
fn a_bare_route_uses_the_pinned_stop() {
    let mut cfg = Config::default();
    cfg.pin(&route_1a(), &stop_ngau_tau_kok(), 12);
    let pinned = cfg.pinned_stop("1A").expect("pin exists");
    assert_eq!(pinned.stop_seq, 12);
    assert_eq!(pinned.stop_id, "52AE04E9C3E77BE1");
    assert!(cfg.pinned_stop("1B").is_none());
}

/// 4. Stops are selected by seq or by a case-insensitive piece of the name.
#[test]
fn stops_are_selected_by_seq_or_name() {
    let mut stops = kmb::parse_route_stops(&fixture("kmb-route-stop-1A-outbound.json")).unwrap();
    assert_eq!(stops.len(), 35);
    // route-stop payloads carry no names; names come from a stop lookup.
    stops[11].stop = kmb::parse_stop(&fixture("kmb-stop.json")).unwrap();
    assert_eq!(parse_selector("12"), Selector::Seq(12));
    assert_eq!(
        parse_selector("黃大仙"),
        Selector::Name("黃大仙".to_string())
    );

    let by_seq = select_stops(&stops, &Selector::Seq(12));
    assert_eq!(by_seq.len(), 1);
    assert_eq!(by_seq[0].seq, 12);

    let by_name = select_stops(&stops, &Selector::Name("ngau tau kok".to_string()));
    assert_eq!(by_name.len(), 1);
    assert_eq!(by_name[0].stop.id, "52AE04E9C3E77BE1");

    assert!(select_stops(&stops, &Selector::Name("nowhere".to_string())).is_empty());
}

/// 5. Rows are earliest-first and counted from `now`.
#[test]
fn board_sorts_by_time_and_counts_minutes() {
    let now = at("2026-12-05T12:00:00+08:00");
    let etas = vec![
        Eta {
            at: at("2026-12-05T12:11:00+08:00"),
            remark_tc: None,
            remark_en: None,
        },
        Eta {
            at: at("2026-12-05T12:03:00+08:00"),
            remark_tc: None,
            remark_en: None,
        },
        Eta {
            at: at("2026-12-05T12:18:00+08:00"),
            remark_tc: None,
            remark_en: None,
        },
    ];
    let b = board(&etas, now);
    let minutes: Vec<i64> = b.rows.iter().map(|r| r.minutes).collect();
    assert_eq!(minutes, vec![3, 11, 18]);
}

/// 6. A prediction 90s in the past is gone; 30s in the past is "arriving".
#[test]
fn board_drops_stale_rows_and_clamps_arriving_to_zero() {
    let now = at("2026-12-05T12:00:00+08:00");
    let etas = vec![
        Eta {
            at: at("2026-12-05T11:58:30+08:00"),
            remark_tc: None,
            remark_en: None,
        },
        Eta {
            at: at("2026-12-05T11:59:30+08:00"),
            remark_tc: None,
            remark_en: None,
        },
    ];
    let b = board(&etas, now);
    assert_eq!(b.rows.len(), 1);
    assert_eq!(b.rows[0].minutes, 0);
}

/// 7. No predictions is a stated fact, not an empty screen.
#[test]
fn an_empty_board_says_no_estimate() {
    let now = at("2026-12-05T12:00:00+08:00");
    let b = board(&[], now);
    assert!(b.is_empty());
    let fmt = Fmt {
        limit: 3,
        en: false,
        color: false,
        now,
    };
    let text = format_board(&route_1a(), &stop_ngau_tau_kok(), &b, &fmt);
    assert!(text.contains("沒有預報"), "{text}");
}

/// 8. A bare route with no pin prints the numbered stop list, not a dead end.
#[test]
fn format_stops_numbers_every_stop() {
    let mut stops = kmb::parse_route_stops(&fixture("kmb-route-stop-1A-outbound.json")).unwrap();
    // route-stop payloads carry no names; names come from a stop lookup.
    stops[11].stop = kmb::parse_stop(&fixture("kmb-stop.json")).unwrap();
    let now = at("2026-12-05T12:00:00+08:00");
    let fmt = Fmt {
        limit: 3,
        en: false,
        color: false,
        now,
    };
    let text = format_stops(&route_1a(), &stops, &fmt);
    assert!(text.contains("35"), "{text}");
    assert!(text.contains("牛頭角下邨"), "{text}");
    assert!(text.lines().count() >= 35, "{}", text.lines().count());
}

/// 9. JSON output keeps a shape scripts can rely on.
#[test]
fn json_output_has_a_stable_shape() {
    let now = at("2026-12-05T12:00:00+08:00");
    let etas = vec![Eta {
        at: at("2026-12-05T12:03:00+08:00"),
        remark_tc: Some("最後班次".to_string()),
        remark_en: Some("Final Bus".to_string()),
    }];
    let b = board(&etas, now);
    let json: serde_json::Value =
        serde_json::from_str(&format_json(&route_1a(), &stop_ngau_tau_kok(), &b)).unwrap();

    assert_eq!(json["route"], "1A");
    assert_eq!(json["operator"], "KMB");
    assert_eq!(json["direction"], "O");
    assert_eq!(json["stop"]["id"], "52AE04E9C3E77BE1");
    assert_eq!(json["etas"][0]["minutes"], 3);
    assert_eq!(json["etas"][0]["remark_en"], "Final Bus");
}

/// 10. Recorded operator payloads parse, and predictions are filtered by
///     direction and seq rather than trusted wholesale.
#[test]
fn operator_payloads_parse_and_filter() {
    let kmb_stop = kmb::parse_stop(&fixture("kmb-stop.json")).unwrap();
    assert_eq!(kmb_stop.name_tc, "牛頭角下邨");

    let kmb_etas =
        kmb::parse_etas(&fixture("kmb-eta-1A-seq12.json"), Direction::Outbound, 12).unwrap();
    assert_eq!(kmb_etas.len(), 1);
    assert_eq!(kmb_etas[0].remark_en.as_deref(), Some("Final Bus"));

    let ctb_route_stops =
        ctb::parse_route_stops(&fixture("ctb-route-stop-2-outbound.json")).unwrap();
    assert_eq!(ctb_route_stops.len(), 33);
    assert_eq!(ctb_route_stops[0].seq, 1);

    let ctb_json = fixture("ctb-eta-2.json");
    let inbound = ctb::parse_etas(&ctb_json, Direction::Inbound, 34).unwrap();
    assert_eq!(inbound.len(), 2);
    let outbound = ctb::parse_etas(&ctb_json, Direction::Outbound, 1).unwrap();
    assert_eq!(outbound.len(), 1);

    let ctb_stop = ctb::parse_stop(&fixture("ctb-stop-003155.json")).unwrap();
    assert_eq!(ctb_stop.name_tc, "西灣河 (嘉亨灣)");
}

/// 11. Repeated reads inside the TTL never touch the network.
#[test]
fn a_cache_hit_avoids_the_network() {
    let http = CountingHttp::new(vec![("u".to_string(), Ok("body".to_string()))]);
    let dir = temp_dir("hit");
    let cached = Cached {
        http,
        cache_dir: dir.clone(),
        ttl: Duration::from_secs(3600),
    };
    let now = at("2026-12-05T12:00:00+08:00");
    assert_eq!(cached.get("u", "k", now).unwrap(), "body");
    assert_eq!(cached.get("u", "k", now).unwrap(), "body");
    assert_eq!(cached.http.calls(), 1, "second read must hit the cache");
    let _ = std::fs::remove_dir_all(dir);
}

/// 12. Past the TTL the data is refetched.
#[test]
fn an_expired_cache_entry_is_refetched() {
    let http = CountingHttp::new(vec![
        ("u".to_string(), Ok("first".to_string())),
        ("u".to_string(), Ok("second".to_string())),
    ]);
    let dir = temp_dir("expiry");
    let cached = Cached {
        http,
        cache_dir: dir.clone(),
        ttl: Duration::from_secs(0),
    };
    let now = at("2026-12-05T12:00:00+08:00");
    assert_eq!(cached.get("u", "k", now).unwrap(), "first");
    assert_eq!(cached.get("u", "k", now).unwrap(), "second");
    assert_eq!(cached.http.calls(), 2);
    let _ = std::fs::remove_dir_all(dir);
}

/// 13. An operator failure is reported, named, and never papered over with an
///     empty board.
#[test]
fn a_failed_fetch_is_reported() {
    let http = CountingHttp::new(vec![("u".to_string(), Err(HttpError::Status(500)))]);
    let dir = temp_dir("fail");
    let cached = Cached {
        http,
        cache_dir: dir.clone(),
        ttl: Duration::from_secs(0),
    };
    let err: Error = cached
        .get("u", "k", at("2026-12-05T12:00:00+08:00"))
        .unwrap_err();
    assert!(err.to_string().contains("500"), "{err}");
    let _ = std::fs::remove_dir_all(dir);
}

/// 14. `watch` defaults to 30s and intervals are parsed, not guessed.
#[test]
fn watch_interval_defaults_and_parses() {
    let cli = Cli::try_parse_from(["hkbus", "watch", "1A"]).unwrap();
    assert_eq!(
        cli.action().unwrap(),
        Action::Watch {
            route: "1A".to_string(),
            stop: None,
            every: Duration::from_secs(30),
        }
    );
    assert_eq!(parse_interval("15s").unwrap(), Duration::from_secs(15));
    assert_eq!(parse_interval("2m").unwrap(), Duration::from_secs(120));
    assert!(parse_interval("30").is_err());
}

/// 15. No arguments is an error with a usage hint, not a panic.
#[test]
fn no_arguments_is_a_usage_error() {
    let cli = Cli::try_parse_from(["hkbus"]).unwrap();
    assert_eq!(cli.action(), Err(CliError::NoRoute));
}

/// 16. The config round-trips through one JSON file.
#[test]
fn config_round_trips() {
    let dir = temp_dir("config");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.json");

    let mut cfg = Config::default();
    cfg.pin(&route_1a(), &stop_ngau_tau_kok(), 12);
    config::save(&path, &cfg).unwrap();

    let loaded = config::load(&path);
    let pin = loaded.pinned_stop("1A").expect("pin survived the write");
    assert_eq!(pin.stop_name_tc, "牛頭角下邨");

    let mut loaded = loaded;
    assert!(loaded.unpin("1A"));
    assert!(loaded.pinned_stop("1A").is_none());
    let _ = std::fs::remove_dir_all(dir);
}

/// 17. A pin narrows the work to its own operator and direction, so a bare
///     route never prints the opposite direction's stop list.
#[test]
fn a_pin_narrows_the_routes() {
    use hkbus_tui::config::narrow_to_pin;

    let mut cfg = Config::default();
    cfg.pin(&route_1a(), &stop_ngau_tau_kok(), 12);
    let pin = cfg.pinned_stop("1A").unwrap();

    let mut inbound = route_1a();
    inbound.direction = Direction::Inbound;
    inbound.orig_tc = "竹園邨".to_string();
    inbound.dest_tc = "中環 (港澳碼頭)".to_string();

    let both = vec![route_1a(), inbound];
    let narrowed = narrow_to_pin(&both, Some(pin));
    assert_eq!(narrowed.len(), 1, "only the pinned direction survives");
    assert_eq!(narrowed[0].direction, Direction::Outbound);

    // No pin at all: both directions are still shown.
    assert_eq!(narrow_to_pin(&both, None).len(), 2);
}

/// 18. `--json` never mixes human prose into the stream.
#[test]
fn json_stop_list_is_machine_readable() {
    let mut stops = kmb::parse_route_stops(&fixture("kmb-route-stop-1A-outbound.json")).unwrap();
    stops[11].stop = kmb::parse_stop(&fixture("kmb-stop.json")).unwrap();
    let json: serde_json::Value =
        serde_json::from_str(&hkbus_tui::format::format_stops_json(&stops)).unwrap();
    assert_eq!(json["stops"][11]["seq"], 12);
    assert_eq!(json["stops"][11]["name_tc"], "牛頭角下邨");
}

fn temp_dir(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("hkbus-test-{tag}-{}", std::process::id()))
}

struct CountingHttp {
    responses: Vec<(String, Result<String, HttpError>)>,
    seen: Mutex<usize>,
}

impl CountingHttp {
    fn new(responses: Vec<(String, Result<String, HttpError>)>) -> Self {
        Self {
            responses,
            seen: Mutex::new(0),
        }
    }

    fn calls(&self) -> usize {
        *self.seen.lock().unwrap()
    }
}

impl Http for CountingHttp {
    fn get(&self, _url: &str) -> Result<String, HttpError> {
        let mut seen = self.seen.lock().unwrap();
        let idx = *seen;
        *seen += 1;
        match self.responses.get(idx) {
            Some((_, Ok(body))) => Ok(body.clone()),
            Some((_, Err(HttpError::Status(code)))) => Err(HttpError::Status(*code)),
            Some((_, Err(HttpError::Transport(msg)))) => Err(HttpError::Transport(msg.clone())),
            None => Err(HttpError::Transport("no canned response".to_string())),
        }
    }
}
