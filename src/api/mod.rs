//! Client for Garmin's Personal API. Imports nothing from the rest of the crate.
//!
//! Garmin does not publish its request limits, and a block can last for days. So requests are
//! sequential, the key is exchanged as rarely as possible, and a block is remembered between runs.

mod endpoints;
mod error;
pub mod models;
mod state;

use std::{
    fmt,
    path::PathBuf,
    thread::sleep,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ureq::{Agent, Body, http::Response};

pub use endpoints::{ActivityFilter, HRV_DAYS, SLEEP_DAYS, SUMMARY_DAYS, VO2MAX_DAYS, WEIGHT_DAYS};
pub use error::{Error, duration};
pub use state::write_private;
use state::{State, StateDir, Token};

pub const KEY_PAGE: &str = "https://connect.garmin.com/app/settings/personalApiToken";
pub const GLOBAL_HOST: &str = "https://personal.connectapi.garmin.com";
pub const CHINA_HOST: &str = "https://personal.connectapi.garmin.cn";
const TOKEN_PATH: &str = "/personalapitoken-service/personal-api/personal-api-key/token";

const MAX_BODY_BYTES: u64 = 100 * 1024 * 1024;
const MAX_RETRIES: u32 = 2;
const FIRST_BACKOFF: Duration = Duration::from_millis(500);
/// Renew a token this many seconds before it expires.
const EXPIRY_MARGIN: u64 = 5 * 60;
/// Longest wait, in seconds, that a command sits through instead of failing.
const MAX_WAIT: u64 = 60;
/// Seconds to leave Garmin alone when it does not say for how long.
const DEFAULT_BLOCK: u64 = 60 * 60;

/// An API key or access token. It cannot be displayed, and debug output hides it.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    /// `None` if the text is empty or could not be sent in a header.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        (!text.is_empty() && text.bytes().all(|b| b.is_ascii_graphic()))
            .then(|| Self(text.to_owned()))
    }

    /// Only for storing the secret. Never print it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

pub struct Client {
    http: Agent,
    base_url: String,
    key: Secret,
    fingerprint: String,
    state: StateDir,
    verbose: bool,
}

impl Client {
    /// `verbose` logs one line per request to stderr.
    pub fn new(
        base_url: &str,
        key: Secret,
        state_dir: PathBuf,
        verbose: bool,
    ) -> Result<Self, Error> {
        let base_url = base_url.trim_end_matches('/');
        if !is_allowed(base_url) {
            return Err(Error::BaseUrl);
        }
        let http = Agent::config_builder()
            .user_agent(concat!("garmin-cli/", env!("CARGO_PKG_VERSION")))
            .https_only(base_url.starts_with("https://"))
            .http_status_as_error(false)
            // A redirect could carry the key to another host.
            .max_redirects(0)
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_recv_body(Some(Duration::from_secs(120)))
            .build()
            .into();
        let digest = Sha256::digest(format!("{base_url}\0{}", key.0));
        Ok(Self {
            http,
            fingerprint: BASE64_URL_SAFE_NO_PAD.encode(digest),
            base_url: base_url.to_owned(),
            key,
            state: StateDir(state_dir),
            verbose,
        })
    }

    /// Gets an access token, which proves that Garmin accepts the key.
    pub fn authenticate(&self) -> Result<(), Error> {
        self.token(None).map(drop)
    }

    /// Seconds until the cached token expires, if there is one for this key.
    pub fn token_expires_in(&self) -> Option<u64> {
        let token = self.state.read().token?;
        (token.fingerprint == self.fingerprint)
            .then(|| token.expires_at.saturating_sub(now()))
            .filter(|&seconds| seconds > 0)
    }

    /// Seconds until requests may be sent again, if Garmin blocked us.
    pub fn blocked_for(&self) -> Option<u64> {
        let state = self.state.read();
        let until = state.token_blocked_until.max(state.data_blocked_until);
        Some(until.saturating_sub(now())).filter(|&seconds| seconds > 0)
    }

    /// Sends an authenticated `GET`. `path` must start with `/`. An empty body means no data.
    pub fn get(&self, path: &str, query: &[(String, String)]) -> Result<Vec<u8>, Error> {
        check_block(self.state.read().data_blocked_until)?;
        let mut token = self.token(None)?;
        let (mut retries, mut renewed, mut waited) = (0, false, false);
        loop {
            let reply = self.send("GET", path, || {
                self.http
                    .get(self.url(path))
                    .query_pairs(query.iter().map(|(k, v)| (k, v)))
                    .header("Accept", "application/json, */*;q=0.5")
                    .header("Authorization", format!("Bearer {}", token.0))
                    .call()
            });
            match reply {
                Ok(reply) => match reply.status {
                    200..=299 => return Ok(reply.body),
                    401 if !renewed => {
                        renewed = true;
                        token = self.token(Some(&token))?;
                        continue;
                    }
                    401 => return Err(Error::KeyRejected),
                    429 => match reply.wait() {
                        Some(wait) if wait <= MAX_WAIT && !waited => {
                            waited = true;
                            sleep(Duration::from_secs(wait));
                            continue;
                        }
                        wait => {
                            let wait = wait.unwrap_or(DEFAULT_BLOCK);
                            let _lock = self.state.lock()?;
                            let mut state = self.state.read();
                            state.data_blocked_until = now().saturating_add(wait);
                            self.state.write(&state)?;
                            return Err(Error::RateLimited { wait });
                        }
                    },
                    502..=504 if retries < MAX_RETRIES => {}
                    _ => return Err(reply.into_error(path)),
                },
                Err(ureq::Error::Io(_) | ureq::Error::ConnectionFailed)
                    if retries < MAX_RETRIES => {}
                Err(e) => return Err(e.into()),
            }
            sleep(FIRST_BACKOFF * 2u32.pow(retries));
            retries += 1;
        }
    }

    /// The cached token, or a new one. `rejected` is a token that Garmin no longer accepts.
    fn token(&self, rejected: Option<&Secret>) -> Result<Secret, Error> {
        let cached = |state: &State| {
            let token = state.token.as_ref()?;
            (token.fingerprint == self.fingerprint
                && token.expires_at > now() + EXPIRY_MARGIN
                && Some(&token.access_token) != rejected)
                .then(|| token.access_token.clone())
        };
        if let Some(token) = cached(&self.state.read()) {
            return Ok(token);
        }

        // Another process may have exchanged the key, or been blocked, while we waited.
        let _lock = self.state.lock()?;
        let mut state = self.state.read();
        if let Some(token) = cached(&state) {
            return Ok(token);
        }
        check_block(state.token_blocked_until)?;

        // Never retried: failed exchanges seem to count towards the limit too.
        let reply = self.send("POST", TOKEN_PATH, || {
            self.http
                .post(self.url(TOKEN_PATH))
                .header("Authorization", format!("ApiKey {}", self.key.0))
                .send_empty()
        })?;
        if reply.status == 429 || reply.retry_in_seconds().is_some() {
            let wait = reply.wait().unwrap_or_default().max(DEFAULT_BLOCK);
            state.token_blocked_until = now().saturating_add(wait);
            self.state.write(&state)?;
            return Err(Error::RateLimited { wait });
        }
        match reply.status {
            200..=299 => {}
            401 => return Err(Error::KeyRejected),
            // Without the body, which might hold a token.
            status => {
                return Err(Error::Status {
                    status,
                    path: TOKEN_PATH.into(),
                    detail: None,
                });
            }
        }
        let token = str::from_utf8(&reply.body)
            .ok()
            .and_then(Secret::parse)
            .ok_or(Error::NotAToken)?;
        state.token = Some(Token {
            access_token: token.clone(),
            expires_at: jwt_expiry(&token.0).ok_or(Error::NotAToken)?,
            fingerprint: self.fingerprint.clone(),
        });
        self.state.write(&state)?;
        Ok(token)
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }

    fn send(
        &self,
        method: &str,
        path: &str,
        request: impl FnOnce() -> Result<Response<Body>, ureq::Error>,
    ) -> Result<Reply, ureq::Error> {
        let start = Instant::now();
        let reply = request().and_then(Reply::read);
        if self.verbose {
            let outcome = match &reply {
                Ok(reply) => format!("{}, {} bytes", reply.status, reply.body.len()),
                Err(e) => e.to_string(),
            };
            let elapsed = start.elapsed().as_millis();
            eprintln!("{method} {path}: {outcome}, {elapsed} ms");
        }
        reply
    }
}

/// Deletes the cached token. Keeps blocks, because they outlive a key.
pub fn forget_token(state_dir: PathBuf) -> Result<(), Error> {
    let dir = StateDir(state_dir);
    let _lock = dir.lock()?;
    let mut state = dir.read();
    state.token = None;
    dir.write(&state)
}

struct Reply {
    status: u16,
    retry_after: Option<i64>,
    body: Vec<u8>,
}

/// The fields Garmin uses in error bodies, as far as they have been seen.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ErrorBody {
    error: Option<String>,
    message: Option<String>,
    retry_in_seconds: Option<i64>,
}

impl Reply {
    fn read(mut response: Response<Body>) -> Result<Self, ureq::Error> {
        Ok(Self {
            status: response.status().as_u16(),
            retry_after: response
                .headers()
                .get("retry-after")
                .and_then(|value| value.to_str().ok()?.trim().parse().ok()),
            body: response
                .body_mut()
                .with_config()
                .limit(MAX_BODY_BYTES)
                .read_to_vec()?,
        })
    }

    fn error_body(&self) -> ErrorBody {
        serde_json::from_slice(&self.body).unwrap_or_default()
    }

    fn retry_in_seconds(&self) -> Option<i64> {
        self.error_body().retry_in_seconds
    }

    /// Garmin sends -1 when it does not say how long, which is `None` here.
    fn wait(&self) -> Option<u64> {
        let seconds = self.retry_after.or_else(|| self.retry_in_seconds())?;
        seconds.try_into().ok()
    }

    fn into_error(self, path: &str) -> Error {
        let body = self.error_body();
        Error::Status {
            status: self.status,
            path: path.to_owned(),
            detail: body
                .message
                .or(body.error)
                .map(|text| text.chars().filter(|c| !c.is_control()).collect()),
        }
    }
}

/// Garmin's two hosts, and this computer for tests.
/// Garmin's two hosts, or a local test server.
pub fn is_allowed(base_url: &str) -> bool {
    [GLOBAL_HOST, CHINA_HOST].contains(&base_url)
        || base_url
            .strip_prefix("http://127.0.0.1:")
            .is_some_and(|port| port.parse::<u16>().is_ok())
}

fn check_block(until: u64) -> Result<(), Error> {
    match until.saturating_sub(now()) {
        0 => Ok(()),
        wait => Err(Error::RateLimited { wait }),
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Reads the `exp` claim. The signature is not checked: the token is only passed back to Garmin.
fn jwt_expiry(token: &str) -> Option<u64> {
    #[derive(Deserialize)]
    struct Claims {
        exp: f64,
    }
    let payload = token.split('.').nth(1)?.trim_end_matches('=');
    let claims = BASE64_URL_SAFE_NO_PAD.decode(payload).ok()?;
    Some(serde_json::from_slice::<Claims>(&claims).ok()?.exp as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_garmin_and_this_computer_are_allowed() {
        for url in [GLOBAL_HOST, CHINA_HOST, "http://127.0.0.1:8080"] {
            assert!(is_allowed(url), "{url}");
        }
        for url in [
            "",
            "http://personal.connectapi.garmin.com",
            "https://personal.connectapi.garmin.com.evil.test",
            "https://personal.connectapi.garmin.com@evil.test",
            "https://evil.test",
            "http://127.0.0.1",
            "http://127.0.0.1:80@evil.test",
            "http://127.0.0.1:80/path",
            "http://127.0.0.1.evil.test:80",
        ] {
            assert!(!is_allowed(url), "{url}");
        }
    }

    #[test]
    fn durations_round_up() {
        for (seconds, text) in [
            (0, "1 second"),
            (119, "119 seconds"),
            (121, "3 minutes"),
            (7200, "120 minutes"),
            (7201, "3 hours"),
        ] {
            assert_eq!(duration(seconds), text);
        }
    }

    #[test]
    fn debug_output_hides_secrets() {
        assert_eq!(format!("{:?}", Secret("key".into())), "[redacted]");
    }

    #[test]
    fn secrets_are_trimmed_and_checked() {
        assert_eq!(Secret::parse(" key\r\n"), Some(Secret("key".into())));
        for text in ["", " \n", "two words", "line\nbreak", "clé"] {
            assert_eq!(Secret::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn expiry_comes_from_the_token() {
        let jwt = |claims: &str| format!("e30.{}.sig", BASE64_URL_SAFE_NO_PAD.encode(claims));
        assert_eq!(jwt_expiry(&jwt(r#"{"exp":1800000000}"#)), Some(1800000000));
        assert_eq!(jwt_expiry(&jwt(r#"{"exp":1.8e9}"#)), Some(1800000000));
        for token in ["", "abc", "a.b.c", "e30.!!.sig", &jwt("{}")] {
            assert_eq!(jwt_expiry(token), None, "{token:?}");
        }
    }
}
