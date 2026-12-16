//! All values are invented.

// clippy.toml only exempts #[test] functions, not helpers.
#![allow(clippy::unwrap_used)]

mod common;

use common::{Garmin, reply, stderr, token};

/// Two runs, a ride and an activity without a sport or start time. The second run has no
/// elevation, load or zone times.
const ACTIVITIES: &str = r#"[
  {"activityId": 4, "distance": 1000},
  {"activityId": 3, "startTimeLocal": "2026-03-10 07:00:00", "activityType": {"typeKey": "running"},
   "distance": 5000, "duration": 1800},
  {"activityId": 2, "startTimeLocal": "2026-03-04 18:00:00", "activityType": {"typeKey": "cycling"},
   "distance": 30000, "duration": 4500, "elevationGain": 200, "activityTrainingLoad": 80,
   "hrTimeInZone_1": 900, "hrTimeInZone_2": 1800, "hrTimeInZone_3": 1800, "hrTimeInZone_4": 0,
   "hrTimeInZone_5": 0},
  {"activityId": 1, "startTimeLocal": "2026-03-02 08:00:00", "activityType": {"typeKey": "running"},
   "distance": 10000, "duration": 3600, "elevationGain": 100, "activityTrainingLoad": 100,
   "hrTimeInZone_1": 500, "hrTimeInZone_2": 1200, "hrTimeInZone_3": 1200, "hrTimeInZone_4": 500,
   "hrTimeInZone_5": 100}
]"#;

fn garmin(test: &str, body: &str) -> Garmin {
    Garmin::new(test, vec![token("a", 86400), reply(200, body)])
}

fn training(garmin: &Garmin, args: &[&str]) -> String {
    let out = garmin.run(&[&["training"], args].concat());
    assert!(out.status.success(), "{args:?}: {}", stderr(&out));
    String::from_utf8(out.stdout).unwrap()
}

/// The dates of the one activity list request.
fn requested(garmin: &Garmin) -> (String, String) {
    let line = garmin.request_lines().pop().unwrap();
    let date = |name: &str| line.split(&format!("{name}=")).nth(1).unwrap()[..10].to_owned();
    (date("startDate"), date("endDate"))
}

#[test]
fn summary_totals_each_sport() {
    let garmin = garmin("training-summary", ACTIVITIES);
    let args = [
        "summary",
        "--csv",
        "--from",
        "2026-03-01",
        "--to",
        "2026-03-31",
    ];
    assert_eq!(
        training(&garmin, &args),
        "sport,activities,distance_m,duration_s,elevation_gain_m,training_load\n\
         running,2,15000.0,5400.0,100.0,100.0\n\
         cycling,1,30000.0,4500.0,200.0,80.0\n\
         ,1,1000.0,0.0,0.0,0.0\n"
    );
    assert_eq!(garmin.count(), 2);
    assert_eq!(
        requested(&garmin),
        ("2026-03-01".into(), "2026-03-31".into())
    );
}

#[test]
fn volume_starts_on_a_monday_and_keeps_empty_weeks() {
    let garmin = garmin("training-volume", ACTIVITIES);
    let args = [
        "volume",
        "--csv",
        "--from",
        "2026-03-04",
        "--to",
        "2026-03-17",
    ];
    assert_eq!(
        training(&garmin, &args),
        "period_start,activities,distance_m,duration_s,elevation_gain_m,training_load\n\
         2026-03-02,2,40000.0,8100.0,300.0,180.0\n\
         2026-03-09,1,5000.0,1800.0,0.0,0.0\n\
         2026-03-16,0,0.0,0.0,0.0,0.0\n"
    );
    assert_eq!(
        requested(&garmin),
        ("2026-03-02".into(), "2026-03-17".into())
    );
}

#[test]
fn volume_by_month() {
    let garmin = garmin("training-volume-month", ACTIVITIES);
    let args = [
        "volume",
        "--by",
        "month",
        "--from",
        "2026-03-04",
        "--to",
        "2026-04-02",
    ];
    assert_eq!(
        training(&garmin, &args),
        "2026-03-01\t3\t45.00\t2:45:00\t300 m\t180\n2026-04-01\t0\t0.00\t0:00:00\t0 m\t0\n"
    );
    assert_eq!(
        requested(&garmin),
        ("2026-03-01".into(), "2026-04-02".into())
    );
}

#[test]
fn zones_add_up_to_all_the_time_in_zones() {
    let replies = vec![
        token("a", 86400),
        reply(200, ACTIVITIES),
        reply(200, ACTIVITIES),
    ];
    let garmin = Garmin::new("training-zones", replies);
    let args = [
        "zones",
        "--csv",
        "--from",
        "2026-03-01",
        "--to",
        "2026-03-31",
    ];
    assert_eq!(
        training(&garmin, &args),
        "zone,duration_s,share_pct\n1,1400.0,17.5\n2,3000.0,37.5\n3,3000.0,37.5\n4,500.0,6.25\n5,100.0,1.25\n"
    );
    let plain = training(&garmin, &args[..1]);
    assert_eq!(plain.lines().next(), Some("1\t0:23:20\t18%"));
}

#[test]
fn load_averages_include_the_days_before_the_range() {
    let garmin = garmin("training-load", ACTIVITIES);
    let args = [
        "load",
        "--csv",
        "--from",
        "2026-03-10",
        "--to",
        "2026-03-11",
    ];
    assert_eq!(
        training(&garmin, &args),
        "date,training_load,load_7d_avg,load_28d_avg\n\
         2026-03-10,0.0,11.428571428571429,6.428571428571429\n\
         2026-03-11,0.0,0.0,6.428571428571429\n"
    );
    assert_eq!(
        requested(&garmin),
        ("2026-02-11".into(), "2026-03-11".into())
    );

    // The day itself is part of both averages.
    let garmin = self::garmin("training-load-same-day", ACTIVITIES);
    let args = ["load", "--from", "2026-03-04", "--to", "2026-03-04"];
    assert_eq!(training(&garmin, &args), "2026-03-04\t80\t26\t6\n");
}

#[test]
fn defaults() {
    let days = |(from, to): (String, String)| {
        let from: jiff::civil::Date = from.parse().unwrap();
        let to: jiff::civil::Date = to.parse().unwrap();
        (from, to.duration_since(from).as_hours() / 24)
    };
    for (command, expected) in [("summary", 27), ("zones", 27), ("load", 54)] {
        let garmin = garmin(&format!("training-default-{command}"), "[]");
        training(&garmin, &[command]);
        assert_eq!(days(requested(&garmin)).1, expected, "{command}");
    }
    let garmin = garmin("training-default-volume", "[]");
    // The current week, and the 11 or 12 before it that the last 84 days reach.
    let weeks = training(&garmin, &["volume"]).lines().count();
    assert!((12..=13).contains(&weeks), "{weeks}");
    let (from, length) = days(requested(&garmin));
    assert_eq!(from.weekday(), jiff::civil::Weekday::Monday);
    assert!((83..=89).contains(&length), "{length}");
}

#[test]
fn no_data_is_a_success() {
    for command in ["summary", "zones"] {
        let garmin = garmin(&format!("training-none-{command}"), "[]");
        assert_eq!(training(&garmin, &[command, "--json"]), "[]\n");
    }
    let garmin = garmin(
        "training-no-zones",
        r#"[{"activityId": 1, "duration": 60}]"#,
    );
    assert_eq!(training(&garmin, &["zones", "--json"]), "[]\n");
}

#[test]
fn summary_can_count_sub_sports_as_their_main_sport() {
    let activities = r#"[
      {"activityId": 3, "activityType": {"typeKey": "made_up_sport"}, "duration": 600},
      {"activityId": 2, "activityType": {"typeKey": "treadmill_running"}, "duration": 1800},
      {"activityId": 1, "activityType": {"typeKey": "running"}, "duration": 3600}
    ]"#;
    let types = r#"[
      {"key": "running", "parent": null},
      {"key": "treadmill_running", "parent": "running"},
      {"key": "cycling"}
    ]"#;
    let replies = vec![
        token("a", 86400),
        reply(200, activities),
        reply(200, activities),
        reply(200, types),
    ];
    let garmin = Garmin::new("training-main-sports", replies);
    let row = |line: &str| line.split(',').take(2).collect::<Vec<_>>().join(",");
    let sports = |args: &[&str]| -> Vec<String> {
        training(&garmin, args).lines().skip(1).map(row).collect()
    };

    assert_eq!(
        sports(&["summary", "--csv"]),
        ["running,1", "treadmill_running,1", "made_up_sport,1"]
    );
    assert_eq!(garmin.count(), 2);

    assert_eq!(
        sports(&["summary", "--csv", "--main-sports"]),
        ["running,2", "made_up_sport,1"]
    );
    assert_eq!(garmin.count(), 4);
    let types_request = garmin.request_lines().pop().unwrap();
    assert!(types_request.contains("/activity-service/activity/activityTypes/simple"));

    // Without activities, the types are not needed.
    let garmin = self::garmin("training-main-sports-empty", "[]");
    assert_eq!(
        training(&garmin, &["summary", "--main-sports", "--json"]),
        "[]\n"
    );
    assert_eq!(garmin.count(), 2);
}

#[test]
fn fitness_counts_126_days_before_the_range() {
    let garmin = garmin("training-fitness", ACTIVITIES);
    let args = [
        "fitness",
        "--csv",
        "--from",
        "2026-03-04",
        "--to",
        "2026-03-04",
    ];
    let (fit, tired) = (1.0 - (-1.0 / 42.0_f64).exp(), 1.0 - (-1.0 / 7.0_f64).exp());
    // 100 two days before, and 80 on the day.
    let fitness = fit * (100.0 * (-2.0 / 42.0_f64).exp() + 80.0);
    let fatigue = tired * (100.0 * (-2.0 / 7.0_f64).exp() + 80.0);
    let csv = training(&garmin, &args);
    let row: Vec<f64> = csv
        .lines()
        .nth(1)
        .unwrap()
        .split(',')
        .skip(1)
        .map(|v| v.parse().unwrap())
        .collect();
    assert_eq!(
        csv.lines().next(),
        Some("date,training_load,fitness,fatigue,form")
    );
    assert_eq!(row[0], 80.0);
    assert!((row[1] - fitness).abs() < 1e-9, "{csv}");
    assert!((row[2] - fatigue).abs() < 1e-9, "{csv}");
    assert!((row[3] - (fitness - fatigue)).abs() < 1e-9, "{csv}");
    assert_eq!(
        requested(&garmin),
        ("2025-10-29".into(), "2026-03-04".into())
    );
    // The token and one page of activities.
    assert_eq!(garmin.count(), 2);
}

#[test]
fn a_form_just_below_0_prints_as_0() {
    // 4 March: a load of 1 the day before gives a form of about -0.1.
    let one = r#"[{"activityId": 1, "startTimeLocal": "2026-03-03 08:00:00", "activityTrainingLoad": 1}]"#;
    let garmin = garmin("training-fitness-zero", one);
    let out = training(
        &garmin,
        &["fitness", "--from", "2026-03-04", "--to", "2026-03-04"],
    );
    assert_eq!(out, "2026-03-04\t0\t0\t0\t0\n");
}

#[test]
fn monotony_takes_whole_weeks_from_monday() {
    let garmin = garmin("training-monotony", ACTIVITIES);
    // Wednesday to the next Sunday: two weeks from Monday 2 March.
    let args = [
        "monotony",
        "--csv",
        "--from",
        "2026-03-04",
        "--to",
        "2026-03-15",
    ];
    let csv = training(&garmin, &args);
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(
        lines[0],
        "week_start,days,training_load,daily_load_mean,daily_load_sd,monotony,strain"
    );
    assert!(lines[1].starts_with("2026-03-02,7,180.0,"), "{csv}");
    // The second week's only activity has no load, so every day is 0.
    assert_eq!(lines[2], "2026-03-09,7,0.0,0.0,0.0,,");
    assert_eq!(
        requested(&garmin),
        ("2026-03-02".into(), "2026-03-15".into())
    );
    assert_eq!(garmin.count(), 2);

    // In JSON, empty is null.
    let garmin = self::garmin("training-monotony-json", ACTIVITIES);
    let args = [
        "monotony",
        "--json",
        "--from",
        "2026-03-09",
        "--to",
        "2026-03-10",
    ];
    let rows: serde_json::Value = serde_json::from_str(&training(&garmin, &args)).unwrap();
    assert_eq!(rows[0]["days"], 2);
    assert!(rows[0]["monotony"].is_null() && rows[0]["strain"].is_null());
}

#[test]
fn monotony_never_counts_days_after_today() {
    let today = jiff::ZonedDateTime::now().date();
    if jiff::ZonedDateTime::now().time() >= jiff::civil::time(23, 59, 0, 0) {
        return;
    }
    let later = today.saturating_add(jiff::ToSpan::days(13)).to_string();
    let garmin = garmin("training-monotony-future", "[]");
    let args = [
        "monotony",
        "--json",
        "--from",
        &today.to_string(),
        "--to",
        &later,
    ];
    let rows: serde_json::Value = serde_json::from_str(&training(&garmin, &args)).unwrap();
    let rows = rows.as_array().unwrap();
    // Only this week, and only its days up to today.
    assert_eq!(rows.len(), 1);
    let days = today.weekday().to_monday_one_offset();
    assert_eq!(rows[0]["days"], days);
}
