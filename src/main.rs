//! The board you actually see. Everything below is wiring: decisions live in the
//! library, so they can be tested without a terminal or a network.

use clap::Parser;
use hkbus_tui::board::board;
use hkbus_tui::cli::{Action, Cli, CliError};
use hkbus_tui::config::{self, Config};
use hkbus_tui::format::{Fmt, format_board, format_json, format_stops, format_stops_json};
use hkbus_tui::http::UreqHttp;
use hkbus_tui::model::{Direction, Operator, Route, Stop};
use hkbus_tui::provider::{self, Error, Provider, ctb, kmb};
use hkbus_tui::stop_match::{Selector, no_match, resolve_matches};
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(4);
const CLEAR_SCREEN: &str = "\u{1b}[2J\u{1b}[H";
const ROUTE_LIST_LIMIT: usize = 40;

enum AppError {
    Usage(String),
    Network(String),
    NotFound(String),
}

impl From<CliError> for AppError {
    fn from(err: CliError) -> Self {
        AppError::Usage(err.to_string())
    }
}

impl From<Error> for AppError {
    fn from(err: Error) -> Self {
        match err {
            Error::Http(_) | Error::Parse(_) => AppError::Network(err.to_string()),
            Error::NoMatch(_) | Error::UnknownRoute(_) => AppError::NotFound(err.to_string()),
        }
    }
}

fn main() {
    let cli = Cli::parse();
    let code = match run(cli) {
        Ok(()) => 0,
        Err(AppError::Usage(message)) => {
            eprintln!("hkbus: {message}");
            1
        }
        Err(AppError::Network(message)) => {
            eprintln!("hkbus: {message}");
            2
        }
        Err(AppError::NotFound(message)) => {
            eprintln!("hkbus: {message}");
            3
        }
    };
    std::process::exit(code);
}

/// Output is buffered and written in one go, because a closed pipe (`| head`)
/// is a normal way for a CLI to die and must not panic.
#[derive(Default)]
struct Out {
    buf: String,
}

impl Out {
    fn line(&mut self, text: &str) {
        self.buf.push_str(text);
        self.buf.push('\n');
    }

    fn blank(&mut self) {
        self.buf.push('\n');
    }

    /// Writes what has been produced. Returns `false` when the reader has gone
    /// away, which is a signal for `watch` to stop rather than spin.
    fn flush(&mut self) -> Result<bool, AppError> {
        if self.buf.is_empty() {
            return Ok(true);
        }
        let stdout = std::io::stdout();
        let mut handle = stdout.lock();
        let result = handle
            .write_all(self.buf.as_bytes())
            .and_then(|()| handle.flush());
        self.buf.clear();
        match result {
            Ok(()) => Ok(true),
            Err(err) if err.kind() == std::io::ErrorKind::BrokenPipe => Ok(false),
            Err(err) => Err(AppError::Usage(format!("cannot write output: {err}"))),
        }
    }
}

struct App {
    kmb: kmb::Client<UreqHttp>,
    ctb: ctb::Client<UreqHttp>,
    config: Config,
    config_path: PathBuf,
    fmt: Fmt,
    json: bool,
}

fn run(cli: Cli) -> Result<(), AppError> {
    let json = cli.json;
    let fmt = Fmt {
        limit: cli.limit,
        en: cli.en,
        color: std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none(),
        now: jiff::Timestamp::now(),
    };
    let action = cli.action()?;

    let cache_dir = hkbus_tui::catalog::cache_dir();
    let config_path = config::config_path();
    let mut app = App {
        kmb: kmb::Client::new(UreqHttp::new(TIMEOUT), cache_dir.clone()),
        ctb: ctb::Client::new(UreqHttp::new(TIMEOUT), cache_dir),
        config: config::load(&config_path),
        config_path,
        fmt,
        json,
    };
    let mut out = Out::default();

    let result = match action {
        Action::Board { route, stop } => app.show(&route, stop.as_ref(), &mut out),
        Action::Watch { route, stop, every } => app.watch(&route, stop.as_ref(), every, &mut out),
        Action::Stops { route } => app.stops(&route, &mut out),
        Action::Routes { query } => app.routes(query.as_deref(), &mut out),
        Action::PinAdd {
            route,
            stop,
            direction,
        } => app.pin_add(&route, &stop, direction, &mut out),
        Action::PinList => {
            app.list_pins(&mut out);
            Ok(())
        }
        Action::PinRemove { route } => app.pin_remove(&route, &mut out),
    };

    // Whatever the outcome, show what was produced: an ambiguity listing is only
    // useful if it reaches the terminal before the error does.
    match out.flush() {
        Ok(_) => result,
        Err(flush_error) => result.and(Err(flush_error)),
    }
}

impl App {
    fn provider_for(&self, operator: Operator) -> &(dyn Provider + Sync) {
        match operator {
            Operator::Kmb => &self.kmb,
            Operator::Ctb => &self.ctb,
        }
    }

    /// Routes whose number matches, in every direction and from every operator.
    fn resolve_routes(&self, number: &str) -> Result<Vec<Route>, AppError> {
        let now = jiff::Timestamp::now();
        let mut matches: Vec<Route> = self
            .kmb
            .routes(now)?
            .into_iter()
            .chain(self.ctb.routes(now)?)
            .filter(|route| route.route.eq_ignore_ascii_case(number.trim()))
            .collect();
        matches.sort_by(|a, b| {
            a.route
                .len()
                .cmp(&b.route.len())
                .then(a.route.cmp(&b.route))
                .then(a.operator.label().cmp(b.operator.label()))
                .then(a.direction.code().cmp(b.direction.code()))
        });
        if matches.is_empty() {
            return Err(AppError::NotFound(
                Error::UnknownRoute(number.to_string()).to_string(),
            ));
        }
        Ok(matches)
    }

    fn show(
        &mut self,
        number: &str,
        selector: Option<&Selector>,
        out: &mut Out,
    ) -> Result<(), AppError> {
        let routes = self.resolve_routes(number)?;
        // Pins already answer "which direction?", so only their routes are shown.
        let pinned = config::routes_with_pins(&routes, &self.config.pins);
        let mut printed = false;
        for route in pinned {
            printed |= self.show_one(route, selector, out)?;
        }
        if !printed {
            return Err(AppError::NotFound(match selector {
                Some(selector) => no_match(selector).to_string(),
                None => format!("no board for {number}"),
            }));
        }
        Ok(())
    }

    /// Returns whether anything was printed for this route.
    fn show_one(
        &self,
        route: &Route,
        selector: Option<&Selector>,
        out: &mut Out,
    ) -> Result<bool, AppError> {
        // Reference lookups can take seconds on a cold cache, so the clock that
        // counts the minutes is read after them, not before.
        let now = jiff::Timestamp::now();
        let fmt = Fmt {
            now,
            ..self.fmt.clone()
        };
        let provider = self.provider_for(route.operator);
        let mut stops = provider.route_stops(route, now)?;

        let chosen: Vec<(u32, Stop)> = match selector {
            Some(selector) => resolve_matches(provider, &mut stops, selector, now),
            None => match self.pinned_stop_of(route) {
                Some((seq, stop_id)) => stops
                    .iter()
                    .filter(|route_stop| route_stop.stop.id == stop_id || route_stop.seq == seq)
                    .map(|route_stop| (route_stop.seq, route_stop.stop.clone()))
                    .collect(),
                // No pin, or a pin whose stop has left the route: show the list.
                None => Vec::new(),
            },
        };

        if chosen.is_empty() {
            if selector.is_some() {
                return Ok(false);
            }
            provider::fill_names(provider, &mut stops, now);
            if self.json {
                out.line(&format_stops_json(&stops));
                return Ok(true);
            }
            out.line(&format_stops(route, &stops, &fmt));
            out.line("");
            out.line(&format!(
                "下一步 / next: hkbus {} <seq>   例: hkbus {} 1",
                route.route, route.route
            ));
            return Ok(true);
        }

        for (seq, mut stop) in chosen {
            if !stop.is_named() {
                stop = provider.stop(&stop.id, now)?;
            }
            let etas = provider.etas(route, &stop, seq, now)?;
            let board = board(&etas, now);
            if self.json {
                out.line(&format_json(route, &stop, &board));
            } else {
                out.line(&format_board(route, &stop, &board, &fmt));
                out.blank();
            }
        }
        Ok(true)
    }

    fn pinned_stop_of(&self, route: &Route) -> Option<(u32, String)> {
        self.config
            .pinned_stop_for(route)
            .map(|pin| (pin.stop_seq, pin.stop_id.clone()))
    }

    fn watch(
        &mut self,
        number: &str,
        selector: Option<&Selector>,
        every: Duration,
        out: &mut Out,
    ) -> Result<(), AppError> {
        loop {
            if !self.json {
                out.buf.push_str(CLEAR_SCREEN);
            }
            match self.show(number, selector, out) {
                Ok(()) => {}
                Err(AppError::Network(message)) => {
                    let line = if self.json {
                        serde_json::json!({ "error": message }).to_string()
                    } else {
                        format!(
                            "更新失敗 / refresh failed: {message} — retrying in {}s",
                            every.as_secs()
                        )
                    };
                    out.line(&line);
                }
                Err(other) => return Err(other),
            }
            if !out.flush()? {
                return Ok(());
            }
            std::thread::sleep(every);
        }
    }

    fn stops(&self, number: &str, out: &mut Out) -> Result<(), AppError> {
        let now = jiff::Timestamp::now();
        for route in self.resolve_routes(number)? {
            let provider = self.provider_for(route.operator);
            let mut stops = provider.route_stops(&route, now)?;
            provider::fill_names(provider, &mut stops, now);
            if self.json {
                out.line(&format_stops_json(&stops));
            } else {
                let fmt = Fmt {
                    now,
                    ..self.fmt.clone()
                };
                out.line(&format_stops(&route, &stops, &fmt));
                out.blank();
            }
        }
        Ok(())
    }

    fn routes(&self, query: Option<&str>, out: &mut Out) -> Result<(), AppError> {
        let now = jiff::Timestamp::now();
        let needle = query.unwrap_or("").trim().to_lowercase();
        let mut routes: Vec<Route> = self
            .kmb
            .routes(now)?
            .into_iter()
            .chain(self.ctb.routes(now)?)
            .filter(|route| {
                needle.is_empty()
                    || route.route.to_lowercase().contains(&needle)
                    || route.orig_tc.contains(&needle)
                    || route.dest_tc.contains(&needle)
                    || route.orig_en.to_lowercase().contains(&needle)
                    || route.dest_en.to_lowercase().contains(&needle)
            })
            .collect();
        routes.sort_by(|a, b| {
            a.route
                .len()
                .cmp(&b.route.len())
                .then(a.route.cmp(&b.route))
                .then(a.direction.code().cmp(b.direction.code()))
        });
        routes.dedup_by(|a, b| {
            a.route == b.route && a.direction == b.direction && a.operator == b.operator
        });
        if routes.is_empty() {
            return Err(AppError::NotFound(format!(
                "no route matching \"{}\"",
                query.unwrap_or("")
            )));
        }

        if self.json {
            let items: Vec<serde_json::Value> = routes
                .iter()
                .take(ROUTE_LIST_LIMIT)
                .map(|route| {
                    serde_json::json!({
                        "route": route.route,
                        "operator": route.operator.label(),
                        "direction": route.direction.code(),
                        "orig_tc": route.orig_tc,
                        "dest_tc": route.dest_tc,
                    })
                })
                .collect();
            out.line(&serde_json::json!({ "routes": items }).to_string());
            return Ok(());
        }

        for route in routes.iter().take(ROUTE_LIST_LIMIT) {
            out.line(&format!(
                "{:<5} {:<4} {}  {} → {}",
                route.route,
                route.operator.label(),
                route.direction.code(),
                route.orig(self.fmt.en),
                route.dest(self.fmt.en)
            ));
        }
        if routes.len() > ROUTE_LIST_LIMIT {
            out.line(&format!(
                "… and {} more — narrow the query",
                routes.len() - ROUTE_LIST_LIMIT
            ));
        }
        Ok(())
    }

    fn pin_add(
        &mut self,
        number: &str,
        selector: &Selector,
        direction: Option<Direction>,
        out: &mut Out,
    ) -> Result<(), AppError> {
        let now = jiff::Timestamp::now();
        let mut candidates: Vec<(Route, u32, Stop)> = Vec::new();
        for route in self.resolve_routes(number)? {
            if direction.is_some_and(|wanted| route.direction != wanted) {
                continue;
            }
            let provider = self.provider_for(route.operator);
            let mut stops = provider.route_stops(&route, now)?;
            for (seq, stop) in resolve_matches(provider, &mut stops, selector, now) {
                candidates.push((route.clone(), seq, stop));
            }
        }

        let (route, seq, stop) = match candidates.len() {
            1 => candidates.remove(0),
            0 => {
                return Err(AppError::NotFound(no_match(selector).to_string()));
            }
            _ => {
                for (route, seq, stop) in &candidates {
                    out.line(&format!(
                        "{} {} {} → {}  seq {} {}",
                        route.route,
                        route.operator.label(),
                        route.direction.code(),
                        route.dest(self.fmt.en),
                        seq,
                        stop.name(self.fmt.en)
                    ));
                }
                return Err(AppError::Usage(
                    "ambiguous: add --dir outbound|inbound, or use the seq number".to_string(),
                ));
            }
        };

        self.config.pin(&route, &stop, seq);
        config::save(&self.config_path, &self.config).map_err(AppError::Usage)?;
        out.line(&format!(
            "pinned {} {} seq {} {} → {}",
            route.route,
            route.operator.label(),
            seq,
            stop.name(self.fmt.en),
            self.config_path.display()
        ));
        Ok(())
    }

    fn list_pins(&self, out: &mut Out) {
        if self.json {
            let pins =
                serde_json::to_string(&self.config.pins).unwrap_or_else(|_| "[]".to_string());
            out.line(&format!("{{\"pins\":{pins}}}"));
            return;
        }
        if self.config.pins.is_empty() {
            out.line("no pins yet — hkbus pin add 1A 12");
            return;
        }
        for pin in &self.config.pins {
            let english = if pin.stop_name_en.is_empty() {
                String::new()
            } else {
                format!(" · {}", pin.stop_name_en)
            };
            out.line(&format!(
                "{:<5} {:<7} {}  seq {:<3} {}{}",
                pin.route,
                pin.operator.label(),
                pin.direction.code(),
                pin.stop_seq,
                pin.stop_name_tc,
                english
            ));
        }
    }

    fn pin_remove(&mut self, number: &str, out: &mut Out) -> Result<(), AppError> {
        if !self.config.unpin(number) {
            return Err(AppError::NotFound(format!("no pin for {number}")));
        }
        config::save(&self.config_path, &self.config).map_err(AppError::Usage)?;
        out.line(&format!("unpinned {number}"));
        Ok(())
    }
}
