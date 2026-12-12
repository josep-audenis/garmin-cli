use std::{io, path::PathBuf};

use super::KEY_PAGE;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "Garmin rejected the API key. It may be mistyped, expired or deleted. Create a new one at {KEY_PAGE}"
    )]
    KeyRejected,
    #[error("Garmin is limiting requests. Try again in about {}.", duration(*wait))]
    RateLimited { wait: u64 },
    #[error("Garmin answered HTTP {status} for {path}{}", detail.as_deref().map(|d| format!(": {d}")).unwrap_or_default())]
    Status {
        status: u16,
        path: String,
        detail: Option<String>,
    },
    #[error("the request to Garmin failed: {0}")]
    Network(#[from] ureq::Error),
    #[error("Garmin's token service sent something that is not an access token")]
    NotAToken,
    #[error(
        "Garmin rejected the request. It may not know the sport `{0}`. Names look like running or trail_running"
    )]
    Sport(String),
    #[error("Garmin sent something unexpected for {path}: {source}")]
    Unexpected {
        path: String,
        source: serde_json::Error,
    },
    #[error("cannot use {}: {source}", path.display())]
    State { path: PathBuf, source: io::Error },
    #[error("the base URL must be one of Garmin's Personal API hosts")]
    BaseUrl,
}

/// Rounds up, so that waiting this long is always enough.
pub fn duration(seconds: u64) -> String {
    match seconds {
        0..=1 => "1 second".into(),
        2..=119 => format!("{seconds} seconds"),
        120..=7200 => format!("{} minutes", seconds.div_ceil(60)),
        _ => format!("{} hours", seconds.div_ceil(3600)),
    }
}
