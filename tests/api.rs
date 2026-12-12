//! Runs the real binary against a local server. Never contacts Garmin.

// clippy.toml only exempts #[test] functions, not helpers.
#![allow(clippy::unwrap_used)]

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::PathBuf,
    process::{Command, Output, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};

const KEY: &str = "seeded-key";
const TOKEN_LINE: &str =
    "POST /personalapitoken-service/personal-api/personal-api-key/token HTTP/1.1";

struct Reply {
    status: u16,
    headers: &'static str,
    body: String,
}

fn reply(status: u16, body: impl Into<String>) -> Reply {
    Reply {
        status,
        headers: "",
        body: body.into(),
    }
}

/// An access token that expires after `seconds`. `name` makes it distinguishable.
fn token(name: &str, seconds: u64) -> Reply {
    reply(200, jwt(name, seconds))
}

fn jwt(name: &str, seconds: u64) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let claims = format!(r#"{{"exp":{}}}"#, now.as_secs() + seconds);
    let claims = BASE64_URL_SAFE_NO_PAD.encode(claims);
    format!("seeded-token.{claims}.{name}")
}

struct Garmin {
    base_url: String,
    /// Head of each request, in order.
    requests: Arc<Mutex<Vec<String>>>,
    state_dir: PathBuf,
}

impl Garmin {
    /// Answers requests with `replies` in order, then with HTTP 418.
    fn new(test: &str, replies: Vec<Reply>) -> Self {
        let state_dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
        let _ = fs::remove_dir_all(&state_dir);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        thread::spawn(move || {
            let mut replies = replies.into_iter();
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let head: Vec<String> = BufReader::new(&stream)
                    .lines()
                    .map(Result::unwrap)
                    .take_while(|line| !line.is_empty())
                    .collect();
                seen.lock().unwrap().push(head.join("\n"));
                let Reply {
                    status,
                    headers,
                    body,
                } = replies.next().unwrap_or_else(|| reply(418, ""));
                let length = body.len();
                write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nConnection: close\r\nContent-Length: {length}\r\n{headers}\r\n{body}"
                )
                .unwrap();
            }
        });
        Self {
            base_url,
            requests,
            state_dir,
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_garmin"));
        command
            .args(args)
            .env("GARMIN_PERSONAL_API_KEY", KEY)
            .env("GARMIN_PERSONAL_API_BASE_URL", &self.base_url)
            .env("GARMIN_CLI_STATE_DIR", &self.state_dir)
            .env("NO_PROXY", "*");
        command
    }

    /// Always verbose, so that every test also checks the log for secrets.
    fn run(&self, args: &[&str]) -> Output {
        let out = self.command(args).arg("--verbose").output().unwrap();
        for text in [&out.stdout, &out.stderr] {
            let text = String::from_utf8_lossy(text);
            assert!(!text.contains("seeded"), "leaked a secret: {text}");
        }
        out
    }

    fn request_lines(&self) -> Vec<String> {
        let requests = self.requests.lock().unwrap();
        let first = |head: &String| head.lines().next().unwrap().to_owned();
        requests.iter().map(first).collect()
    }

    fn count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}

fn stderr(out: &Output) -> String {
    String::from_utf8(out.stderr.clone()).unwrap()
}

#[test]
fn prints_the_response_untouched_and_reuses_the_token() {
    let body = "{ \"steps\" : 1234 }";
    let garmin = Garmin::new(
        "reuse",
        vec![token("a", 86400), reply(200, body), reply(200, body)],
    );
    for path in ["/a/b", "a/b"] {
        let out = garmin.run(&["api", path, "-q", "name=x y&z"]);
        assert!(out.status.success(), "{}", stderr(&out));
        assert_eq!(out.stdout, body.as_bytes());
    }
    let data = "GET /a/b?name=x%20y%26z HTTP/1.1";
    assert_eq!(garmin.request_lines(), [TOKEN_LINE, data, data]);

    let requests = garmin.requests.lock().unwrap();
    let sends = |i: usize, value: &str| {
        let expected = format!("authorization: {value}");
        assert!(
            requests[i]
                .lines()
                .any(|l| l.eq_ignore_ascii_case(&expected)),
            "{}",
            requests[i]
        );
    };
    sends(0, "ApiKey seeded-key");
    let saved = fs::read_to_string(garmin.state_dir.join("state.json")).unwrap();
    let saved: serde_json::Value = serde_json::from_str(&saved).unwrap();
    sends(
        1,
        &format!(
            "Bearer {}",
            saved["token"]["access_token"].as_str().unwrap()
        ),
    );
}

#[cfg(unix)]
#[test]
fn only_the_user_can_read_the_token() {
    use std::os::unix::fs::PermissionsExt;
    let garmin = Garmin::new("mode", vec![token("a", 86400), reply(200, "{}")]);
    assert!(garmin.run(&["api", "a"]).status.success());
    let file = fs::metadata(garmin.state_dir.join("state.json")).unwrap();
    assert_eq!(file.permissions().mode() & 0o777, 0o600);
}

#[test]
fn a_token_is_not_used_with_another_key() {
    let garmin = Garmin::new(
        "other-key",
        vec![
            token("a", 86400),
            reply(200, "{}"),
            token("b", 86400),
            reply(200, "{}"),
        ],
    );
    assert!(garmin.run(&["api", "a"]).status.success());
    let mut other = garmin.command(&["api", "a"]);
    let out = other.env("GARMIN_PERSONAL_API_KEY", "other").output();
    assert!(out.unwrap().status.success());
    assert_eq!(garmin.request_lines()[2], TOKEN_LINE);
}

#[test]
fn a_token_about_to_expire_is_renewed() {
    let garmin = Garmin::new(
        "expiry",
        vec![
            token("a", 60),
            reply(200, "{}"),
            token("b", 86400),
            reply(200, "{}"),
        ],
    );
    for _ in 0..2 {
        assert!(garmin.run(&["api", "a"]).status.success());
    }
    assert_eq!(garmin.request_lines()[2], TOKEN_LINE);
}

#[test]
fn a_rejected_token_is_renewed_once() {
    let garmin = Garmin::new(
        "renew",
        vec![
            token("a", 86400),
            reply(401, ""),
            token("b", 86400),
            reply(200, "ok"),
        ],
    );
    assert_eq!(garmin.run(&["api", "a"]).stdout, b"ok");

    let garmin = Garmin::new(
        "renew-fails",
        vec![
            token("a", 86400),
            reply(401, ""),
            token("b", 86400),
            reply(401, ""),
        ],
    );
    assert_eq!(garmin.run(&["api", "a"]).status.code(), Some(4));
    assert_eq!(garmin.count(), 4);
}

#[test]
fn parallel_runs_exchange_the_key_once() {
    let mut replies = vec![token("a", 86400)];
    replies.extend((0..4).map(|_| reply(200, "{}")));
    let garmin = Garmin::new("parallel", replies);
    let runs: Vec<_> = (0..4)
        .map(|_| {
            let mut command = garmin.command(&["api", "a"]);
            command.stdout(Stdio::null()).spawn().unwrap()
        })
        .collect();
    for mut run in runs {
        assert!(run.wait().unwrap().success());
    }
    let lines = garmin.request_lines();
    assert_eq!(lines.iter().filter(|l| *l == TOKEN_LINE).count(), 1);
}

#[test]
fn a_failed_exchange_is_not_retried_or_shown() {
    for (status, code) in [(401, 4), (500, 1), (503, 1), (302, 1), (200, 1)] {
        let garmin = Garmin::new(
            &format!("exchange-{status}"),
            vec![reply(status, "seeded-body")],
        );
        let out = garmin.run(&["api", "a"]);
        assert_eq!(out.status.code(), Some(code), "{status}: {}", stderr(&out));
        assert!(out.stdout.is_empty());
        assert_eq!(garmin.count(), 1, "{status}");
    }
}

#[test]
fn a_blocked_exchange_stops_later_runs_before_they_send_anything() {
    let block = r#"{"count":6589,"limit":100,"retryInSeconds":-1}"#;
    for status in [429, 500] {
        let garmin = Garmin::new(
            &format!("exchange-block-{status}"),
            vec![reply(status, block)],
        );
        for _ in 0..2 {
            let out = garmin.run(&["api", "a"]);
            assert_eq!(out.status.code(), Some(5), "{}", stderr(&out));
            assert!(stderr(&out).contains("60 minutes"), "{}", stderr(&out));
        }
        assert_eq!(garmin.count(), 1);
    }
}

#[test]
fn a_data_block_stops_later_runs_before_they_send_anything() {
    let garmin = Garmin::new("data-block", vec![token("a", 86400), reply(429, "")]);
    for _ in 0..2 {
        assert_eq!(garmin.run(&["api", "a"]).status.code(), Some(5));
    }
    assert_eq!(garmin.count(), 2);
}

#[test]
fn a_short_wait_is_waited_out_once() {
    let busy = || Reply {
        status: 429,
        headers: "Retry-After: 1\r\n",
        body: String::new(),
    };
    let garmin = Garmin::new(
        "short-wait",
        vec![token("a", 86400), busy(), reply(200, "ok")],
    );
    assert_eq!(garmin.run(&["api", "a"]).stdout, b"ok");

    let garmin = Garmin::new("two-waits", vec![token("a", 86400), busy(), busy()]);
    assert_eq!(garmin.run(&["api", "a"]).status.code(), Some(5));
    assert_eq!(garmin.count(), 3);
}

#[test]
fn server_errors_are_retried_twice() {
    let garmin = Garmin::new(
        "retry",
        vec![
            token("a", 86400),
            reply(503, ""),
            reply(502, ""),
            reply(200, "ok"),
        ],
    );
    assert_eq!(garmin.run(&["api", "a"]).stdout, b"ok");

    let garmin = Garmin::new(
        "retry-fails",
        vec![
            token("a", 86400),
            reply(503, ""),
            reply(503, ""),
            reply(503, ""),
        ],
    );
    assert_eq!(garmin.run(&["api", "a"]).status.code(), Some(1));
    assert_eq!(garmin.count(), 4);
}

#[test]
fn other_errors_are_explained_and_not_retried() {
    let garmin = Garmin::new(
        "bad-request",
        vec![
            token("a", 86400),
            reply(400, r#"{"message":"range\u001b too long","error":"x"}"#),
        ],
    );
    let out = garmin.run(&["api", "a"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(
        stderr(&out).contains("HTTP 400 for /a: range too long"),
        "{}",
        stderr(&out)
    );
    assert_eq!(garmin.count(), 2);
}

#[test]
fn redirects_are_not_followed() {
    let elsewhere = Garmin::new("redirect-target", vec![]);
    let location = format!("Location: {}/b\r\n", elsewhere.base_url);
    let redirect = Reply {
        status: 302,
        headers: location.leak(),
        body: String::new(),
    };
    let garmin = Garmin::new("redirect", vec![token("a", 86400), redirect]);
    assert_eq!(garmin.run(&["api", "a"]).status.code(), Some(1));
    assert_eq!((garmin.count(), elsewhere.count()), (2, 0));
}

#[test]
fn no_data_is_a_success() {
    let garmin = Garmin::new("no-data", vec![token("a", 86400), reply(204, "")]);
    let out = garmin.run(&["api", "a"]);
    assert!(out.status.success());
    assert!(out.stdout.is_empty());
    assert!(stderr(&out).contains("No data."));
}

#[test]
fn bad_setup_fails_before_any_request() {
    let garmin = Garmin::new("setup", vec![]);
    let code = |command: &mut Command| command.output().unwrap().status.code();
    let mut no_key = garmin.command(&["api", "a"]);
    assert_eq!(code(no_key.env_remove("GARMIN_PERSONAL_API_KEY")), Some(4));
    let mut bad_key = garmin.command(&["api", "a"]);
    let bad_key = bad_key.env("GARMIN_PERSONAL_API_KEY", "two words");
    assert_eq!(code(bad_key), Some(4));
    let mut wrong_host = garmin.command(&["api", "a"]);
    let wrong_host = wrong_host.env("GARMIN_PERSONAL_API_BASE_URL", "https://example.test");
    assert_eq!(code(wrong_host), Some(1));
    for args in [
        &["api"][..],
        &["api", "https://example.test/a"],
        &["api", "C:/Program Files/Git/a"],
        &["api", "a", "-q", "novalue"],
    ] {
        assert_eq!(code(&mut garmin.command(args)), Some(2), "{args:?}");
    }
    assert_eq!(garmin.count(), 0);
}
