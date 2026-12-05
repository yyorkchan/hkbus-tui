use serde::{Deserialize, Serialize};

/// A franchised operator that publishes arrival predictions.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Operator {
    /// KMB and LWB share one API and one stop id space.
    #[serde(rename = "KMB")]
    Kmb,
    #[serde(rename = "CTB")]
    Ctb,
}

impl Operator {
    pub fn label(self) -> &'static str {
        match self {
            Operator::Kmb => "KMB",
            Operator::Ctb => "CTB",
        }
    }
}

impl std::fmt::Display for Operator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// Which way round a route is being travelled.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Direction {
    #[serde(rename = "O")]
    Outbound,
    #[serde(rename = "I")]
    Inbound,
}

impl Direction {
    pub fn code(self) -> &'static str {
        match self {
            Direction::Outbound => "O",
            Direction::Inbound => "I",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "O" => Some(Direction::Outbound),
            "I" => Some(Direction::Inbound),
            _ => None,
        }
    }

    pub fn other(self) -> Self {
        match self {
            Direction::Outbound => Direction::Inbound,
            Direction::Inbound => Direction::Outbound,
        }
    }
}

/// A route number in one direction, as a rider recognises it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Route {
    pub operator: Operator,
    pub route: String,
    pub direction: Direction,
    pub service_type: String,
    pub orig_tc: String,
    pub orig_en: String,
    pub dest_tc: String,
    pub dest_en: String,
}

impl Route {
    pub fn orig(&self, en: bool) -> &str {
        if en { &self.orig_en } else { &self.orig_tc }
    }

    pub fn dest(&self, en: bool) -> &str {
        if en { &self.dest_en } else { &self.dest_tc }
    }
}

/// A boarding point with an operator-issued id and a bilingual name.
///
/// Names are filled in by a stop lookup: a route-stop payload has ids only.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Stop {
    pub id: String,
    pub name_tc: String,
    pub name_en: String,
}

impl Stop {
    pub fn name(&self, en: bool) -> &str {
        if en && !self.name_en.is_empty() {
            &self.name_en
        } else {
            &self.name_tc
        }
    }

    pub fn is_named(&self) -> bool {
        !self.name_tc.is_empty() || !self.name_en.is_empty()
    }
}

/// A stop at a 1-indexed position within one route + direction.
#[derive(Clone, Debug)]
pub struct RouteStop {
    pub seq: u32,
    pub stop: Stop,
}

/// A single predicted arrival time.
#[derive(Clone, Debug)]
pub struct Eta {
    pub at: jiff::Timestamp,
    pub remark_tc: Option<String>,
    pub remark_en: Option<String>,
}
