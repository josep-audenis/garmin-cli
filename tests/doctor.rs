//! All values are invented.

// clippy.toml only exempts #[test] functions, not helpers.
#![allow(clippy::unwrap_used)]

mod common;

use std::fs;

use common::{Garmin, stderr};

fn stdout(out: &std::process::Output) -> String {
    String::from_utf8(out.stdout.clone()).unwrap()
}

#[test]
fn a_working_setup_has_no_problems() {
    let garmin = Garmin::new("doctor", vec![]);
    let out = garmin.run(&["doctor"]);
    assert!(out.status.success(), "{}{}", stdout(&out), stderr(&out));
    let text = stdout(&out);
    assert!(text.starts_with("garmin "), "{text}");
    assert!(
        text.contains("(units metric, region global, the defaults: no file yet)"),
        "{text}"
    );
    assert!(text.contains("from GARMIN_PERSONAL_API_BASE_URL"), "{text}");
    assert!(
        text.contains("API key: found in GARMIN_PERSONAL_API_KEY"),
        "{text}"
    );
    assert!(text.contains("Access token: none"), "{text}");
    assert!(
        text.ends_with("No problems found. This sent no request to Garmin.\n"),
        "{text}"
    );
    assert_eq!(garmin.count(), 0);
}

#[test]
fn a_missing_key_is_a_problem() {
    let garmin = Garmin::new("doctor-no-key", vec![]);
    let out = garmin.finish(
        garmin
            .command(&["doctor"])
            .env_remove("GARMIN_PERSONAL_API_KEY"),
        "",
    );
    assert_eq!(out.status.code(), Some(1));
    let text = stdout(&out);
    // CI's Linux machines have no key store, so the key cannot be looked up there.
    let problem = if text.contains("Key store: works") {
        "API key: problem: no API key"
    } else {
        "API key: problem: not found, because the key store does not work"
    };
    assert!(text.contains(problem), "{text}");
    assert_eq!(stderr(&out).trim_end(), "error: 1 problem found");
    assert_eq!(garmin.count(), 0);
}

#[test]
fn a_damaged_config_is_reported_not_fatal() {
    let garmin = Garmin::new("doctor-config", vec![]);
    fs::create_dir_all(&garmin.state_dir).unwrap();
    fs::write(garmin.state_dir.join("config.json"), "{not json").unwrap();

    // Other commands stop at it.
    assert_eq!(garmin.run(&["health", "summary"]).status.code(), Some(1));

    let out = garmin.run(&["doctor"]);
    assert_eq!(out.status.code(), Some(1));
    let text = stdout(&out);
    assert!(text.contains("Config: problem: cannot use"), "{text}");
    assert!(text.contains("config.json"), "{text}");
    assert!(text.contains("API key: found"), "{text}");
    assert_eq!(stderr(&out).trim_end(), "error: 1 problem found");
    assert_eq!(garmin.count(), 0);
}
