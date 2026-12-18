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
            "fastestSplit_1000": {}, "averageHR": 150.0, "avgGradeAdjustedSpeed": {}}}"#,
        280 + id,
        3.0 + 0.5 * id as f64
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
    ]
    .map(|a| {
        a.replace(
            r#""distance""#,
            r#""description": "Easy, flat", "distance""#,
        )
    });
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
    assert_eq!(ids(&garmin, &["--search", "flat"]), [3, 2, 1]);
    assert_eq!(
        ids(&garmin, &["--search", "hill", "--sport", "running"]),
        [2]
    );
}

#[test]
fn an_activity_without_a_local_time_sorts_by_its_gmt_time() {
    if near_midnight() {
        return;
    }
    let gmt_only = format!(
        r#"{{"activityId": 9, "startTimeGMT": "{} 12:00:00"}}"#,
        ago(1)
    );
    let activities = format!("[{gmt_only},{}]", activity(1, ago(5), "running", "Run"));
    let mut replies: Vec<Reply> = vec![token("a", 86400), reply(200, activities.as_str())];
    replies.extend((0..18).map(|_| reply(200, "")));
    replies.push(reply(200, TYPES));
    let garmin = Garmin::new("offline-gmt", replies);
    assert!(garmin.run(&["sync"]).status.success());
    assert_eq!(ids(&garmin, &["--limit", "1"]), [9]);
}

#[test]
fn an_unknown_sport_is_an_error_offline_too() {
    if near_midnight() {
        return;
    }
    let garmin = synced("offline-sport");
    let out = garmin.run(&["activities", "list", "--offline", "--sport", "runing"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("It may not know the sport `runing`"),
        "{}",
        stderr(&out)
    );
    assert_eq!(garmin.count(), 21);
}

#[test]
fn every_training_command_reads_the_store_without_a_key() {
    if near_midnight() {
        return;
    }
    let garmin = synced("offline-training-all");
    for command in [
        &["training", "summary", "--main-sports"][..],
        &["training", "volume"],
        &["training", "zones"],
        &["training", "load"],
        &["training", "fitness"],
        &["training", "monotony"],
        &["performance", "bests"],
        &["performance", "efficiency"],
    ] {
        let mut command = garmin.command(&[command, &["--offline", "--last", "60d"]].concat());
        let out = garmin.finish(command.env_remove("GARMIN_PERSONAL_API_KEY"), "");
        assert!(out.status.success(), "{}", stderr(&out));
    }
    assert_eq!(garmin.count(), 21);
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

    // Without dates, a store that ends before today is stale.
    let sync = garmin.state_dir.join("store");
    let host = std::fs::read_dir(&sync)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.is_dir())
        .unwrap();
    let file = host.join("sync.json");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(
        &file,
        text.replace(&today().to_string(), &ago(3).to_string()),
    )
    .unwrap();
    let out = garmin.run(&["activities", "list", "--offline"]);
    assert!(
        stderr(&out).contains(&format!("The store has activities up to {}.", ago(3))),
        "{}",
        stderr(&out)
    );
}

#[test]
fn offline_without_a_store_sends_nothing() {
    let garmin = Garmin::new("offline-empty", vec![]);
    let out = garmin.run(&["activities", "list", "--offline"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("Nothing is stored for activities. Run garmin sync to fetch it.")
    );
    let out = garmin.run(&["health", "steps", "--offline"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stderr(&out)
            .contains("Nothing is stored for daily summaries. Run garmin sync to fetch it."),
        "{}",
        stderr(&out)
    );
    // Sync does not keep these, so they have no --offline.
    for command in ["heart-rate", "fitness-age"] {
        let out = garmin.run(&["health", command, "--offline"]);
        assert_eq!(out.status.code(), Some(2), "{command}");
    }

    // No activities, so the missing types do not matter.
    let out = garmin.run(&["performance", "bests", "--offline"]);
    assert!(out.status.success(), "{}", stderr(&out));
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

    let out = garmin.run(&["performance", "efficiency", "--offline", "--json"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let runs: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap();
    // The two runs, oldest first, from the stored grade-adjusted speeds: 3.5 and 4.0 m/s at 150
    // beats a minute.
    let ids: Vec<_> = runs
        .iter()
        .map(|r| r["activity_id"].as_u64().unwrap())
        .collect();
    let efficiency: Vec<_> = runs
        .iter()
        .map(|r| r["efficiency_m_per_beat"].clone())
        .collect();
    assert_eq!(
        (ids, efficiency),
        (vec![1, 2], vec![1.4.into(), 1.6.into()])
    );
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
    // A fourth sync still does not know padel, but the list is less than a day old: 6.
    replies.push(reply(200, new.as_str()));
    replies.extend((0..5).map(|_| reply(200, "")));
    let garmin = Garmin::new("offline-types", replies);
    for count in [21, 27, 34, 40] {
        if count == 34 {
            age_types(&garmin);
        }
        let out = garmin.run(&["sync"]);
        assert!(out.status.success(), "{}", stderr(&out));
        assert_eq!(garmin.count(), count);
    }
}

/// Makes the stored activity types two days old.
fn age_types(garmin: &Garmin) {
    let store = garmin.state_dir.join("store");
    let host = std::fs::read_dir(&store)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.is_dir())
        .unwrap();
    let file = std::fs::File::options()
        .write(true)
        .open(host.join("activity-types.json"))
        .unwrap();
    let two_days = std::time::Duration::from_secs(2 * 24 * 60 * 60);
    file.set_modified(std::time::SystemTime::now() - two_days)
        .unwrap();
}

#[test]
fn an_empty_list_of_types_is_not_kept() {
    if near_midnight() {
        return;
    }
    let run = format!("[{}]", activity(1, ago(1), "trail_running", "Run"));
    let mut replies: Vec<Reply> = vec![token("a", 86400), reply(200, run.as_str())];
    replies.extend((0..19).map(|_| reply(200, "")));
    let garmin = Garmin::new("offline-no-types", replies);
    let out = garmin.run(&["sync"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("Garmin sent no activity types"),
        "{}",
        stderr(&out)
    );

    let out = garmin.run(&["activities", "list", "--offline", "--sport", "running"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("the store has no activity types. Run garmin sync first"),
        "{}",
        stderr(&out)
    );
}

/// Garmin after a first sync of one day, `ago(1)`, of each kind of health data.
fn synced_health(test: &str) -> Garmin {
    let day = ago(1);
    let answers = [
        "[]".to_owned(),
        format!(
            r#"{{"data": [{{"calendarDate": "{day}", "movement": {{"steps": {{"value": 9123}}}}}}]}}"#
        ),
        format!(
            r#"{{"dailyWeightSummaries": [{{"summaryDate": "{day}", "latestWeight": {{"weight": 70500.0}}}}]}}"#
        ),
        format!(r#"[{{"generic": {{"calendarDate": "{day}", "vo2MaxPreciseValue": 51.5}}}}]"#),
        format!(r#"{{"hrvSummaries": [{{"calendarDate": "{day}", "lastNightAvg": 61}}]}}"#),
        format!(r#"[{{"calendarDate": "{day}", "sleepScores": {{"overall": {{"value": 83}}}}}}]"#),
        TYPES.to_owned(),
    ];
    let mut replies = vec![token("a", 86400)];
    replies.extend(answers.iter().map(|a| reply(200, a.as_str())));
    let garmin = Garmin::new(test, replies);
    let out = garmin.run(&["sync", "--since", &day.to_string()]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(garmin.count(), 8);
    garmin
}

/// What `args` with `--offline --json` prints for the day before yesterday to today, after
/// checking that no request was sent and that no key was needed.
fn offline_json(garmin: &Garmin, args: &[&str]) -> Vec<Value> {
    let before = garmin.count();
    let from = ago(2).to_string();
    let mut command = garmin.command(&[args, &["--offline", "--json", "--from", &from]].concat());
    let out = garmin.finish(command.env_remove("GARMIN_PERSONAL_API_KEY"), "");
    assert!(out.status.success(), "{args:?}: {}", stderr(&out));
    assert_eq!(garmin.count(), before);
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn health_and_vo2max_read_the_store() {
    if near_midnight() {
        return;
    }
    let garmin = synced_health("offline-health");
    let day = ago(1).to_string();
    for (args, field, value) in [
        (&["health", "summary"][..], "steps", 9123.0),
        (&["health", "steps"], "steps", 9123.0),
        (&["health", "weight"], "weight_kg", 70.5),
        (&["health", "hrv"], "last_night_avg_ms", 61.0),
        (&["health", "sleep"], "sleep_score", 83.0),
        (&["performance", "vo2max"], "vo2max_ml_kg_min", 51.5),
    ] {
        let rows = offline_json(&garmin, args);
        assert_eq!(rows.len(), 1, "{args:?}: {rows:?}");
        assert_eq!(rows[0]["date"], day.as_str(), "{args:?}");
        assert_eq!(rows[0][field].as_f64(), Some(value), "{args:?}: {rows:?}");
    }
    // Only the days asked for: today has nothing.
    let mut command = garmin.command(&["health", "sleep", "--offline", "--json", "--last", "1d"]);
    let out = garmin.finish(command.env_remove("GARMIN_PERSONAL_API_KEY"), "");
    assert!(out.status.success(), "{}", stderr(&out));
    let rows: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap();
    assert!(rows.is_empty(), "{rows:?}");

    // The other daily commands read the same records.
    for command in [
        "resting-hr",
        "stress",
        "body-battery",
        "respiration",
        "spo2",
        "hydration",
    ] {
        assert_eq!(
            offline_json(&garmin, &["health", command]).len(),
            1,
            "{command}"
        );
    }

    // Trends print every day of the range, with the stored HRV on its day.
    let rows = offline_json(&garmin, &["health", "trends"]);
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert_eq!(rows[1]["date"], day.as_str());
    assert_eq!(rows[1]["hrv_ms"].as_f64(), Some(61.0));
}

#[test]
fn health_offline_says_which_days_are_missing() {
    if near_midnight() {
        return;
    }
    let garmin = synced_health("offline-health-missing");
    let from = ago(10).to_string();
    let out = garmin.run(&["health", "sleep", "--offline", "--from", &from]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stderr(&out).contains(&format!(
            "The store has sleep from {} on. garmin sync --since {from} fetches the days before.",
            ago(1)
        )),
        "{}",
        stderr(&out)
    );
    assert_eq!(garmin.count(), 8);
}

#[test]
fn vo2max_offline_shows_a_record_by_its_newest_day() {
    if near_midnight() {
        return;
    }
    // Running last estimated 20 days ago, cycling 3 days ago: one record, filed 3 days ago.
    let vo2max = format!(
        r#"[{{"generic": {{"calendarDate": "{}", "vo2MaxPreciseValue": 50.0}},
              "cycling": {{"calendarDate": "{}", "vo2MaxPreciseValue": 55.0}}}}]"#,
        ago(20),
        ago(3)
    );
    let answers = ["[]", "", "", vo2max.as_str(), "", "", TYPES];
    let mut replies = vec![token("a", 86400)];
    replies.extend(answers.iter().map(|a| reply(200, *a)));
    let garmin = Garmin::new("offline-vo2max", replies);
    let since = ago(30).to_string();
    assert!(garmin.run(&["sync", "--since", &since]).status.success());

    let rows = |from: Date, to: Date| {
        let (from, to) = (from.to_string(), to.to_string());
        let args = [
            "performance",
            "vo2max",
            "--offline",
            "--json",
            "--from",
            &from,
            "--to",
            &to,
        ];
        let out = garmin.run(&args);
        assert!(out.status.success(), "{}", stderr(&out));
        serde_json::from_slice::<Vec<Value>>(&out.stdout).unwrap()
    };
    let shown = rows(ago(3), today());
    assert_eq!(shown.len(), 1, "{shown:?}");
    // The date shown is the running one, as online.
    assert_eq!(shown[0]["date"], ago(20).to_string().as_str());
    assert_eq!(shown[0]["cycling_vo2max_ml_kg_min"], 55.0);
    assert!(rows(ago(30), ago(4)).is_empty());
}
