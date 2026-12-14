//! All values are invented.

// clippy.toml only exempts #[test] functions, not helpers.
#![allow(clippy::unwrap_used)]

mod common;

use jiff::{ToSpan, ZonedDateTime, civil::Date};

use common::{Garmin, reply, stderr, token};

fn today() -> Date {
    ZonedDateTime::now().date()
}

fn ago(days: i32) -> Date {
    today().saturating_sub(days.days())
}

/// An activity that started at 07:30 on `day`.
fn activity(id: u64, day: Date) -> String {
    format!(r#"{{"activityId": {id}, "startTimeLocal": "{day} 07:30:00", "distance": 5000.0}}"#)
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
    let first = list(&[activity(1, ago(2)), activity(2, ago(100))]);
    // Activity 1 was deleted, and 3 is new.
    let second = list(&[activity(3, ago(1))]);
    let garmin = Garmin::new(
        "sync",
        vec![
            token("a", 86400),
            reply(200, first.as_str()),
            reply(200, second.as_str()),
        ],
    );

    let out = garmin.run(&["sync"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(out.stdout.is_empty());
    assert!(
        stderr(&out).contains(&format!(
            "activities: {} to {}, 2 fetched",
            ago(364),
            today()
        )),
        "{}",
        stderr(&out)
    );
    assert_eq!(ranges(&garmin), [format!("{}..{}", ago(364), today())]);

    let out = garmin.run(&["sync"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(ranges(&garmin)[1], format!("{}..{}", ago(6), today()));

    let csv = status(&garmin);
    assert!(
        csv.starts_with(&format!(
            "kind,from,to,records,synced_at\nactivities,{},{},2,",
            ago(364),
            today()
        )),
        "{csv}"
    );
    // Garmin's JSON is kept as sent, under the day the activity started.
    let month = ago(100).strftime("%Y-%m").to_string();
    // One folder per host.
    let stored = std::fs::read_dir(garmin.state_dir.join("store"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
        .join(format!("activities/{month}.json"));
    let text = std::fs::read_to_string(stored).unwrap();
    assert!(text.contains(r#""activityId":2"#), "{text}");
    assert!(text.contains(r#""distance":5000.0"#), "{text}");
}

#[test]
fn an_interrupted_sync_continues_where_it_stopped() {
    let since = ago(500).to_string();
    let garmin = Garmin::new(
        "sync-resume",
        vec![
            token("a", 86400),
            reply(200, list(&[activity(1, ago(10))]).as_str()),
            reply(500, ""),
            reply(200, "[]"),
            reply(200, list(&[activity(2, ago(400))]).as_str()),
        ],
    );

    let out = garmin.run(&["sync", "--since", &since]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out)
            .contains("Stopped while fetching activities. Run garmin sync again to continue."),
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
            format!("{}..{}", ago(364), today()),
            format!("{}..{}", ago(500), ago(365)),
            format!("{}..{}", ago(6), today()),
            format!("{}..{}", ago(500), ago(365)),
        ]
    );
    assert!(status(&garmin).contains(&format!("activities,{},{},2,", ago(500), today())));
}

#[test]
fn a_rate_limit_stops_sync_with_what_it_has() {
    let garmin = Garmin::new("sync-limit", vec![token("a", 86400), reply(429, "")]);
    let out = garmin.run(&["sync"]);
    assert_eq!(out.status.code(), Some(5));
    assert!(
        stderr(&out).contains("Run garmin sync again"),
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
    let garmin = Garmin::new(
        "store-clear",
        vec![
            token("a", 86400),
            reply(200, list(&[activity(1, ago(1))]).as_str()),
        ],
    );
    assert!(garmin.run(&["sync"]).status.success());
    let out = garmin.run(&["store", "clear"]);
    assert!(out.status.success());
    assert!(stderr(&out).starts_with("Deleted "), "{}", stderr(&out));
    assert_eq!(status(&garmin), "");
}
