//! What Garmin sends. Only the fields we use, and all of them optional.

use serde::Deserialize;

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
    #[serde(rename = "averageHR")]
    pub average_hr: Option<f64>,
    #[serde(rename = "maxHR")]
    pub max_hr: Option<f64>,
    /// Kilocalories.
    pub calories: Option<f64>,
    pub activity_training_load: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ActivityType {
    pub type_key: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_field_is_optional() {
        serde_json::from_str::<Activity>("{}").unwrap();
        serde_json::from_str::<ActivityType>("{}").unwrap();
    }
}
