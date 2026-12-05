//! The only place that talks to the network.

use std::time::Duration;

/// Anything that can fetch a URL body.
pub trait Http {
    fn get(&self, url: &str) -> Result<String, HttpError>;
}

#[derive(Debug)]
pub enum HttpError {
    Status(u16),
    Transport(String),
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HttpError::Status(code) => write!(f, "HTTP {code}"),
            HttpError::Transport(message) => write!(f, "network error: {message}"),
        }
    }
}

/// The real transport: a blocking agent with a hard timeout.
pub struct UreqHttp {
    pub timeout: Duration,
}

impl UreqHttp {
    pub fn new(timeout: Duration) -> Self {
        Self { timeout }
    }
}

impl Http for UreqHttp {
    fn get(&self, url: &str) -> Result<String, HttpError> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(self.timeout))
            .user_agent("hkbus-tui")
            .build()
            .into();
        match agent.get(url).call() {
            Ok(mut response) => response
                .body_mut()
                .read_to_string()
                .map_err(|e| HttpError::Transport(e.to_string())),
            Err(ureq::Error::StatusCode(code)) => Err(HttpError::Status(code)),
            Err(e) => Err(HttpError::Transport(e.to_string())),
        }
    }
}
