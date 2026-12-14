//! All values are invented.

// clippy.toml only exempts #[test] functions, not helpers.
#![allow(clippy::unwrap_used)]

mod common;

use jiff::{ToSpan, ZonedDateTime, civil::Date};

use common::{Garmin, Reply, reply, stderr, token};

fn today() -> Date {
    ZonedDateTime::now().date()
}

fn ago(days: i32) -> Date {
    today().saturating_sub(days.days())
}

/// The range a request asks for: a day more on each side of the window.
fn asked(from: Date, to: Date) -> String {
    let (from, to) = (from.yesterday().unwrap(), to.tomorrow().unwrap());
    format!("{from}..{to}")
}

/// The tests compare dates with the command's, which would differ across midnight.
fn near_midnight() -> bool {
    ZonedDateTime::now().time() >= jiff::civil::time(23, 59, 0, 0)
}

/// An activity that started at 07:30 on `day`.
fn activity(id: u64, day: Date) -> String {
    format!(r#"{{"activityId": {id}, "startTimeLocal": "{day} 07:30:00", "distance": 5000.0}}"#)
}

/// Empty answers, which is how Garmin says there is no data, for the other kinds.
fn empty(count: usize) -> Vec<Reply> {
    (0..count).map(|_| reply(200, "")).collect()
}

/// Garmin's list of activity types, which a first sync fetches last.
fn types() -> Vec<Reply> {
    vec![reply(200, r#"[{"key": "running", "parent": null}]"#)]
}

/// `replies` after the token.
fn garmin(test: &str, replies: Vec<Vec<Reply>>) -> Garmin {
    let mut all = vec![token("a", 86400)];
    all.extend(replies.into_iter().flatten());
    Garmin::new(test, all)
}

fn list(activities: &[String]) -> String {
    format!("[{}]", activities.join(","))
}

fn status(garmin: &Garmin) -> String {
    let out = garmin.run(&["store", "status", "--csv"]);
    assert!(out.status.success(), "{}", stderr(&out));
    String::from_utf8(out.stdout).unwrap()
}

/// The date range of each request for activities.
fn ranges(garmin: &Garmin) -> Vec<String> {
    garmin
        .request_lines()
        .iter()
        .filter(|line| line.contains("/activities/search/activities"))
        .map(|line| {
            let field = |name: &str| {
                let start = line.find(&format!("{name}=")).unwrap() + name.len() + 1;
                line[start..start + 10].to_owned()
            };
            format!("{}..{}", field("startDate"), field("endDate"))
        })
        .collect()
}

#[test]
fn sync_keeps_a_year_then_fetches_the_last_week_again() {
    if near_midnight() {
        return;
    }
    let first = list(&[
        activity(1, ago(2)),
        activity(4, ago(7)),
        activity(2, ago(100)),
    ]);
    // Activity 1 was deleted, and 3 is new. Activity 4 is the day before the window, which Garmin
    // also sends, and must not be stored twice.
    let second = list(&[activity(3, ago(1)), activity(4, ago(7))]);
    // A first sync of 365 days: 1 request for activities, then 18 for the other kinds, 12 of them
    // for sleep, and 1 for the activity types. A later one: 1 per kind, and the types are kept.
    let garmin = garmin(
        "sync",
        vec![
            vec![reply(200, first.as_str())],
            empty(18),
            types(),
            vec![reply(200, second.as_str())],
            empty(5),
        ],
    );

    let out = garmin.run(&["sync"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(out.stdout.is_empty());
    assert!(
        stderr(&out).contains(&format!(
            "activities: {} to {}, 3 fetched",
            ago(364),
            today()
        )),
        "{}",
        stderr(&out)
    );
    assert_eq!(ranges(&garmin), [asked(ago(364), today())]);

    let out = garmin.run(&["sync"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(ranges(&garmin)[1], asked(ago(6), today()));

    let csv = status(&garmin);
    assert!(
        csv.starts_with(&format!(
            "kind,first_date,last_date,records,synced_at\nactivities,{},{},3,",
            ago(364),
            today()
        )),
        "{csv}"
    );
    // Garmin's JSON is kept as sent, under the day the activity started.
    let month = ago(100).strftime("%Y-%m").to_string();
    // One folder per host, next to its lock file.
    let host = std::fs::read_dir(garmin.state_dir.join("store"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.is_dir())
        .unwrap();
    let stored = host.join(format!("activities/{month}.json"));
    let text = std::fs::read_to_string(stored).unwrap();
    assert!(text.contains(r#""activityId":2"#), "{text}");
    assert!(text.contains(r#""distance":5000.0"#), "{text}");
}

#[test]
fn an_interrupted_sync_continues_where_it_stopped() {
    if near_midnight() {
        return;
    }
    let since = ago(500).to_string();
    let garmin = garmin(
        "sync-resume",
        vec![
            vec![
                reply(200, list(&[activity(1, ago(10))]).as_str()),
                reply(500, ""),
                reply(200, "[]"),
                reply(200, list(&[activity(2, ago(400))]).as_str()),
            ],
            // The 500 stops the first run before the other kinds. The second fetches their 501
            // days: 2 for daily, weight and VO2 max each, 3 for HRV and 17 for sleep, then 1 for
            // the activity types.
            empty(26),
            types(),
        ],
    );

    let out = garmin.run(&["sync", "--since", &since]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out)
            .contains("Stopped while fetching activities. What was fetched before is kept."),
        "{}",
        stderr(&out)
    );
    // The first window was kept.
    assert!(status(&garmin).contains(&format!("activities,{},{},1,", ago(364), today())));

    let out = garmin.run(&["sync", "--since", &since]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        ranges(&garmin),
        [
            asked(ago(364), today()),
            asked(ago(500), ago(365)),
            asked(ago(6), today()),
            asked(ago(500), ago(365)),
        ]
    );
    assert!(status(&garmin).contains(&format!("activities,{},{},2,", ago(500), today())));
    // The token, 2 activity requests in each run, and the 27 above.
    assert_eq!(garmin.count(), 32);
}

#[test]
fn sync_keeps_each_kind_of_health_data() {
    if near_midnight() {
        return;
    }
    let day = today();
    let answers = [
        "[]".to_owned(),
        format!(r#"{{"data": [{{"calendarDate": "{day}", "totalSteps": 9000}}]}}"#),
        format!(r#"{{"dailyWeightSummaries": [{{"summaryDate": "{day}"}}]}}"#),
        format!(r#"[{{"generic": {{"calendarDate": "{day}", "vo2MaxValue": 50}}}}]"#),
        format!(r#"{{"hrvSummaries": [{{"calendarDate": "{day}", "lastNightAvg": 60}}]}}"#),
        format!(r#"[{{"calendarDate": "{day}", "sleepScore": 80}}]"#),
        r#"[{"key": "running", "parent": null}]"#.to_owned(),
    ];
    let garmin = garmin(
        "sync-health",
        vec![answers.iter().map(|a| reply(200, a.as_str())).collect()],
    );
    let out = garmin.run(&["sync", "--since", &day.to_string()]);
    assert!(out.status.success(), "{}", stderr(&out));

    let paths: Vec<_> = garmin
        .request_lines()
        .iter()
        .skip(1)
        .map(|line| line.split(['?', ' ']).nth(1).unwrap().to_owned())
        .collect();
    assert_eq!(
        paths,
        [
            "/activitylist-service/activities/search/activities".to_owned(),
            "/usersummary-service/v2/dailysummaries".to_owned(),
            format!("/weight-service/weight/range/{day}/{day}"),
            format!("/metrics-service/metrics/maxmet/daily/{day}/{day}"),
            format!("/hrv-service/hrv/daily/{day}/{day}"),
            "/sleep-service/sleep/dailySleepSummariesByDate".to_owned(),
            "/activity-service/activity/activityTypes/simple".to_owned(),
        ]
    );
    let csv = status(&garmin);
    for kind in ["daily", "sleep", "hrv", "weight", "vo2max"] {
        assert!(
            csv.contains(&format!("\n{kind},{day},{day},1,")),
            "{kind}: {csv}"
        );
    }
    assert!(
        csv.contains(&format!("\nactivities,{day},{day},0,")),
        "{csv}"
    );
}

#[test]
fn a_kind_garmin_refuses_does_not_stop_the_others() {
    if near_midnight() {
        return;
    }
    let day = today();
    let vo2max = format!(r#"[{{"generic": {{"calendarDate": "{day}"}}}}]"#);
    let garmin = garmin(
        "sync-refused",
        vec![
            empty(2),
            // Weight refused, VO2 max still stored, and the rest still asked for.
            vec![reply(404, ""), reply(200, vo2max.as_str())],
            empty(2),
            types(),
        ],
    );
    let out = garmin.run(&["sync", "--since", &day.to_string()]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("Stopped while fetching weight."),
        "{}",
        stderr(&out)
    );
    assert!(
        !stderr(&out).contains("Run garmin sync again"),
        "{}",
        stderr(&out)
    );
    assert_eq!(garmin.count(), 8);
    let csv = status(&garmin);
    assert!(csv.contains(&format!("\nvo2max,{day},{day},1,")), "{csv}");
    assert!(!csv.contains("\nweight,"), "{csv}");
}

#[test]
fn since_before_2000_is_refused_before_any_request() {
    let garmin = Garmin::new("sync-since", vec![]);
    let out = garmin.run(&["sync", "--since", "1026-01-01"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("2000 or later"), "{}", stderr(&out));
    assert_eq!(garmin.count(), 0);
}

#[test]
fn a_rate_limit_stops_sync_with_what_it_has() {
    let garmin = Garmin::new("sync-limit", vec![token("a", 86400), reply(429, "")]);
    let out = garmin.run(&["sync"]);
    assert_eq!(out.status.code(), Some(5));
    assert!(
        stderr(&out).contains("Run garmin sync again later to continue."),
        "{}",
        stderr(&out)
    );
}

#[test]
fn store_status_and_clear_send_no_request() {
    let garmin = Garmin::new("store-empty", vec![]);
    let out = garmin.run(&["store", "status"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stderr(&out).contains("No data."), "{}", stderr(&out));

    let out = garmin.run(&["store", "clear"]);
    assert!(out.status.success());
    assert!(
        stderr(&out).contains("There was no store."),
        "{}",
        stderr(&out)
    );
    assert_eq!(garmin.count(), 0);
}

#[test]
fn store_clear_deletes_the_history() {
    let garmin = garmin(
        "store-clear",
        vec![
            vec![reply(200, list(&[activity(1, ago(1))]).as_str())],
            empty(18),
            types(),
        ],
    );
    assert!(garmin.run(&["sync"]).status.success());
    let out = garmin.run(&["store", "clear"]);
    assert!(out.status.success());
    assert!(stderr(&out).starts_with("Deleted "), "{}", stderr(&out));
    assert_eq!(status(&garmin), "");
}

#[test]
fn store_clear_never_uses_an_unknown_host_as_a_folder() {
    let garmin = Garmin::new("store-host", vec![]);
    let keep = garmin.state_dir.join("keep");
    std::fs::create_dir_all(&keep).unwrap();
    for host in ["", "http://127.0.0.1:1/.."] {
        let out = garmin.finish(
            garmin
                .command(&["store", "clear"])
                .env("GARMIN_PERSONAL_API_BASE_URL", host),
            "",
        );
        assert_eq!(out.status.code(), Some(1), "{host}");
    }
    assert!(keep.exists());
    assert_eq!(garmin.count(), 0);
}
