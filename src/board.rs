//! Turning arrival predictions into rows a person can read.

use crate::model::Eta;
use jiff::Timestamp;

/// Predictions further in the past than this are treated as stale and dropped.
const STALE_SECONDS: i64 = 60;

/// One row of the board: how many minutes, and when that is.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub minutes: i64,
    pub at: Timestamp,
    pub remark_tc: Option<String>,
    pub remark_en: Option<String>,
}

/// The board for one route at one stop.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    pub rows: Vec<Row>,
}

impl Board {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// Sort predictions earliest-first, drop stale ones, and turn them into rows.
///
/// Minutes are floored and never negative: a bus that was due 30 seconds ago is
/// arriving now, not minus one minute.
pub fn board(etas: &[Eta], now: Timestamp) -> Board {
    let now_sec = now.as_second();
    let mut rows: Vec<Row> = etas
        .iter()
        .filter_map(|eta| {
            let secs = eta.at.as_second() - now_sec;
            if secs < -STALE_SECONDS {
                return None;
            }
            Some(Row {
                minutes: secs.max(0) / 60,
                at: eta.at,
                remark_tc: eta.remark_tc.clone(),
                remark_en: eta.remark_en.clone(),
            })
        })
        .collect();
    rows.sort_by_key(|row| row.at);
    Board { rows }
}
