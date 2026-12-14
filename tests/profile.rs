//! All values are invented.

// clippy.toml only exempts #[test] functions, not helpers.
#![allow(clippy::unwrap_used)]

mod common;

use common::{Garmin, reply, stderr, token};

const ZONES: &str = r#"[
  {"trainingMethod": "HR_MAX", "restingHeartRateUsed": 48, "lactateThresholdHeartRateUsed": 165,
   "zone1Floor": 95, "zone2Floor": 114, "zone3Floor": 133, "zone4Floor": 152, "zone5Floor": 171,
   "maxHeartRateUsed": 190, "restingHrAutoUpdateUsed": true, "sport": "DEFAULT"},
  {"trainingMethod": "CUSTOM", "zone1Floor": 100, "sport": "CYCLING"}
]"#;

#[test]
fn zones_are_one_line_per_sport() {
    let garmin = Garmin::new(
        "profile-zones",
        vec![token("a", 86400), reply(200, ZONES), reply(200, ZONES)],
    );
    let out = garmin.run(&["profile", "zones", "--csv"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "sport,training_method,zone1_floor_bpm,zone2_floor_bpm,zone3_floor_bpm,zone4_floor_bpm,zone5_floor_bpm,max_hr_bpm,resting_hr_bpm,lactate_threshold_hr_bpm\n\
         DEFAULT,HR_MAX,95,114,133,152,171,190,48,165\n\
         CYCLING,CUSTOM,100,,,,,,,\n"
    );
    let request = garmin.request_lines().pop().unwrap();
    assert!(
        request.starts_with("GET /biometric-service/heartRateZones/v2 "),
        "{request}"
    );

    let out = garmin.run(&["profile", "zones"]);
    let first = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        first.lines().next(),
        Some("DEFAULT\tHR_MAX\t95\t114\t133\t152\t171\t190")
    );
}
