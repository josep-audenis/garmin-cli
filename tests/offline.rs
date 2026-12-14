//! All values are invented.

// clippy.toml only exempts #[test] functions, not helpers.
#![allow(clippy::unwrap_used)]

mod common;

use jiff::{ToSpan, ZonedDateTime, civil::Date};
use serde_json::Value;

use common::{Garmin, Reply, reply, stderr, token};

fn today() -> Date {
    ZonedDateTime::now().date()
}

fn ago(days: i32) -> Date {
    today().saturating_sub(days.days())
}

/// The tests compare dates with the command's, which would differ across midnight.
fn near_midnight() -> bool {
    ZonedDateTime::now().time() >= jiff::civil::time(23, 59, 0, 0)
}

fn activity(id: u64, day: Date, sport: &str, name: &str) -> String {
    format!(
        r#"{{"activityId": {id}, "activityName": "{name}", "startTimeLocal": "{day} 07:30:00",
            "activityType": {{"typeKey": "{sport}"}}, "distance": 5000.0, "duration": 1500.0,
            "fastestSplit_1000": {}}}"#,
        280 + id
    )
}

const TYPES: &str = r#"[
    {"key": "running", "parent": null},
    {"key": "trail_running", "parent": "running"},
    {"key": "cycling", "parent": null}
]"#;

/// Garmin after a first sync of three activities: the activity list, the 18 empty answers of the
/// other kinds, and the activity types.
fn synced(test: &str) -> Garmin {
    let activities = [
        activity(1, ago(30), "running", "Morning Run"),
        activity(2, ago(20), "trail_running", "Hills"),
        activity(3, ago(10), "cycling", "Commute"),
    ];
    let mut replies: Vec<Reply> = vec![
        token("a", 86400),
        reply(200, format!("[{}]", activities.join(",")).as_str()),
    ];
    replies.extend((0..18).map(|_| reply(200, "")));
    replies.push(reply(200, TYPES));
    let garmin = Garmin::new(test, replies);
    let out = garmin.run(&["sync"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(garmin.count(), 21);
    garmin
}

/// The IDs `activities list --offline --json` prints with `args`, after checking that no request
/// was sent and that no key was needed.
fn ids(garmin: &Garmin, args: &[&str]) -> Vec<u64> {
    let before = garmin.count();
    let mut command =
        garmin.command(&[&["activities", "list", "--offline", "--json"], args].concat());
    let out = garmin.finish(command.env_remove("GARMIN_PERSONAL_API_KEY"), "");
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(garmin.count(), before);
    let list: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap();
    list.iter().map(|a| a["id"].as_u64().unwrap()).collect()
}

#[test]
fn activities_list_offline_filters_like_garmin() {
    if near_midnight() {
        return;
    }
    let garmin = synced("offline-list");
    assert_eq!(ids(&garmin, &[]), [3, 2, 1]);
    assert_eq!(ids(&garmin, &["--sport", "running"]), [2, 1]);
    assert_eq!(ids(&garmin, &["--sport", "trail_running"]), [2]);
    assert_eq!(ids(&garmin, &["--search", "MORNING"]), [1]);
    assert_eq!(ids(&garmin, &["--limit", "1"]), [3]);
    assert_eq!(ids(&garmin, &["--last", "15d"]), [3]);
}

#[test]
fn offline_says_which_days_are_missing() {
    if near_midnight() {
        return;
    }
    let garmin = synced("offline-missing");
    let from = ago(400).to_string();
    let out = garmin.run(&["activities", "list", "--offline", "--from", &from]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stderr(&out).contains(&format!(
            "garmin sync --since {from} fetches the days before."
        )),
        "{}",
        stderr(&out)
    );
    assert_eq!(garmin.count(), 21);
}

#[test]
fn offline_without_a_store_sends_nothing() {
    let garmin = Garmin::new("offline-empty", vec![]);
    let out = garmin.run(&["activities", "list", "--offline"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stderr(&out).contains("Nothing is stored for activities. Run garmin sync first."));

    let out = garmin.run(&["performance", "bests", "--offline"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("the store has no activity types. Run garmin sync"));
    assert_eq!(garmin.count(), 0);
}

#[test]
fn training_and_bests_read_the_store() {
    if near_midnight() {
        return;
    }
    let garmin = synced("offline-training");
    let out = garmin.run(&[
        "training",
        "summary",
        "--offline",
        "--last",
        "60d",
        "--main-sports",
        "--csv",
    ]);
    assert!(out.status.success(), "{}", stderr(&out));
    let csv = String::from_utf8(out.stdout).unwrap();
    assert!(csv.contains("\nrunning,2,"), "{csv}");
    assert!(csv.contains("\ncycling,1,"), "{csv}");

    let out = garmin.run(&["performance", "bests", "--offline", "--json"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let bests: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap();
    let km = bests.iter().find(|b| b["distance_m"] == 1000.0).unwrap();
    // The faster of the two runs; the ride is not a run.
    assert_eq!(km["activity_id"], 1);
    assert_eq!(garmin.count(), 21);
}

#[test]
fn sync_fetches_the_types_again_only_for_a_new_type() {
    if near_midnight() {
        return;
    }
    let known = format!("[{}]", activity(4, ago(1), "running", "Run"));
    let new = format!("[{}]", activity(5, ago(1), "padel", "Padel"));
    let mut replies: Vec<Reply> = vec![token("a", 86400), reply(200, "[]")];
    replies.extend((0..18).map(|_| reply(200, "")));
    replies.push(reply(200, TYPES));
    // The second sync knows running, so 6 requests. The third does not know padel, so 7.
    replies.push(reply(200, known.as_str()));
    replies.extend((0..5).map(|_| reply(200, "")));
    replies.push(reply(200, new.as_str()));
    replies.extend((0..5).map(|_| reply(200, "")));
    replies.push(reply(200, TYPES));
    let garmin = Garmin::new("offline-types", replies);
    for count in [21, 27, 34] {
        let out = garmin.run(&["sync"]);
        assert!(out.status.success(), "{}", stderr(&out));
        assert_eq!(garmin.count(), count);
    }
}
