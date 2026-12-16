//! What Garmin sends. Only the fields we use, and all of them optional.

use serde::Deserialize;
use serde_json::Number;

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Activity {
    pub activity_id: Option<i64>,
    pub activity_name: Option<String>,
    pub activity_type: Option<ActivityType>,
    /// `yyyy-MM-dd HH:mm:ss`, as are all start times.
    pub start_time_local: Option<String>,
    #[serde(rename = "startTimeGMT")]
    pub start_time_gmt: Option<String>,
    /// Meters.
    pub distance: Option<f64>,
    /// Seconds.
    pub duration: Option<f64>,
    /// Meters.
    pub elevation_gain: Option<f64>,
    /// Meters per second.
    pub average_speed: Option<f64>,
    /// Meters per second, adjusted for the gradient. Garmin sends it for outdoor runs.
    pub avg_grade_adjusted_speed: Option<f64>,
    #[serde(rename = "averageHR")]
    pub average_hr: Option<f64>,
    #[serde(rename = "maxHR")]
    pub max_hr: Option<f64>,
    /// Kilocalories.
    pub calories: Option<f64>,
    pub activity_training_load: Option<f64>,
    /// Seconds in each heart rate zone, as the zones were set when the activity was recorded.
    #[serde(rename = "hrTimeInZone_1")]
    pub hr_time_in_zone_1: Option<f64>,
    #[serde(rename = "hrTimeInZone_2")]
    pub hr_time_in_zone_2: Option<f64>,
    #[serde(rename = "hrTimeInZone_3")]
    pub hr_time_in_zone_3: Option<f64>,
    #[serde(rename = "hrTimeInZone_4")]
    pub hr_time_in_zone_4: Option<f64>,
    #[serde(rename = "hrTimeInZone_5")]
    pub hr_time_in_zone_5: Option<f64>,
    /// Seconds for the fastest stretch of this many meters. The yard and mile distances are
    /// rounded in the names: 91 is 100 yards.
    #[serde(rename = "fastestSplit_91")]
    pub fastest_split_91: Option<f64>,
    #[serde(rename = "fastestSplit_100")]
    pub fastest_split_100: Option<f64>,
    #[serde(rename = "fastestSplit_400")]
    pub fastest_split_400: Option<f64>,
    #[serde(rename = "fastestSplit_457")]
    pub fastest_split_457: Option<f64>,
    #[serde(rename = "fastestSplit_750")]
    pub fastest_split_750: Option<f64>,
    #[serde(rename = "fastestSplit_914")]
    pub fastest_split_914: Option<f64>,
    #[serde(rename = "fastestSplit_1000")]
    pub fastest_split_1000: Option<f64>,
    #[serde(rename = "fastestSplit_1500")]
    pub fastest_split_1500: Option<f64>,
    #[serde(rename = "fastestSplit_1508")]
    pub fastest_split_1508: Option<f64>,
    #[serde(rename = "fastestSplit_1609")]
    pub fastest_split_1609: Option<f64>,
    #[serde(rename = "fastestSplit_5000")]
    pub fastest_split_5000: Option<f64>,
    #[serde(rename = "fastestSplit_10000")]
    pub fastest_split_10000: Option<f64>,
    #[serde(rename = "fastestSplit_21098")]
    pub fastest_split_21098: Option<f64>,
    #[serde(rename = "fastestSplit_40000")]
    pub fastest_split_40000: Option<f64>,
    #[serde(rename = "fastestSplit_42195")]
    pub fastest_split_42195: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ActivityDetail {
    pub activity_id: Option<i64>,
    pub activity_name: Option<String>,
    pub description: Option<String>,
    pub location_name: Option<String>,
    #[serde(rename = "activityTypeDTO")]
    pub activity_type: Option<ActivityType>,
    #[serde(rename = "summaryDTO")]
    pub summary: Option<ActivitySummary>,
}

/// Some names differ from the same measure in [`Activity`].
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ActivitySummary {
    /// ISO 8601 without an offset, as is the GMT time.
    pub start_time_local: Option<String>,
    #[serde(rename = "startTimeGMT")]
    pub start_time_gmt: Option<String>,
    /// Meters.
    pub distance: Option<f64>,
    /// Seconds, as are all durations.
    pub duration: Option<f64>,
    pub moving_duration: Option<f64>,
    pub elapsed_duration: Option<f64>,
    /// Meters.
    pub elevation_gain: Option<f64>,
    /// Meters.
    pub elevation_loss: Option<f64>,
    /// Meters per second.
    pub average_speed: Option<f64>,
    /// Meters per second.
    pub max_speed: Option<f64>,
    #[serde(rename = "averageHR")]
    pub average_hr: Option<f64>,
    #[serde(rename = "maxHR")]
    pub max_hr: Option<f64>,
    /// Steps per minute.
    pub average_run_cadence: Option<f64>,
    /// Revolutions per minute.
    pub average_bike_cadence: Option<f64>,
    /// Watts.
    pub average_power: Option<f64>,
    /// Watts.
    pub normalized_power: Option<f64>,
    /// Kilocalories.
    pub calories: Option<f64>,
    pub activity_training_load: Option<f64>,
    /// Aerobic.
    pub training_effect: Option<f64>,
    pub anaerobic_training_effect: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ActivityType {
    pub type_key: Option<String>,
}

/// One entry of Garmin's list of activity types.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct SimpleActivityType {
    pub key: Option<String>,
    /// The key of the main sport. `None` for a main sport.
    pub parent: Option<String>,
}

/// One day. Numbers stay as Garmin sends them, whole or not.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DailySummary {
    pub calendar_date: Option<String>,
    pub movement: Option<Movement>,
    pub calories: Option<Calories>,
    pub heart_rate: Option<HeartRate>,
    pub intensity_minutes: Option<IntensityMinutes>,
    pub stress: Option<Stress>,
    pub body_battery: Option<BodyBattery>,
    /// Breaths per minute.
    pub respiration: Option<Reading>,
    /// Percent.
    pub pulse_ox: Option<Reading>,
    pub hydration: Option<Hydration>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Reading {
    pub avg_value: Option<Number>,
    pub min_value: Option<Number>,
    pub max_value: Option<Number>,
}

/// Milliliters.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Hydration {
    pub goal_in_ml: Option<Number>,
    pub consumed_in_ml: Option<Number>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Movement {
    pub steps: Option<MovementValue>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MovementValue {
    pub goal: Option<Number>,
    pub value: Option<Number>,
    pub distance_in_meters: Option<f64>,
}

/// Kilocalories.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Calories {
    pub burned_active: Option<Number>,
    pub burned_total: Option<Number>,
}

/// Beats per minute.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HeartRate {
    pub min_value: Option<Number>,
    pub max_value: Option<Number>,
    pub resting_value: Option<Number>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct IntensityMinutes {
    pub moderate: Option<Number>,
    pub vigorous: Option<Number>,
}

/// Levels from 0 to 100.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Stress {
    pub avg_level: Option<Number>,
    pub max_level: Option<Number>,
    pub rest_duration_in_millis: Option<f64>,
    pub low_stress_duration_in_millis: Option<f64>,
    pub medium_stress_duration_in_millis: Option<f64>,
    pub high_stress_duration_in_millis: Option<f64>,
}

/// Levels from 5 to 100.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BodyBattery {
    pub min_value: Option<Number>,
    pub max_value: Option<Number>,
    pub charged_value: Option<Number>,
    pub drained_value: Option<Number>,
}

/// One night, under the date it ended.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Sleep {
    pub calendar_date: Option<String>,
    /// Milliseconds since 1970, as are the other times. The specification says text, but it is
    /// wrong. Local times are shifted by the offset.
    #[serde(rename = "sleepStartTimestampLocal")]
    pub start_local: Option<i64>,
    #[serde(rename = "sleepStartTimestampGMT")]
    pub start_gmt: Option<i64>,
    #[serde(rename = "sleepEndTimestampLocal")]
    pub end_local: Option<i64>,
    #[serde(rename = "sleepEndTimestampGMT")]
    pub end_gmt: Option<i64>,
    pub sleep_scores: Option<SleepScores>,
    /// Without naps.
    pub sleep_time_seconds: Option<f64>,
    pub deep_sleep_seconds: Option<f64>,
    pub light_sleep_seconds: Option<f64>,
    pub rem_sleep_seconds: Option<f64>,
    pub awake_sleep_seconds: Option<f64>,
    pub nap_time_seconds: Option<f64>,
    pub avg_heart_rate: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct SleepScores {
    pub overall: Option<SleepScore>,
}

/// From 0 to 100.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct SleepScore {
    pub value: Option<Number>,
}

/// One night. Garmin's specification gives no unit; HRV is in milliseconds.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Hrv {
    pub calendar_date: Option<String>,
    pub last_night_avg: Option<Number>,
    #[serde(rename = "lastNight5MinHigh")]
    pub last_night_5_min_high: Option<Number>,
    pub weekly_avg: Option<Number>,
    pub baseline: Option<HrvBaseline>,
    pub status: Option<String>,
}

/// The latest weigh-in of one day.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DailyWeight {
    pub summary_date: Option<String>,
    pub latest_weight: Option<Weight>,
}

/// Masses in grams, as on the account checked. The spec gives no unit.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Weight {
    pub weight: Option<f64>,
    pub bmi: Option<f64>,
    /// Percent.
    pub body_fat: Option<f64>,
    /// Percent.
    pub body_water: Option<f64>,
    pub muscle_mass: Option<f64>,
    pub bone_mass: Option<f64>,
}

/// The spec says a list, but Garmin sends one object.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FitnessAge {
    pub fitness_age: Option<f64>,
    pub chronological_age: Option<Number>,
    pub achievable_fitness_age: Option<f64>,
    pub previous_fitness_age: Option<f64>,
}

/// The spec says `ConnectDate` objects for the times, but Garmin sends text such as
/// `2026-12-13T00:00:00.0`.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DailyHeartRate {
    #[serde(rename = "startTimestampGMT")]
    pub start_timestamp_gmt: Option<String>,
    pub start_timestamp_local: Option<String>,
    /// Rows laid out as `heart_rate_value_descriptors` says.
    pub heart_rate_values: Option<Vec<Vec<Option<Number>>>>,
    pub heart_rate_value_descriptors: Option<Vec<Descriptor>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Descriptor {
    pub index: Option<usize>,
    pub key: Option<String>,
}

/// Beats per minute.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HeartRateZones {
    pub sport: Option<String>,
    pub training_method: Option<String>,
    pub zone1_floor: Option<Number>,
    pub zone2_floor: Option<Number>,
    pub zone3_floor: Option<Number>,
    pub zone4_floor: Option<Number>,
    pub zone5_floor: Option<Number>,
    pub max_heart_rate_used: Option<Number>,
    pub resting_heart_rate_used: Option<Number>,
    pub lactate_threshold_heart_rate_used: Option<Number>,
}

/// One day with a VO2 max estimate. Garmin leaves out days without one.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct MaxMet {
    /// Running, on the account checked.
    pub generic: Option<Vo2Max>,
    pub cycling: Option<Vo2Max>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Vo2Max {
    pub calendar_date: Option<String>,
    pub vo2_max_precise_value: Option<Number>,
    pub vo2_max_value: Option<Number>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HrvBaseline {
    pub balanced_low: Option<Number>,
    pub balanced_upper: Option<Number>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_field_is_optional() {
        fn parse<T: serde::de::DeserializeOwned>() {
            serde_json::from_str::<T>("{}").unwrap();
        }
        parse::<Activity>();
        parse::<ActivityDetail>();
        parse::<ActivitySummary>();
        parse::<ActivityType>();
        parse::<DailySummary>();
        parse::<Movement>();
        parse::<MovementValue>();
        parse::<Calories>();
        parse::<HeartRate>();
        parse::<IntensityMinutes>();
        parse::<Stress>();
        parse::<BodyBattery>();
        parse::<Sleep>();
        parse::<MaxMet>();
        parse::<Reading>();
        parse::<DailyWeight>();
        parse::<Weight>();
        parse::<FitnessAge>();
        parse::<DailyHeartRate>();
        parse::<Descriptor>();
        parse::<HeartRateZones>();
        parse::<Hydration>();
        parse::<Vo2Max>();
        parse::<SleepScores>();
        parse::<SleepScore>();
        parse::<Hrv>();
        parse::<HrvBaseline>();
    }
}
