//! All values are invented.

// clippy.toml only exempts #[test] functions, not helpers.
#![allow(clippy::unwrap_used)]

mod common;

use common::{Garmin, reply, stderr, token};

/// Newest first, to check that the output is sorted. The second day has no data.
const DAYS: &str = r#"{"data": [
  {
    "calendarDate": "2026-02-02", "source": "garmin",
    "movement": {"steps": {"goal": 10000, "value": 12345, "distanceInMeters": 9876.5}, "pushes": null},
    "calories": {"burnedResting": 1600, "burnedActive": 700, "burnedTotal": 2300},
    "heartRate": {"minValue": 44, "maxValue": 171, "restingValue": 48},
    "intensityMinutes": {"goal": 150, "moderate": 20, "vigorous": 35},
    "stress": {
      "avgLevel": 27, "maxLevel": 93, "restDurationInMillis": 27000000,
      "lowStressDurationInMillis": 12600000, "mediumStressDurationInMillis": 3660000,
      "highStressDurationInMillis": 60000
    },
    "bodyBattery": {"minValue": 21, "maxValue": 88, "chargedValue": 67, "drainedValue": 60},
    "respiration": {"avgValue": 14, "minValue": 9, "maxValue": 22, "latestValue": 13},
    "pulseOx": {"avgValue": 96, "minValue": 89, "latestValue": 97, "avgAltitudeInMeters": 120.5},
    "hydration": {"goalInMl": 2500, "goalInFractionalMl": 2500.0, "consumedInMl": 1750}
  },
  {"calendarDate": "2026-02-01", "stress": null, "heartRate": {}}
]}"#;

/// Garmin sends these times as milliseconds, although its specification says text.
const NIGHTS: &str = r#"[{
  "calendarDate": "2026-02-02",
  "sleepStartTimestampLocal": 1769987400000, "sleepStartTimestampGMT": 1769983800000,
  "sleepEndTimestampLocal": 1770016800000, "sleepEndTimestampGMT": 1770013200000,
  "sleepScores": {"overall": {"value": 82, "qualifierKey": "GOOD"}, "stress": {"qualifierKey": "FAIR"}},
  "sleepTimeSeconds": 28800, "deepSleepSeconds": 5400, "lightSleepSeconds": 16200,
  "remSleepSeconds": 7200, "awakeSleepSeconds": 600, "napTimeSeconds": 0, "avgHeartRate": 49.5
}]"#;

const HRV: &str = r#"{"userProfilePk": 1, "hrvSummaries": [{
  "calendarDate": "2026-02-02", "weeklyAvg": 61, "lastNightAvg": 64, "lastNight5MinHigh": 92,
  "baseline": {"lowUpper": 50, "balancedLow": 54, "balancedUpper": 72}, "status": "BALANCED"
}]}"#;

fn garmin(test: &str, bodies: &[&str]) -> Garmin {
    let mut replies = vec![token("a", 86400)];
    replies.extend(bodies.iter().map(|body| reply(200, *body)));
    Garmin::new(test, replies)
}

fn health(garmin: &Garmin, args: &[&str]) -> String {
    let out = garmin.run(&[&["health"], args].concat());
    assert!(out.status.success(), "{args:?}: {}", stderr(&out));
    String::from_utf8(out.stdout).unwrap()
}

const FEBRUARY: [&str; 4] = ["--from", "2026-02-01", "--to", "2026-02-02"];

#[test]
fn csv_is_a_stable_contract() {
    for (command, body, expected) in [
        (
            "summary",
            DAYS,
            "date,steps,distance_m,calories_kcal,active_calories_kcal,moderate_intensity_min,vigorous_intensity_min,resting_hr_bpm,avg_stress,body_battery_high,body_battery_low\n\
             2026-02-01,,,,,,,,,,\n\
             2026-02-02,12345,9876.5,2300,700,20,35,48,27,88,21\n",
        ),
        (
            "steps",
            DAYS,
            "date,steps,steps_goal,distance_m\n2026-02-01,,,\n2026-02-02,12345,10000,9876.5\n",
        ),
        (
            "resting-hr",
            DAYS,
            "date,resting_hr_bpm,min_hr_bpm,max_hr_bpm\n2026-02-01,,,\n2026-02-02,48,44,171\n",
        ),
        (
            "stress",
            DAYS,
            "date,avg_stress,max_stress,rest_s,low_stress_s,medium_stress_s,high_stress_s\n\
             2026-02-01,,,,,,\n\
             2026-02-02,27,93,27000.0,12600.0,3660.0,60.0\n",
        ),
        (
            "body-battery",
            DAYS,
            "date,body_battery_high,body_battery_low,body_battery_charged,body_battery_drained\n\
             2026-02-01,,,,\n\
             2026-02-02,88,21,67,60\n",
        ),
        (
            "respiration",
            DAYS,
            "date,avg_brpm,min_brpm,max_brpm\n2026-02-01,,,\n2026-02-02,14,9,22\n",
        ),
        (
            "spo2",
            DAYS,
            "date,avg_spo2_pct,min_spo2_pct\n2026-02-01,,\n2026-02-02,96,89\n",
        ),
        (
            "hydration",
            DAYS,
            "date,consumed_ml,goal_ml\n2026-02-01,,\n2026-02-02,1750,2500\n",
        ),
        (
            "sleep",
            NIGHTS,
            "date,sleep_score,start_time,end_time,sleep_s,deep_s,light_s,rem_s,awake_s,nap_s,avg_hr_bpm\n\
             2026-02-02,82,2026-02-01T23:10:00+01:00,2026-02-02T07:20:00+01:00,28800.0,5400.0,16200.0,7200.0,600.0,0.0,49.5\n",
        ),
        (
            "hrv",
            HRV,
            "date,last_night_avg_ms,last_night_5min_high_ms,weekly_avg_ms,baseline_low_ms,baseline_high_ms,status\n\
             2026-02-02,64,92,61,54,72,BALANCED\n",
        ),
    ] {
        let garmin = garmin(&format!("health-csv-{command}"), &[body]);
        let args = [&[command, "--csv"][..], &FEBRUARY].concat();
        assert_eq!(health(&garmin, &args), expected, "{command}");
        assert_eq!(garmin.count(), 2, "{command}");
    }
}

#[test]
fn plain_columns() {
    for (command, body, expected) in [
        (
            "summary",
            DAYS,
            "2026-02-02\t12345\t9.88\t2300\t48\t27\t88\t21",
        ),
        ("steps", DAYS, "2026-02-02\t12345\t10000\t9.88"),
        ("resting-hr", DAYS, "2026-02-02\t48\t44\t171"),
        (
            "stress",
            DAYS,
            "2026-02-02\t27\t93\t7:30:00\t3:30:00\t1:01:00\t0:01:00",
        ),
        ("body-battery", DAYS, "2026-02-02\t88\t21\t67\t60"),
        ("respiration", DAYS, "2026-02-02\t14\t9\t22"),
        ("spo2", DAYS, "2026-02-02\t96\t89"),
        ("hydration", DAYS, "2026-02-02\t1750\t2500"),
        (
            "sleep",
            NIGHTS,
            "2026-02-02\t82\t23:10\t07:20\t8:00:00\t1:30:00\t4:30:00\t2:00:00\t0:10:00",
        ),
        ("hrv", HRV, "2026-02-02\t64\t61\t54\t72\tBALANCED"),
    ] {
        let garmin = garmin(&format!("health-plain-{command}"), &[body]);
        let out = health(&garmin, &[&[command][..], &FEBRUARY].concat());
        assert_eq!(out.lines().last(), Some(expected), "{command}");
    }
}

#[test]
fn missing_values_are_null_in_json() {
    let garmin = garmin("health-json", &[DAYS]);
    let out = health(
        &garmin,
        &[&["resting-hr", "--json"][..], &FEBRUARY].concat(),
    );
    let days: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(days[0]["date"], "2026-02-01");
    assert!(days[0]["resting_hr_bpm"].is_null());
    assert_eq!(days[1]["resting_hr_bpm"], 48);
}

#[test]
fn long_ranges_use_the_fewest_requests() {
    let year = ["--from", "2025-01-01", "--to", "2025-12-31"];
    let one = garmin("health-year", &[DAYS]);
    health(&one, &[&["resting-hr"][..], &year].concat());
    assert_eq!(
        one.request_lines()[1..],
        [
            "GET /usersummary-service/v2/dailysummaries?startDate=2025-01-01&endDate=2025-12-31 HTTP/1.1"
        ]
    );

    let three = garmin("health-sleep", &["[]", NIGHTS, "[]"]);
    let quarter = ["sleep", "--from", "2026-01-01", "--to", "2026-03-31"];
    assert_eq!(health(&three, &quarter).lines().count(), 1);
    let path = "GET /sleep-service/sleep/dailySleepSummariesByDate";
    assert_eq!(
        three.request_lines()[1..],
        [
            format!("{path}?startDate=2026-01-01&endDate=2026-01-31 HTTP/1.1"),
            format!("{path}?startDate=2026-02-01&endDate=2026-03-03 HTTP/1.1"),
            format!("{path}?startDate=2026-03-04&endDate=2026-03-31 HTTP/1.1"),
        ]
    );

    let hrv = garmin("health-hrv", &[HRV, HRV, HRV]);
    health(&hrv, &[&["hrv"][..], &year].concat());
    let path = "GET /hrv-service/hrv/daily";
    assert_eq!(
        hrv.request_lines()[1..],
        [
            format!("{path}/2025-01-01/2025-06-29 HTTP/1.1"),
            format!("{path}/2025-06-30/2025-12-26 HTTP/1.1"),
            format!("{path}/2025-12-27/2025-12-31 HTTP/1.1"),
        ]
    );
}

#[test]
fn many_requests_are_announced() {
    let garmin = garmin("health-many", &["[]"; 22]);
    let args = [
        "health",
        "sleep",
        "--from",
        "2024-01-01",
        "--to",
        "2025-11-11",
    ];
    let out = garmin.run(&args);
    assert!(
        stderr(&out).contains("takes 22 requests"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn the_default_is_the_last_seven_days() {
    let garmin = garmin("health-default", &[DAYS]);
    health(&garmin, &["steps"]);
    let line = garmin.request_lines().pop().unwrap();
    let date = |name: &str| {
        let text = line.split(&format!("{name}=")).nth(1).unwrap();
        text[..10].parse::<jiff::civil::Date>().unwrap()
    };
    let days = date("endDate").duration_since(date("startDate")).as_hours() / 24;
    assert_eq!(days, 6);
}

#[test]
fn no_data_is_a_success() {
    for (i, (command, body)) in [
        ("steps", ""),
        ("steps", r#"{"data": null}"#),
        ("steps", r#"{"data": []}"#),
        ("hrv", ""),
        ("hrv", r#"{"hrvSummaries": null}"#),
        ("sleep", ""),
    ]
    .into_iter()
    .enumerate()
    {
        let garmin = garmin(&format!("health-none-{i}"), &[body]);
        assert_eq!(health(&garmin, &[command, "--json"]), "[]\n");
    }
}

/// Newest first, as Garmin sends them. Masses are in grams.
const WEIGHT: &str = r#"{"dailyWeightSummaries": [
  {"summaryDate": "2026-02-02", "numOfWeightEntries": 1, "latestWeight": {
    "weight": 72500.0, "bmi": 22.4, "bodyFat": 15.2, "bodyWater": 60.1, "boneMass": 3400,
    "muscleMass": 35100, "sourceType": "INDEX_SCALE"}},
  {"summaryDate": "2026-02-01", "latestWeight": {"weight": 72900.0}}
], "totalAverage": {"weight": 72700.0}, "previousDateWeight": null}"#;

#[test]
fn weight_is_in_kilograms_or_pounds() {
    let garmin = garmin("health-weight", &[WEIGHT, WEIGHT, WEIGHT]);
    let args = [&["weight", "--csv"][..], &FEBRUARY].concat();
    assert_eq!(
        health(&garmin, &args),
        "date,weight_kg,bmi,body_fat_pct,body_water_pct,muscle_mass_kg,bone_mass_kg\n\
         2026-02-01,72.9,,,,,\n\
         2026-02-02,72.5,22.4,15.2,60.1,35.1,3.4\n"
    );
    let request = garmin.request_lines().pop().unwrap();
    assert!(
        request.contains("/weight-service/weight/range/2026-02-01/2026-02-02"),
        "{request}"
    );

    let out = health(&garmin, &[&["weight"][..], &FEBRUARY].concat());
    assert_eq!(
        out.lines().last(),
        Some("2026-02-02\t72.5 kg\t22.4\t15.2\t35.1 kg")
    );
    assert!(
        garmin
            .run(&["config", "set", "units", "imperial"])
            .status
            .success()
    );
    let out = health(&garmin, &[&["weight"][..], &FEBRUARY].concat());
    assert_eq!(
        out.lines().last(),
        Some("2026-02-02\t159.8 lb\t22.4\t15.2\t77.4 lb")
    );
}

#[test]
fn weight_covers_the_last_90_days() {
    let garmin = garmin(
        "health-weight-default",
        &[r#"{"dailyWeightSummaries": []}"#],
    );
    assert_eq!(health(&garmin, &["weight", "--json"]), "[]\n");
    let request = garmin.request_lines().pop().unwrap();
    let dates: Vec<jiff::civil::Date> = request
        .split("/range/")
        .nth(1)
        .unwrap()
        .split([' ', '/', '?'])
        .take(2)
        .map(|d| d.parse().unwrap())
        .collect();
    assert_eq!((dates[1] - dates[0]).get_days(), 89);
}

#[test]
fn fitness_age_is_one_record() {
    let body = r#"{"chronologicalAge": 40, "fitnessAge": 35.52, "achievableFitnessAge": 33.0,
      "previousFitnessAge": 36.1, "components": {"rhr": {"value": 48, "stale": false}},
      "lastUpdated": "2026-02-01T08:00:00.0"}"#;
    let garmin = garmin("health-fitness-age", &[body, body, ""]);
    assert_eq!(
        health(&garmin, &["fitness-age", "--csv", "--date", "2026-02-01"]),
        "fitness_age_years,age_years,achievable_fitness_age_years,previous_fitness_age_years\n\
         35.52,40,33.0,36.1\n"
    );
    let request = garmin.request_lines().pop().unwrap();
    assert!(
        request.contains("/fitnessage-service/fitnessage/v2/2026-02-01 "),
        "{request}"
    );

    // Today by default.
    health(&garmin, &["fitness-age"]);
    let today = jiff::ZonedDateTime::now().date();
    let request = garmin.request_lines().pop().unwrap();
    assert!(request.contains(&format!("/v2/{today} ")), "{request}");

    let out = garmin.run(&["health", "fitness-age"]);
    assert!(out.status.success());
    assert!(out.stdout.is_empty());
    assert!(stderr(&out).contains("No data."));
}

/// One hour ahead of GMT. The descriptors put the columns in the other order than usual.
const HEART_RATE: &str = r#"{
  "calendarDate": "2026-02-02",
  "startTimestampGMT": "2026-02-01T23:00:00.0", "startTimestampLocal": "2026-02-02T00:00:00.0",
  "restingHeartRate": 48,
  "heartRateValueDescriptors": [{"index": 1, "key": "timestamp"}, {"index": 0, "key": "heartrate"}],
  "heartRateValues": [[52, 1769986800000], [null, 1769986920000]]
}"#;

#[test]
fn heart_rate_samples_are_in_local_time() {
    let without_offset = r#"{"heartRateValues": [[1769986800000, 52]]}"#;
    let garmin = garmin(
        "health-heart-rate",
        &[HEART_RATE, HEART_RATE, without_offset, "", BEHIND],
    );
    assert_eq!(
        health(&garmin, &["heart-rate", "--csv", "--date", "2026-02-02"]),
        "time,hr_bpm\n2026-02-02T00:00:00+01:00,52\n2026-02-02T00:02:00+01:00,\n"
    );
    let request = garmin.request_lines().pop().unwrap();
    assert!(
        request.contains("/wellness-service/wellness/dailyHeartRate?date=2026-02-02 "),
        "{request}"
    );

    assert_eq!(
        health(&garmin, &["heart-rate", "--date", "2026-02-02"])
            .lines()
            .next(),
        Some("00:00\t52")
    );

    // Without the day's start times there is no offset, so the time is GMT.
    assert_eq!(
        health(&garmin, &["heart-rate", "--csv"]),
        "time,hr_bpm\n2026-02-01T23:00:00Z,52\n"
    );
    let today = jiff::ZonedDateTime::now().date();
    let request = garmin.request_lines().pop().unwrap();
    assert!(request.contains(&format!("?date={today} ")), "{request}");

    assert_eq!(health(&garmin, &["heart-rate", "--json"]), "[]\n");

    assert_eq!(
        health(&garmin, &["heart-rate", "--csv"]),
        "time,hr_bpm\n2026-02-01T19:30:00-03:30,52\n,53\n,54\n"
    );
}

/// Behind GMT by three and a half hours, with a time too large for a timestamp and one that
/// overflows when shifted.
const BEHIND: &str = r#"{"startTimestampGMT": "2026-02-02T03:30:00.0",
  "startTimestampLocal": "2026-02-02T00:00:00.0",
  "heartRateValues": [[1769986800000, 52], [1e300, 53], [-9223372036854775808, 54]]}"#;

/// From 5 January to 12 March 2026: HRV of 60 and resting heart rate of 50 every day, but an HRV
/// of 67 on the last.
fn steady() -> (String, String) {
    let first: jiff::civil::Date = "2026-01-05".parse().unwrap();
    let days: Vec<_> = first.series(jiff::ToSpan::days(1)).take(67).collect();
    let summaries: Vec<String> = days
        .iter()
        .map(|d| format!(r#"{{"calendarDate": "{d}", "heartRate": {{"restingValue": 50}}}}"#))
        .collect();
    let nights: Vec<String> = days
        .iter()
        .map(|d| {
            let hrv = if d.to_string() == "2026-03-12" {
                67
            } else {
                60
            };
            format!(r#"{{"calendarDate": "{d}", "lastNightAvg": {hrv}}}"#)
        })
        .collect();
    (
        format!(r#"{{"data": [{}]}}"#, summaries.join(",")),
        format!(r#"{{"hrvSummaries": [{}]}}"#, nights.join(",")),
    )
}

#[test]
fn trends_read_66_days_before_the_range() {
    let (summaries, nights) = steady();
    let garmin = garmin("health-trends", &[&summaries, &nights]);
    let day = ["--from", "2026-03-12", "--to", "2026-03-12"];
    assert_eq!(
        health(&garmin, &[&["trends", "--csv"][..], &day].concat()),
        "date,hrv_ms,hrv_7d_avg_ms,hrv_band_low_ms,hrv_band_high_ms,resting_hr_bpm,\
         resting_hr_7d_avg_bpm,resting_hr_band_low_bpm,resting_hr_band_high_bpm\n\
         2026-03-12,67.0,61.0,60.0,60.0,50.0,50.0,50.0,50.0\n"
    );
    assert_eq!(
        garmin.request_lines()[1..],
        [
            "GET /usersummary-service/v2/dailysummaries?startDate=2026-01-05&endDate=2026-03-12 HTTP/1.1",
            "GET /hrv-service/hrv/daily/2026-01-05/2026-03-12 HTTP/1.1",
        ]
    );

    let garmin = self::garmin("health-trends-plain", &[&summaries, &nights]);
    assert_eq!(
        health(&garmin, &[&["trends"][..], &day].concat()),
        "2026-03-12\t67\t61.0\t60.0-60.0\t50\t50.0\t50.0-50.0\n"
    );
}

#[test]
fn trends_end_today() {
    let today = jiff::ZonedDateTime::now().date();
    if jiff::ZonedDateTime::now().time() >= jiff::civil::time(23, 59, 0, 0) {
        return;
    }
    let later = today.saturating_add(jiff::ToSpan::days(13)).to_string();
    let garmin = garmin("health-trends-today", &["{}", "{}"]);
    let args = [
        "trends",
        "--json",
        "--from",
        &today.to_string(),
        "--to",
        &later,
    ];
    let rows: serde_json::Value = serde_json::from_str(&health(&garmin, &args)).unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 1);
    let request = &garmin.request_lines()[2];
    assert!(
        request.ends_with(&format!("/{today} HTTP/1.1")),
        "{request}"
    );

    // A range that starts after today sends nothing.
    let garmin = self::garmin("health-trends-future", &[]);
    let tomorrow = today.saturating_add(jiff::ToSpan::days(1)).to_string();
    let args = ["trends", "--json", "--from", &tomorrow, "--to", &later];
    assert_eq!(health(&garmin, &args), "[]\n");
    assert_eq!(garmin.count(), 0);
}
