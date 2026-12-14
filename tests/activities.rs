// clippy.toml only exempts #[test] functions, not helpers.
#![allow(clippy::unwrap_used)]

mod common;

use common::{Garmin, reply, stderr, token};

/// Invented values. The second activity has only what a manual entry might have.
const TWO: &str = r#"[
  {
    "activityId": 101, "activityName": "Morning, easy",
    "activityType": {"typeId": 1, "typeKey": "running"},
    "startTimeLocal": "2026-01-31 07:30:00", "startTimeGMT": "2026-01-31 06:30:00",
    "distance": 10020.5, "duration": 3723.4, "elevationGain": 85.0,
    "averageSpeed": 2.69, "averageHR": 145.0, "maxHR": 171.0,
    "calories": 640.0, "activityTrainingLoad": 120.6, "unknownField": [1]
  },
  {"activityId": 102, "distance": null}
]"#;

fn garmin(test: &str, bodies: &[&str]) -> Garmin {
    let mut replies = vec![token("a", 86400)];
    replies.extend(bodies.iter().map(|body| reply(200, *body)));
    Garmin::new(test, replies)
}

fn list(garmin: &Garmin, args: &[&str]) -> String {
    let out = garmin.run(&[&["activities", "list"], args].concat());
    assert!(out.status.success(), "{}", stderr(&out));
    String::from_utf8(out.stdout).unwrap()
}

/// `count` activities with consecutive IDs.
fn page(first: usize, count: usize) -> String {
    let ids = (first..first + count).map(|id| format!(r#"{{"activityId":{id}}}"#));
    format!("[{}]", ids.collect::<Vec<_>>().join(","))
}

/// The query of each request for activities.
fn queries(garmin: &Garmin) -> Vec<String> {
    let path = "GET /activitylist-service/activities/search/activities?";
    let lines = garmin.request_lines().into_iter().skip(1);
    lines
        .map(|line| {
            let query = line.strip_prefix(path).unwrap();
            query.strip_suffix(" HTTP/1.1").unwrap().to_owned()
        })
        .collect()
}

#[test]
fn json_is_a_stable_contract() {
    let garmin = garmin("activities-json", &[TWO]);
    let expected = r#"[
  {
    "id": 101,
    "name": "Morning, easy",
    "sport": "running",
    "start_time": "2026-01-31T07:30:00+01:00",
    "distance_m": 10020.5,
    "duration_s": 3723.4,
    "elevation_gain_m": 85.0,
    "avg_speed_mps": 2.69,
    "avg_hr_bpm": 145.0,
    "max_hr_bpm": 171.0,
    "calories_kcal": 640.0,
    "training_load": 120.6
  },
  {
    "id": 102,
    "name": null,
    "sport": null,
    "start_time": null,
    "distance_m": null,
    "duration_s": null,
    "elevation_gain_m": null,
    "avg_speed_mps": null,
    "avg_hr_bpm": null,
    "max_hr_bpm": null,
    "calories_kcal": null,
    "training_load": null
  }
]
"#;
    assert_eq!(list(&garmin, &["--json"]), expected);
}

#[test]
fn csv_and_plain() {
    let garmin = garmin("activities-text", &[TWO, TWO, TWO]);
    assert_eq!(
        list(&garmin, &["--csv"]),
        "id,name,sport,start_time,distance_m,duration_s,elevation_gain_m,avg_speed_mps,avg_hr_bpm,max_hr_bpm,calories_kcal,training_load\n\
         101,\"Morning, easy\",running,2026-01-31T07:30:00+01:00,10020.5,3723.4,85.0,2.69,145.0,171.0,640.0,120.6\n\
         102,,,,,,,,,,,\n"
    );
    let plain = "101\t2026-01-31 07:30\trunning\t10.02\t1:02:03\t145\t121\tMorning, easy\n\
                 102\t\t\t\t\t\t\t\n";
    assert_eq!(list(&garmin, &["--plain"]), plain);
    // Tests read from a pipe, not a terminal.
    assert_eq!(list(&garmin, &[]), plain);
}

#[test]
fn a_range_is_read_to_its_end() {
    let garmin = garmin("activities-pages", &[&page(0, 99), &page(99, 1)]);
    let out = list(&garmin, &["--from", "2026-01-01", "--to", "2026-01-31"]);
    let ids: Vec<usize> = out
        .lines()
        .map(|line| line.split('\t').next().unwrap().parse().unwrap())
        .collect();
    assert_eq!(ids, (0..100).collect::<Vec<_>>());
    let dates = "startDate=2026-01-01&endDate=2026-01-31";
    assert_eq!(
        queries(&garmin),
        [
            format!("start=0&limit=99&{dates}"),
            format!("start=99&limit=99&{dates}")
        ]
    );
}

#[test]
fn a_limit_sends_as_few_requests_as_possible() {
    let garmin = garmin(
        "activities-limit",
        &[&page(0, 20), &page(0, 99), &page(99, 1), &page(0, 99)],
    );
    assert_eq!(list(&garmin, &[]).lines().count(), 20);
    assert_eq!(list(&garmin, &["--limit", "100"]).lines().count(), 100);
    // Garmin sends more than was asked for.
    assert_eq!(list(&garmin, &["--limit", "5"]).lines().count(), 5);
    assert_eq!(
        queries(&garmin),
        [
            "start=0&limit=20",
            "start=0&limit=99",
            "start=99&limit=1",
            "start=0&limit=5"
        ]
    );
}

#[test]
fn no_activities_is_a_success() {
    let garmin = garmin("activities-none", &["[]", "", "[]"]);
    assert_eq!(list(&garmin, &["--json"]), "[]\n");
    assert_eq!(list(&garmin, &["--json"]), "[]\n");
    let out = garmin.run(&["activities", "list", "--last", "7d"]);
    assert!(out.status.success());
    assert!(out.stdout.is_empty());
    assert!(stderr(&out).contains("No data."));
}

#[test]
fn an_unexpected_response_is_an_error() {
    for (i, body) in ["<html>", r#"{"a":1}"#, r#"[{"activityId":"x"}]"#]
        .iter()
        .enumerate()
    {
        let garmin = garmin(&format!("activities-bad-{i}"), &[body]);
        let out = garmin.run(&["activities", "list"]);
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert!(stderr(&out).contains("unexpected"), "{}", stderr(&out));
    }
}

#[test]
fn bad_arguments_exit_2_without_a_request() {
    let garmin = garmin("activities-usage", &[]);
    for args in [
        &["--last", "7"][..],
        &["--last", "7d", "--from", "2026-01-01"],
        &["--to", "2026-01-31"],
        &["--from", "2026-02-30"],
        &["--from", "2026-02-01", "--to", "2026-01-01"],
        &["--last", "9999y"],
        &["--from=-000001-01-01"],
        &["--limit", "0"],
        &["--sport", ""],
        &["--search", ""],
        &["--json", "--csv"],
    ] {
        let out = garmin.run(&[&["activities", "list"], args].concat());
        assert_eq!(out.status.code(), Some(2), "{args:?}: {}", stderr(&out));
    }
    for args in [&["get"][..], &["get", "abc"], &["get", "-1"]] {
        let out = garmin.run(&[&["activities"], args].concat());
        assert_eq!(out.status.code(), Some(2), "{args:?}: {}", stderr(&out));
    }
    assert_eq!(garmin.count(), 0);
}

#[test]
fn a_main_sport_and_search_take_one_request() {
    let garmin = garmin("activities-sport", &["[]"]);
    list(&garmin, &["--sport", "running", "--search", "a&b c"]);
    assert_eq!(
        queries(&garmin),
        ["start=0&limit=20&activityType=running&search=a%26b%20c"]
    );
}

#[test]
fn a_sport_below_a_main_one_uses_the_other_parameter_on_every_page() {
    let garmin = garmin("activities-subtype", &[&page(0, 99), &page(99, 1)]);
    let args = ["--sport", "trail_running", "--limit", "150"];
    assert_eq!(list(&garmin, &args).lines().count(), 100);
    assert_eq!(
        queries(&garmin),
        [
            "start=0&limit=99&activitySubType=trail_running",
            "start=99&limit=51&activitySubType=trail_running"
        ]
    );
}

#[test]
fn a_rejected_sport_is_explained() {
    for (name, args, message) in [
        ("sport", &["--sport", "runing"][..], "sport `runing`"),
        ("plain", &[], "HTTP 400"),
    ] {
        let replies = vec![token("a", 86400), reply(400, "{}")];
        let garmin = Garmin::new(&format!("activities-400-{name}"), replies);
        let out = garmin.run(&[&["activities", "list"], args].concat());
        assert_eq!(out.status.code(), Some(1));
        assert!(stderr(&out).contains(message), "{}", stderr(&out));
        assert_eq!(garmin.count(), 2);
    }
}

/// Invented values.
const ONE: &str = r#"{
  "activityId": 101, "activityName": "Morning", "description": "Easy\nand flat",
  "locationName": "Springfield", "activityTypeDTO": {"typeKey": "running"},
  "summaryDTO": {
    "startTimeLocal": "2026-07-12T07:30:00.0", "startTimeGMT": "2026-07-12T05:30:00.0",
    "distance": 10000.0, "duration": 3600.0, "movingDuration": 3590.0, "elapsedDuration": 3700.0,
    "elevationGain": 85.0, "elevationLoss": 80.0, "averageSpeed": 2.5, "maxSpeed": 4.0,
    "averageHR": 145.0, "maxHR": 171.0, "averageRunCadence": 172.0,
    "averagePower": 250.0, "normalizedPower": 260.0, "calories": 640.0,
    "activityTrainingLoad": 120.6, "trainingEffect": 3.1, "anaerobicTrainingEffect": 0.5
  }
}"#;

#[test]
fn get_shows_one_activity() {
    let garmin = garmin("activity", &[ONE, ONE, ONE, "{}", ""]);
    let get = |args: &[&str]| {
        let out = garmin.run(&[&["activities", "get", "101"], args].concat());
        assert!(out.status.success(), "{}", stderr(&out));
        String::from_utf8(out.stdout).unwrap()
    };
    let expected = r#"{
  "id": 101,
  "name": "Morning",
  "description": "Easy\nand flat",
  "sport": "running",
  "location": "Springfield",
  "start_time": "2026-07-12T07:30:00+02:00",
  "distance_m": 10000.0,
  "duration_s": 3600.0,
  "moving_duration_s": 3590.0,
  "elapsed_duration_s": 3700.0,
  "elevation_gain_m": 85.0,
  "elevation_loss_m": 80.0,
  "avg_speed_mps": 2.5,
  "max_speed_mps": 4.0,
  "avg_hr_bpm": 145.0,
  "max_hr_bpm": 171.0,
  "avg_run_cadence_spm": 172.0,
  "avg_bike_cadence_rpm": null,
  "avg_power_w": 250.0,
  "normalized_power_w": 260.0,
  "calories_kcal": 640.0,
  "training_load": 120.6,
  "aerobic_training_effect": 3.1,
  "anaerobic_training_effect": 0.5
}
"#;
    assert_eq!(get(&["--json"]), expected);
    let csv = get(&["--csv"]);
    assert!(csv.starts_with("id,name,description,"), "{csv}");
    assert!(
        csv.contains("\n101,Morning,\"Easy\nand flat\",running,"),
        "{csv}"
    );
    let plain = get(&[]);
    for line in [
        "Description\tEasy and flat",
        "Avg speed\t9.0 km/h (6:40 /km)",
        "Avg cadence\t172 steps/min",
    ] {
        assert!(plain.lines().any(|l| l == line), "{line}: {plain}");
    }
    assert!(get(&["--json"]).contains("\"start_time\": null"));
    assert_eq!(get(&["--json"]), "");
    let line = "GET /activity-service/activity/101 HTTP/1.1";
    assert_eq!(garmin.request_lines()[1..], [line; 5]);
}

#[test]
fn types_list_each_main_sport_then_its_sub_sports() {
    let types = r#"[
      {"key": "trail_running", "parent": "running"},
      {"key": "cycling"},
      {"key": "running", "parent": null},
      {"key": "treadmill_running", "parent": "running"}
    ]"#;
    let garmin = garmin(
        "activities-types",
        &[types, r#"[{"key": "running"}]"#, "[]"],
    );
    let out = garmin.run(&["activities", "types", "--csv"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "sport,main_sport\ncycling,\nrunning,\ntrail_running,running\ntreadmill_running,running\n"
    );
    assert_eq!(
        garmin.request_lines().pop().unwrap(),
        "GET /activity-service/activity/activityTypes/simple HTTP/1.1"
    );

    let out = garmin.run(&["activities", "types", "--json"]);
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "[\n  {\n    \"sport\": \"running\",\n    \"main_sport\": null\n  }\n]\n"
    );

    let out = garmin.run(&["activities", "types", "--json"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stderr(&out).contains("No data."), "{}", stderr(&out));
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "[]\n");
}
