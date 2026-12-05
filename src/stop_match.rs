//! Choosing which stop of a route the user meant.

use crate::model::RouteStop;
use crate::provider::Error;

/// What the user typed after the route: a seq number or part of a stop name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Selector {
    Seq(u32),
    Name(String),
}

/// All digits means a seq, anything else means a name.
pub fn parse_selector(input: &str) -> Selector {
    let trimmed = input.trim();
    if !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit()) {
        if let Ok(seq) = trimmed.parse::<u32>() {
            return Selector::Seq(seq);
        }
    }
    Selector::Name(trimmed.to_string())
}

/// The stops of one route that the selector matches.
///
/// A name selector matches case-insensitively anywhere in either the Chinese or
/// the English name, so both "黃大仙" and "wong tai" find the same stop.
pub fn select_stops<'a>(stops: &'a [RouteStop], selector: &Selector) -> Vec<&'a RouteStop> {
    match selector {
        Selector::Seq(seq) => stops.iter().filter(|s| s.seq == *seq).collect(),
        Selector::Name(needle) => {
            let needle = needle.trim().to_lowercase();
            if needle.is_empty() {
                return Vec::new();
            }
            stops
                .iter()
                .filter(|s| {
                    s.stop.name_tc.to_lowercase().contains(&needle)
                        || s.stop.name_en.to_lowercase().contains(&needle)
                })
                .collect()
        }
    }
}

/// Fill in names when the selector needs them, then select.
///
/// A name selector is meaningless against the id-only stop list that a
/// route-stop payload returns, so this is the only correct entry point.
pub fn resolve_matches<P: crate::provider::Provider + Sync + ?Sized>(
    provider: &P,
    stops: &mut [RouteStop],
    selector: &Selector,
    now: jiff::Timestamp,
) -> Vec<(u32, crate::model::Stop)> {
    if matches!(selector, Selector::Name(_)) {
        crate::provider::fill_names_any(provider, stops, now);
    }
    select_stops(stops, selector)
        .into_iter()
        .map(|route_stop| (route_stop.seq, route_stop.stop.clone()))
        .collect()
}

/// The error to report when nothing matched.
pub fn no_match(selector: &Selector) -> Error {
    match selector {
        Selector::Seq(seq) => Error::NoMatch(format!("no stop at seq {seq} on this route")),
        Selector::Name(name) => {
            Error::NoMatch(format!("no stop matching \"{name}\" on this route"))
        }
    }
}
