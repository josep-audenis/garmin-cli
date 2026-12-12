//! Login, status and logout. Keys go to a file here, so that tests leave the real store alone.

// clippy.toml only exempts #[test] functions, not helpers.
#![allow(clippy::unwrap_used)]

mod common;

use std::{
    fs,
    process::{Command, Output},
};

use common::{Garmin, KEY, TOKEN_LINE, reply, stderr, token};

/// Without the key in the environment.
fn command(garmin: &Garmin, args: &[&str]) -> Command {
    let mut command = garmin.command(args);
    command.env_remove("GARMIN_PERSONAL_API_KEY");
    command
}

fn run(garmin: &Garmin, args: &[&str]) -> Output {
    garmin.finish(&mut command(garmin, args), "")
}

fn login(garmin: &Garmin, key: &str) -> Output {
    let args = ["auth", "login", "--with-key", "--insecure-storage"];
    garmin.finish(&mut command(garmin, &args), key)
}

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).unwrap()
}

#[test]
fn a_saved_key_works_until_logout() {
    let garmin = Garmin::new("login", vec![token("a", 86400), reply(200, "ok")]);
    let key_file = garmin.key_file();

    let out = login(&garmin, &format!("\u{feff}{KEY}\r\n"));
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(out.stdout.is_empty());
    assert!(stderr(&out).contains("saved in a plain file"));
    assert_eq!(fs::read_to_string(&key_file).unwrap(), KEY);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&key_file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    let status = stdout(&run(&garmin, &["auth", "status"]));
    assert!(status.contains("API key: a plain file"), "{status}");
    assert!(status.contains("expires in about 24 hours"), "{status}");
    assert_eq!(garmin.count(), 1, "status must not send requests");
    assert_eq!(run(&garmin, &["api", "a"]).stdout, b"ok");

    let out = run(&garmin, &["auth", "logout"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(!key_file.exists());
    let state = fs::read_to_string(garmin.state_dir.join("state.json")).unwrap();
    assert!(!state.contains("seeded"), "the token is still there");
}

#[test]
fn a_rejected_key_does_not_replace_a_good_one() {
    let garmin = Garmin::new("login-rejected", vec![token("a", 86400), reply(401, "")]);
    assert!(login(&garmin, KEY).status.success());
    assert_eq!(login(&garmin, "seeded-typo").status.code(), Some(4));
    let saved = fs::read_to_string(garmin.key_file()).unwrap();
    assert_eq!(saved, KEY);
}

#[test]
fn login_stops_before_any_request_if_it_cannot_work() {
    let garmin = Garmin::new("login-setup", vec![]);
    for key in ["", "two words"] {
        assert_eq!(login(&garmin, key).status.code(), Some(4), "{key:?}");
    }
    let args = ["auth", "login", "--insecure-storage"];
    let out = run(&garmin, &args);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("--with-key"), "{}", stderr(&out));
    // The key is in the environment here.
    let out = garmin.run(&["auth", "login", "--with-key", "--insecure-storage"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("Unset it"), "{}", stderr(&out));
    assert_eq!(garmin.count(), 0);
}

#[test]
fn logout_keeps_a_block() {
    let garmin = Garmin::new(
        "logout-block",
        vec![token("a", 86400), reply(200, "{}"), reply(429, "")],
    );
    assert!(login(&garmin, KEY).status.success());
    assert!(
        run(&garmin, &["auth", "status", "--check"])
            .status
            .success()
    );
    assert_eq!(run(&garmin, &["api", "a"]).status.code(), Some(5));
    let status = stdout(&run(&garmin, &["auth", "status"]));
    assert!(status.contains("Blocked by Garmin"), "{status}");

    assert!(run(&garmin, &["auth", "logout"]).status.success());
    let status = stdout(&garmin.run(&["auth", "status"]));
    assert!(status.contains("Blocked by Garmin"), "{status}");
    assert!(
        status.contains("API key: GARMIN_PERSONAL_API_KEY"),
        "{status}"
    );
    assert!(status.contains("Access token: none"), "{status}");
}

#[test]
fn without_a_key_the_error_says_what_to_do() {
    let garmin = Garmin::new("no-key", vec![]);
    for args in [&["api", "a"][..], &["auth", "status"]] {
        let out = run(&garmin, args);
        assert_eq!(out.status.code(), Some(4), "{}", stderr(&out));
        assert!(stderr(&out).contains("garmin auth login"));
    }
    assert_eq!(garmin.count(), 0);
}

/// Writes to the real store, under a name that only this test uses, and cleans up.
#[test]
#[ignore = "uses the system's credential store. CI runs it on every system"]
fn credential_store_round_trip() {
    let garmin = Garmin::new(
        "store",
        vec![
            token("a", 86400),
            reply(200, "ok"),
            token("b", 86400),
            token("c", 86400),
        ],
    );
    let args = ["auth", "login", "--with-key"];
    let out = garmin.finish(&mut command(&garmin, &args), KEY);
    assert!(out.status.success(), "{}", stderr(&out));
    let key_file = garmin.key_file();
    assert!(!key_file.exists());
    assert_eq!(run(&garmin, &["api", "a"]).stdout, b"ok");

    // Each kind of login removes the key that the other one saved.
    assert!(login(&garmin, "seeded-second").status.success());
    assert!(key_file.exists());
    let out = garmin.finish(&mut command(&garmin, &args), "seeded-third");
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(!key_file.exists());

    let out = run(&garmin, &["auth", "logout"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let out = run(&garmin, &["auth", "status"]);
    assert_eq!(out.status.code(), Some(4), "{}", stderr(&out));
    assert_eq!(garmin.request_lines()[2..], [TOKEN_LINE, TOKEN_LINE]);
}

#[test]
fn a_key_file_is_only_used_for_its_own_host() {
    let first = Garmin::new("auth-host-a", vec![token("a", 86400)]);
    let out = login(&first, KEY);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(first.key_file().exists());

    let second = Garmin::new("auth-host-b", vec![token("b", 86400)]);
    let mut command = command(&second, &["activities", "list"]);
    command.env("GARMIN_CLI_STATE_DIR", &first.state_dir);
    let out = second.finish(&mut command, "");
    assert_eq!(out.status.code(), Some(4), "{}", stderr(&out));
    assert_eq!(second.count(), 0);
}
