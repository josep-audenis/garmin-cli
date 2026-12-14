//! A local server that plays Garmin, and a way to run the real binary against it.

// Each test file uses only some of this.
#![allow(dead_code)]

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

pub const KEY: &str = "seeded-key";
pub const TOKEN_LINE: &str =
    "POST /personalapitoken-service/personal-api/personal-api-key/token HTTP/1.1";

pub struct Reply {
    pub status: u16,
    pub headers: &'static str,
    pub body: Vec<u8>,
}

pub fn reply(status: u16, body: impl Into<Vec<u8>>) -> Reply {
    Reply {
        status,
        headers: "",
        body: body.into(),
    }
}

/// An access token that expires after `seconds`. `name` makes it distinguishable.
pub fn token(name: &str, seconds: u64) -> Reply {
    reply(200, jwt(name, seconds))
}

fn jwt(name: &str, seconds: u64) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let claims = format!(r#"{{"exp":{}}}"#, now.as_secs() + seconds);
    let claims = BASE64_URL_SAFE_NO_PAD.encode(claims);
    format!("seeded-token.{claims}.{name}")
}

pub struct Garmin {
    pub base_url: String,
    /// Head of each request, in order.
    pub requests: Arc<Mutex<Vec<String>>>,
    pub state_dir: PathBuf,
}

impl Garmin {
    /// Answers requests with `replies` in order, then with HTTP 418.
    pub fn new(test: &str, replies: Vec<Reply>) -> Self {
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
                    "HTTP/1.1 {status} X\r\nConnection: close\r\nContent-Length: {length}\r\n{headers}\r\n"
                )
                .unwrap();
                stream.write_all(&body).unwrap();
            }
        });
        Self {
            base_url,
            requests,
            state_dir,
        }
    }

    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_garmin"));
        command
            .args(args)
            .env("GARMIN_PERSONAL_API_KEY", KEY)
            .env("GARMIN_PERSONAL_API_BASE_URL", &self.base_url)
            .env("GARMIN_CLI_STATE_DIR", &self.state_dir)
            .env("GARMIN_CLI_CONFIG_DIR", &self.state_dir)
            .env("GARMIN_CLI_STORE_DIR", self.state_dir.join("store"))
            .env("NO_PROXY", "*");
        command
    }

    /// Where `auth login --insecure-storage` puts the key.
    pub fn key_file(&self) -> PathBuf {
        let host = self.base_url.rsplit('/').next().unwrap().replace(':', "-");
        self.state_dir.join(format!("key-{host}"))
    }

    /// Always verbose, so that every test also checks the log for secrets.
    pub fn run(&self, args: &[&str]) -> Output {
        self.finish(&mut self.command(args), "")
    }

    /// Sends `input` to the command and checks its output.
    pub fn finish(&self, command: &mut Command, input: &str) -> Output {
        command.arg("--verbose").stdin(Stdio::piped());
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = command.spawn().unwrap();
        // Fails if the command stops without reading its input.
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        let out = child.wait_with_output().unwrap();
        for text in [&out.stdout, &out.stderr] {
            let text = String::from_utf8_lossy(text);
            assert!(!text.contains("seeded"), "leaked a secret: {text}");
        }
        out
    }

    pub fn request_lines(&self) -> Vec<String> {
        let requests = self.requests.lock().unwrap();
        let first = |head: &String| head.lines().next().unwrap().to_owned();
        requests.iter().map(first).collect()
    }

    pub fn count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}

pub fn stderr(out: &Output) -> String {
    String::from_utf8(out.stderr.clone()).unwrap()
}
