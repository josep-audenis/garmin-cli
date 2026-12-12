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
        &["--json", "--csv"],
    ] {
        let out = garmin.run(&[&["activities", "list"], args].concat());
        assert_eq!(out.status.code(), Some(2), "{args:?}: {}", stderr(&out));
    }
    assert_eq!(garmin.count(), 0);
}
