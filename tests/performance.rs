//! All values are invented.

// clippy.toml only exempts #[test] functions, not helpers.
#![allow(clippy::unwrap_used)]

mod common;

use common::{Garmin, reply, stderr, token};

/// Newest first, as Garmin sends them. Activities 2 and 4 tie on 1 km, and activity 4 has a
/// 5 km time of 0.
const ACTIVITIES: &str = r#"[
  {"activityId": 5, "startTimeLocal": "2026-03-25 07:00:00", "activityType": {"typeKey": "running"}},
  {"activityId": 4, "activityName": "Track", "startTimeLocal": "2026-03-20 07:00:00",
   "activityType": {"typeKey": "running"}, "fastestSplit_1000": 200, "fastestSplit_5000": 0},
  {"activityId": 3, "activityName": "Hills", "startTimeLocal": "2026-03-10 07:00:00",
   "activityType": {"typeKey": "trail_running"}, "fastestSplit_1000": 210,
   "fastestSplit_5000": 1300},
  {"activityId": 2, "activityName": "Easy", "startTimeLocal": "2026-03-05 07:00:00",
   "activityType": {"typeKey": "running"}, "fastestSplit_1000": 200},
  {"activityId": 1, "activityName": "Long", "startTimeLocal": "2026-03-01 07:00:00",
   "activityType": {"typeKey": "running"}, "fastestSplit_1609": 330, "fastestSplit_5000": 1250}
]"#;

fn garmin(test: &str, body: &str) -> Garmin {
    Garmin::new(test, vec![token("a", 86400), reply(200, body)])
}

fn bests(garmin: &Garmin, args: &[&str]) -> String {
    let out = garmin.run(&[&["performance", "bests"], args].concat());
    assert!(out.status.success(), "{args:?}: {}", stderr(&out));
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn bests_keep_the_fastest_and_first_time_per_distance() {
    let garmin = garmin("bests", ACTIVITIES);
    let args = ["--csv", "--from", "2026-03-01", "--to", "2026-03-31"];
    assert_eq!(
        bests(&garmin, &args),
        "distance_m,duration_s,date,sport,activity_id,activity_name\n\
         1000.0,200.0,2026-03-05,running,2,Easy\n\
         1609.344,330.0,2026-03-01,running,1,Long\n\
         5000.0,1250.0,2026-03-01,running,1,Long\n"
    );
    assert_eq!(garmin.count(), 2);
    let request = garmin.request_lines().pop().unwrap();
    assert!(request.contains("activityType=running"), "{request}");
    assert!(request.contains("startDate=2026-03-01"), "{request}");
    assert!(request.contains("endDate=2026-03-31"), "{request}");

    let garmin = self::garmin("bests-plain", ACTIVITIES);
    let first = bests(&garmin, &[]).lines().next().unwrap().to_owned();
    assert_eq!(first, "1 km\t0:03:20\t2026-03-05\trunning\t2\tEasy");
}

#[test]
fn bests_cover_the_last_year_of_one_sport() {
    let garmin = garmin("bests-sport", "[]");
    assert_eq!(
        bests(&garmin, &["--sport", "trail_running", "--json"]),
        "[]\n"
    );
    let request = garmin.request_lines().pop().unwrap();
    assert!(
        request.contains("activitySubType=trail_running"),
        "{request}"
    );
    let date = |name: &str| -> jiff::civil::Date {
        request.split(&format!("{name}=")).nth(1).unwrap()[..10]
            .parse()
            .unwrap()
    };
    assert_eq!((date("endDate") - date("startDate")).get_days(), 364);
}

#[test]
fn bests_read_each_distance_from_its_own_field() {
    let keys = [
        91, 100, 400, 457, 750, 914, 1000, 1500, 1508, 1609, 5000, 10000, 21098, 40000, 42195,
    ];
    // Each time is the number in the field's name, so a swapped field shows.
    let fields: Vec<String> = keys
        .iter()
        .map(|k| format!(r#""fastestSplit_{k}": {k}"#))
        .collect();
    let body = format!(r#"[{{"activityId": 1, {}}}]"#, fields.join(", "));
    let garmin = garmin("bests-fields", &body);
    let out = bests(&garmin, &["--csv", "--sport", "swimming"]);
    let rows: Vec<String> = out
        .lines()
        .skip(1)
        .map(|l| l.split(',').take(2).collect::<Vec<_>>().join(","))
        .collect();
    assert_eq!(
        rows,
        [
            "91.44,91.0",
            "100.0,100.0",
            "400.0,400.0",
            "457.2,457.0",
            "750.0,750.0",
            "914.4,914.0",
            "1000.0,1000.0",
            "1500.0,1500.0",
            "1508.76,1508.0",
            "1609.344,1609.0",
            "5000.0,5000.0",
            "10000.0,10000.0",
            "21097.5,21098.0",
            "40000.0,40000.0",
            "42195.0,42195.0",
        ]
    );
}

/// Newest first. Activity 1 has no heart rate, activity 4 a heart rate of 0, activity 5 speeds of
/// 0, and activity 2, on a treadmill, a grade-adjusted speed of 0, which is none.
const EFFICIENCY: &str = r#"[
  {"activityId": 3, "activityName": "Hills", "startTimeLocal": "2026-03-10 07:00:00",
   "activityType": {"typeKey": "trail_running"}, "duration": 3600, "averageHR": 144,
   "averageSpeed": 2.5, "avgGradeAdjustedSpeed": 3.0},
  {"activityId": 2, "activityName": "Treadmill", "startTimeLocal": "2026-03-05 07:00:00",
   "activityType": {"typeKey": "treadmill_running"}, "duration": 1800, "averageHR": 140,
   "averageSpeed": 2.8, "avgGradeAdjustedSpeed": 0},
  {"activityId": 5, "startTimeLocal": "2026-03-03 07:00:00", "activityType": {"typeKey": "running"},
   "averageHR": 150, "averageSpeed": 0, "avgGradeAdjustedSpeed": 0},
  {"activityId": 4, "startTimeLocal": "2026-03-02 07:00:00", "activityType": {"typeKey": "running"},
   "averageHR": 0, "averageSpeed": 3.0},
  {"activityId": 1, "startTimeLocal": "2026-03-01 07:00:00",
   "activityType": {"typeKey": "running"}, "averageSpeed": 3.0}
]"#;

fn efficiency(garmin: &Garmin, args: &[&str]) -> String {
    let out = garmin.run(&[&["performance", "efficiency"], args].concat());
    assert!(out.status.success(), "{args:?}: {}", stderr(&out));
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn efficiency_prefers_grade_adjusted_speed_and_needs_a_heart_rate() {
    let garmin = garmin("efficiency", EFFICIENCY);
    let args = ["--csv", "--from", "2026-03-01", "--to", "2026-03-31"];
    assert_eq!(
        efficiency(&garmin, &args),
        "date,sport,activity_id,activity_name,duration_s,average_hr_bpm,average_speed_m_s,\
         grade_adjusted_speed_m_s,efficiency_m_per_beat\n\
         2026-03-05,treadmill_running,2,Treadmill,1800.0,140.0,2.8,,1.2\n\
         2026-03-10,trail_running,3,Hills,3600.0,144.0,2.5,3.0,1.25\n"
    );
    assert_eq!(garmin.count(), 2);
    let request = garmin.request_lines().pop().unwrap();
    assert!(request.contains("activityType=running"), "{request}");

    let garmin = self::garmin("efficiency-plain", EFFICIENCY);
    let last = efficiency(&garmin, &[]).lines().last().unwrap().to_owned();
    assert_eq!(
        last,
        "2026-03-10\ttrail_running\t1:00:00\t144\t9.0 km/h (6:40 /km)\t\
         10.8 km/h (5:33 /km)\t1.25\t3\tHills"
    );
}

#[test]
fn efficiency_covers_the_last_90_days_of_one_sport() {
    let garmin = garmin("efficiency-sport", "[]");
    assert_eq!(
        efficiency(&garmin, &["--sport", "cycling", "--json"]),
        "[]\n"
    );
    let request = garmin.request_lines().pop().unwrap();
    assert!(request.contains("activityType=cycling"), "{request}");
    let date = |name: &str| -> jiff::civil::Date {
        request.split(&format!("{name}=")).nth(1).unwrap()[..10]
            .parse()
            .unwrap()
    };
    assert_eq!((date("endDate") - date("startDate")).get_days(), 89);
}

/// Out of order, with a day that has only the whole value, a cycling-only day, and the extra
/// fields Garmin sends.
const VO2MAX: &str = r#"[
  {"generic": {"calendarDate": "2026-03-05", "vo2MaxValue": 49.0}, "cycling": null},
  {"generic": {"calendarDate": "2026-03-02", "vo2MaxPreciseValue": 51.3, "vo2MaxValue": 51.0,
               "sport": "RUNNING", "subSport": "GENERIC"}, "cycling": null},
  {"generic": null, "cycling": {"calendarDate": "2026-03-09", "vo2MaxPreciseValue": 48.5}}
]"#;

fn vo2max(garmin: &Garmin, args: &[&str]) -> String {
    let out = garmin.run(&[&["performance", "vo2max"], args].concat());
    assert!(out.status.success(), "{args:?}: {}", stderr(&out));
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn vo2max_prefers_the_precise_value_and_sorts_by_date() {
    let garmin = garmin("vo2max", VO2MAX);
    let args = ["--csv", "--from", "2026-03-01", "--to", "2026-03-31"];
    assert_eq!(
        vo2max(&garmin, &args),
        "date,vo2max_ml_kg_min,cycling_vo2max_ml_kg_min\n\
         2026-03-02,51.3,\n\
         2026-03-05,49.0,\n\
         2026-03-09,,48.5\n"
    );
    let request = garmin.request_lines().pop().unwrap();
    assert!(
        request.contains("/metrics-service/metrics/maxmet/daily/2026-03-01/2026-03-31"),
        "{request}"
    );
}

#[test]
fn vo2max_covers_the_last_90_days_and_no_data_is_a_success() {
    let garmin = garmin("vo2max-default", "[]");
    assert_eq!(vo2max(&garmin, &["--json"]), "[]\n");
    let request = garmin.request_lines().pop().unwrap();
    let dates: Vec<jiff::civil::Date> = request
        .split("/daily/")
        .nth(1)
        .unwrap()
        .split([' ', '/', '?'])
        .take(2)
        .map(|d| d.parse().unwrap())
        .collect();
    assert_eq!((dates[1] - dates[0]).get_days(), 89);
}
