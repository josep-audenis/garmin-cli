//! Settings, and what they change.

// clippy.toml only exempts #[test] functions, not helpers.
#![allow(clippy::unwrap_used)]

mod common;

use std::fs;

use common::{Garmin, reply, stderr, token};

fn stdout(garmin: &Garmin, args: &[&str]) -> String {
    let out = garmin.run(args);
    assert!(out.status.success(), "{args:?}: {}", stderr(&out));
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn settings_are_saved() {
    let garmin = Garmin::new("config", vec![]);
    let run = |args: &[&str]| stdout(&garmin, &[&["config"], args].concat());
    assert_eq!(run(&["list"]), "units=metric\nregion=global\n");
    assert_eq!(run(&["set", "units", "imperial"]), "");
    assert_eq!(run(&["set", "region", "china"]), "");
    assert_eq!(run(&["list"]), "units=imperial\nregion=china\n");
    assert_eq!(run(&["set", "units", "metric"]), "");
    assert_eq!(run(&["list"]), "units=metric\nregion=china\n");
    assert_eq!(run(&["set", "units", "imperial"]), "");
    assert_eq!(run(&["set", "region", "global"]), "");
    assert_eq!(run(&["get", "units"]), "imperial\n");
    assert_eq!(run(&["get", "region"]), "global\n");
    assert_eq!(garmin.count(), 0);
}

#[test]
fn unknown_settings_exit_2_and_change_nothing() {
    let garmin = Garmin::new("config-unknown", vec![]);
    for args in [
        ["set", "units", "nautical"],
        ["set", "region", "mars"],
        ["set", "colour", "red"],
    ] {
        let out = garmin.run(&[&["config"][..], &args].concat());
        assert_eq!(out.status.code(), Some(2), "{args:?}");
    }
    assert!(!garmin.state_dir.join("config.json").exists());
}

#[test]
fn a_damaged_file_stops_commands_and_is_kept() {
    let garmin = Garmin::new("config-damaged", vec![]);
    fs::create_dir_all(&garmin.state_dir).unwrap();
    let path = garmin.state_dir.join("config.json");
    for text in ["{", r#"{"region": "mars"}"#, r#"{"unit": "imperial"}"#] {
        fs::write(&path, text).unwrap();
        for args in [
            &["activities", "list"][..],
            &["config", "set", "units", "metric"],
        ] {
            let out = garmin.run(args);
            assert_eq!(out.status.code(), Some(1), "{text}");
            assert!(stderr(&out).contains("config.json"), "{}", stderr(&out));
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }
    assert_eq!(garmin.count(), 0);
}

#[test]
fn units_change_text_but_not_json_or_csv() {
    let list = r#"[{"activityId": 101, "distance": 16093.44}]"#;
    let one = r#"{"activityId": 101, "summaryDTO": {
        "distance": 16093.44, "elevationGain": 100, "elevationLoss": 50,
        "averageSpeed": 3.3528, "maxSpeed": 4.4704
    }}"#;
    let day = r#"{"data": [{
        "calendarDate": "2026-02-01", "movement": {"steps": {"distanceInMeters": 8046.72}}
    }]}"#;
    let mut replies = vec![token("a", 86400)];
    replies.extend([list, list, list, one, day, day].map(|body| reply(200, body)));
    let garmin = Garmin::new("config-units", replies);
    stdout(&garmin, &["config", "set", "units", "imperial"]);

    let activities = |format| stdout(&garmin, &["activities", "list", format]);
    assert_eq!(activities("--plain"), "101\t\t\t10.00\t\t\t\t\n");
    assert!(activities("--json").contains("\"distance_m\": 16093.44"));
    assert!(activities("--csv").contains(",16093.44,"));

    let detail = stdout(&garmin, &["activities", "get", "101"]);
    for line in [
        "Distance\t10.00 mi",
        "Elevation gain\t328 ft",
        "Elevation loss\t164 ft",
        "Avg speed\t7.5 mph (8:00 /mi)",
        "Max speed\t10.0 mph (6:00 /mi)",
    ] {
        assert!(detail.lines().any(|l| l == line), "{line}: {detail}");
    }
    assert_eq!(
        stdout(&garmin, &["health", "steps"]),
        "2026-02-01\t\t\t5.00\n"
    );
    assert_eq!(
        stdout(&garmin, &["health", "summary"]),
        "2026-02-01\t\t5.00\t\t\t\t\t\n"
    );
}

/// `auth status` sends nothing, so this cannot reach Garmin. Each host has its own key file, and
/// only the one for China has a valid key.
#[test]
fn the_region_chooses_the_host() {
    let garmin = Garmin::new("config-region", vec![]);
    fs::create_dir_all(&garmin.state_dir).unwrap();
    for (host, key) in [("com", "two words"), ("cn", "seeded-key")] {
        let file = format!("key-personal.connectapi.garmin.{host}");
        fs::write(garmin.state_dir.join(file), key).unwrap();
    }
    for (region, code) in [("china", 0), ("global", 4)] {
        stdout(&garmin, &["config", "set", "region", region]);
        let mut command = garmin.command(&["auth", "status"]);
        command
            .env_remove("GARMIN_PERSONAL_API_BASE_URL")
            .env_remove("GARMIN_PERSONAL_API_KEY");
        let out = garmin.finish(&mut command, "");
        assert_eq!(out.status.code(), Some(code), "{region}: {}", stderr(&out));
    }
}

#[test]
fn a_new_region_needs_its_own_key() {
    let garmin = Garmin::new("config-region-note", vec![]);
    let set = |region| stderr(&garmin.run(&["config", "set", "region", region]));
    assert!(set("china").contains("garmin auth login"));
    assert!(set("china").contains("your account in China"));
    assert_eq!(set("global").lines().count(), 1);
    assert_eq!(set("global"), "");
}
