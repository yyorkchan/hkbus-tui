//! Where cached reference data and the config file live.

use std::path::{Path, PathBuf};
use std::time::Duration;

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(fallback))
}

/// Where cached reference data lives.
pub fn cache_dir() -> PathBuf {
    std::env::var_os("HKBUS_CACHE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| xdg("XDG_CACHE_HOME", ".cache").join("hkbus"))
}

/// Config lives here.
pub fn config_dir() -> PathBuf {
    std::env::var_os("HKBUS_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| xdg("XDG_CONFIG_HOME", ".config").join("hkbus"))
}

/// Is `path` present and younger than `ttl`?
pub fn is_fresh(path: &Path, ttl: Duration, now: jiff::Timestamp) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    let Ok(since_epoch) = modified.duration_since(std::time::UNIX_EPOCH) else {
        return false;
    };
    let age = now.as_second() - since_epoch.as_secs() as i64;
    // A future mtime means the clock moved; refetch rather than trust it.
    age >= 0 && (age as u64) < ttl.as_secs()
}
