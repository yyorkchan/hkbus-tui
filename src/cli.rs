//! Argument grammar. Parsing is pure; nothing here touches the network.

use crate::stop_match::{Selector, parse_selector};
use clap::{Parser, Subcommand};
use std::time::Duration;

#[derive(Parser, Debug)]
#[command(name = "hkbus", version, about = "Hong Kong bus next-arrival board")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Cmd>,

    /// Route number, e.g. 1A
    pub route: Option<String>,

    /// Stop: a seq number (12) or part of the stop name (黃大仙)
    pub stop: Option<String>,

    /// Print JSON instead of a board
    #[arg(long, global = true)]
    pub json: bool,

    /// How many predictions to show
    #[arg(long, global = true, default_value_t = 3)]
    pub limit: usize,

    /// Show English names
    #[arg(long, global = true)]
    pub en: bool,
}

#[derive(Subcommand, Debug)]
pub enum Cmd {
    /// Refresh the board every interval until Ctrl-C
    Watch {
        route: String,
        stop: Option<String>,
        #[arg(long, default_value = "30s")]
        every: String,
    },
    /// List the numbered stops of a route
    Stops { route: String },
    /// Search routes across KMB, LWB and CTB
    Routes { query: Option<String> },
    /// Manage saved stops
    Pin {
        #[command(subcommand)]
        sub: PinCmd,
    },
}

#[derive(Subcommand, Debug)]
pub enum PinCmd {
    /// Save the stop a route should default to
    Add {
        route: String,
        stop: String,
        /// Which direction, when the stop matches in both: outbound or inbound
        #[arg(long)]
        dir: Option<String>,
    },
    /// List saved stops
    Ls,
    /// Forget a saved stop by route
    Rm { route: String },
}

/// What the user asked for, fully resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Board {
        route: String,
        stop: Option<Selector>,
    },
    Watch {
        route: String,
        stop: Option<Selector>,
        every: Duration,
    },
    Stops {
        route: String,
    },
    Routes {
        query: Option<String>,
    },
    PinAdd {
        route: String,
        stop: Selector,
        direction: Option<crate::model::Direction>,
    },
    PinList,
    PinRemove {
        route: String,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum CliError {
    NoRoute,
    BadInterval(String),
    BadDirection(String),
}

impl std::fmt::Display for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CliError::NoRoute => {
                write!(f, "no route given — try: hkbus 1A, or hkbus routes <query>")
            }
            CliError::BadInterval(raw) => write!(f, "bad interval \"{raw}\" — use 30s or 2m"),
            CliError::BadDirection(raw) => {
                write!(f, "bad direction \"{raw}\" — use outbound or inbound")
            }
        }
    }
}

impl Cli {
    pub fn action(self) -> Result<Action, CliError> {
        match self.command {
            None => {
                let route = self.route.ok_or(CliError::NoRoute)?;
                Ok(Action::Board {
                    route,
                    stop: self.stop.as_deref().map(parse_selector),
                })
            }
            Some(Cmd::Watch { route, stop, every }) => Ok(Action::Watch {
                route,
                stop: stop.as_deref().map(parse_selector),
                every: parse_interval(&every)?,
            }),
            Some(Cmd::Stops { route }) => Ok(Action::Stops { route }),
            Some(Cmd::Routes { query }) => Ok(Action::Routes { query }),
            Some(Cmd::Pin { sub }) => match sub {
                PinCmd::Add { route, stop, dir } => Ok(Action::PinAdd {
                    route,
                    stop: parse_selector(&stop),
                    direction: dir.as_deref().map(parse_direction).transpose()?,
                }),
                PinCmd::Ls => Ok(Action::PinList),
                PinCmd::Rm { route } => Ok(Action::PinRemove { route }),
            },
        }
    }
}

/// `outbound` / `inbound` -> a direction. `O` / `I` also work.
pub fn parse_direction(input: &str) -> Result<crate::model::Direction, CliError> {
    match input.trim().to_lowercase().as_str() {
        "outbound" | "out" | "o" => Ok(crate::model::Direction::Outbound),
        "inbound" | "in" | "i" => Ok(crate::model::Direction::Inbound),
        other => Err(CliError::BadDirection(other.to_string())),
    }
}

/// `30s`, `90s`, `2m` -> a duration. A bare number is rejected on purpose.
pub fn parse_interval(input: &str) -> Result<Duration, CliError> {
    let bad = || CliError::BadInterval(input.to_string());
    let trimmed = input.trim();
    let (digits, multiplier) = if let Some(rest) = trimmed.strip_suffix('s') {
        (rest, 1)
    } else if let Some(rest) = trimmed.strip_suffix('m') {
        (rest, 60)
    } else {
        return Err(bad());
    };
    let value: u64 = digits.parse().map_err(|_| bad())?;
    if value == 0 {
        return Err(bad());
    }
    let seconds = value.checked_mul(multiplier).ok_or_else(bad)?;
    Ok(Duration::from_secs(seconds))
}
