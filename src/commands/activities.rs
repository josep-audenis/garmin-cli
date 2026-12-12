use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;

use crate::{
    api::{ActivityFilter, Client, models},
    dates::{self, with_offset},
    error::Error,
    output::{self, Column, clock},
};

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    /// List activities, newest first. Without dates, the latest 20
    List {
        #[command(flatten)]
        dates: dates::Args,
        /// Only this sport, such as running, which includes trail_running, or trail_running alone
        #[arg(long, value_parser = NonEmptyStringValueParser::new())]
        sport: Option<String>,
        /// Only activities with this text in the name or description
        #[arg(long, value_name = "TEXT", value_parser = NonEmptyStringValueParser::new())]
        search: Option<String>,
        /// Stop after this many activities
        #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..))]
        limit: Option<u32>,
        #[command(flatten)]
        output: output::Args,
    },
    /// Show one activity
    Get {
        /// The ID, as shown by `garmin activities list`
        id: u64,
        #[command(flatten)]
        output: output::Args,
    },
}

pub fn run(client: &Client, command: &Command) -> Result<(), Error> {
    match command {
        Command::List {
            dates,
            sport,
            search,
            limit,
            output,
        } => {
            let range = dates.range()?;
            let limit = limit
                .map(|limit| limit as usize)
                .or(range.is_none().then_some(20));
            let activities = client.activities(&ActivityFilter {
                range,
                sport: sport.as_deref(),
                search: search.as_deref(),
                limit,
            })?;
            let activities: Vec<_> = activities.into_iter().map(Activity::from).collect();
            output::print(output, &activities, &COLUMNS)
        }
        Command::Get { id, output } => match client.activity(*id)? {
            Some(activity) => output::print_one(output, &Detail::from(activity), &DETAIL),
            None => {
                eprintln!("No data.");
                Ok(())
            }
        },
    }
}

/// Public contract of `--json` and `--csv`. Adding a field is fine, renaming or removing is not.
#[derive(Serialize)]
struct Activity {
    id: Option<i64>,
    name: Option<String>,
    sport: Option<String>,
    start_time: Option<String>,
    distance_m: Option<f64>,
    duration_s: Option<f64>,
    elevation_gain_m: Option<f64>,
    avg_speed_mps: Option<f64>,
    avg_hr_bpm: Option<f64>,
    max_hr_bpm: Option<f64>,
    calories_kcal: Option<f64>,
    training_load: Option<f64>,
}

impl From<models::Activity> for Activity {
    fn from(a: models::Activity) -> Self {
        Self {
            id: a.activity_id,
            name: a.activity_name,
            sport: a.activity_type.and_then(|t| t.type_key),
            start_time: a
                .start_time_local
                .map(|local| with_offset(&local, a.start_time_gmt.as_deref())),
            distance_m: a.distance,
            duration_s: a.duration,
            elevation_gain_m: a.elevation_gain,
            avg_speed_mps: a.average_speed,
            avg_hr_bpm: a.average_hr,
            max_hr_bpm: a.max_hr,
            calories_kcal: a.calories,
            training_load: a.activity_training_load,
        }
    }
}

const COLUMNS: [Column<Activity>; 8] = [
    Column::left("ID", |a| a.id.map(|id| id.to_string())),
    // Up to the minute: 2026-12-12T07:30:00+01:00
    Column::left("START", |a| {
        Some(a.start_time.as_ref()?.get(..16)?.replace('T', " "))
    }),
    Column::left("SPORT", |a| a.sport.clone()),
    Column::right("KM", |a| a.distance_m.map(|m| format!("{:.2}", m / 1000.0))),
    Column::right("TIME", |a| a.duration_s.map(clock)),
    Column::right("AVG HR", |a| a.avg_hr_bpm.map(|hr| format!("{hr:.0}"))),
    Column::right("LOAD", |a| a.training_load.map(|load| format!("{load:.0}"))),
    Column::left("NAME", |a| a.name.clone()),
];

/// Public contract, like [`Activity`]. Shared fields have the same names.
#[derive(Serialize)]
struct Detail {
    id: Option<i64>,
    name: Option<String>,
    description: Option<String>,
    sport: Option<String>,
    location: Option<String>,
    start_time: Option<String>,
    distance_m: Option<f64>,
    duration_s: Option<f64>,
    moving_duration_s: Option<f64>,
    elapsed_duration_s: Option<f64>,
    elevation_gain_m: Option<f64>,
    elevation_loss_m: Option<f64>,
    avg_speed_mps: Option<f64>,
    max_speed_mps: Option<f64>,
    avg_hr_bpm: Option<f64>,
    max_hr_bpm: Option<f64>,
    avg_run_cadence_spm: Option<f64>,
    avg_bike_cadence_rpm: Option<f64>,
    avg_power_w: Option<f64>,
    normalized_power_w: Option<f64>,
    calories_kcal: Option<f64>,
    training_load: Option<f64>,
    aerobic_training_effect: Option<f64>,
    anaerobic_training_effect: Option<f64>,
}

impl From<models::ActivityDetail> for Detail {
    fn from(a: models::ActivityDetail) -> Self {
        let s = a.summary.unwrap_or_default();
        Self {
            id: a.activity_id,
            name: a.activity_name,
            description: a.description,
            sport: a.activity_type.and_then(|t| t.type_key),
            location: a.location_name,
            start_time: s
                .start_time_local
                .map(|local| with_offset(&local, s.start_time_gmt.as_deref())),
            distance_m: s.distance,
            duration_s: s.duration,
            moving_duration_s: s.moving_duration,
            elapsed_duration_s: s.elapsed_duration,
            elevation_gain_m: s.elevation_gain,
            elevation_loss_m: s.elevation_loss,
            avg_speed_mps: s.average_speed,
            max_speed_mps: s.max_speed,
            avg_hr_bpm: s.average_hr,
            max_hr_bpm: s.max_hr,
            avg_run_cadence_spm: s.average_run_cadence,
            avg_bike_cadence_rpm: s.average_bike_cadence,
            avg_power_w: s.average_power,
            normalized_power_w: s.normalized_power,
            calories_kcal: s.calories,
            training_load: s.activity_training_load,
            aerobic_training_effect: s.training_effect,
            anaerobic_training_effect: s.anaerobic_training_effect,
        }
    }
}

const DETAIL: [Column<Detail>; 23] = [
    Column::left("Name", |a| a.name.clone()),
    Column::left("Description", |a| a.description.clone()),
    Column::left("ID", |a| a.id.map(|id| id.to_string())),
    Column::left("Sport", |a| a.sport.clone()),
    Column::left("Location", |a| a.location.clone()),
    Column::left("Start", |a| a.start_time.clone()),
    Column::left("Distance", |a| {
        a.distance_m.map(|m| format!("{:.2} km", m / 1000.0))
    }),
    Column::left("Time", |a| a.duration_s.map(clock)),
    Column::left("Moving time", |a| a.moving_duration_s.map(clock)),
    Column::left("Elapsed time", |a| a.elapsed_duration_s.map(clock)),
    Column::left("Elevation gain", |a| whole(a.elevation_gain_m, "m")),
    Column::left("Elevation loss", |a| whole(a.elevation_loss_m, "m")),
    Column::left("Avg speed", |a| a.avg_speed_mps.map(speed)),
    Column::left("Max speed", |a| a.max_speed_mps.map(speed)),
    Column::left("Avg heart rate", |a| whole(a.avg_hr_bpm, "bpm")),
    Column::left("Max heart rate", |a| whole(a.max_hr_bpm, "bpm")),
    Column::left("Avg cadence", |a| {
        whole(a.avg_run_cadence_spm, "steps/min").or_else(|| whole(a.avg_bike_cadence_rpm, "rpm"))
    }),
    Column::left("Avg power", |a| whole(a.avg_power_w, "W")),
    Column::left("Normalized power", |a| whole(a.normalized_power_w, "W")),
    Column::left("Calories", |a| whole(a.calories_kcal, "kcal")),
    Column::left("Training load", |a| {
        a.training_load.map(|load| format!("{load:.0}"))
    }),
    Column::left("Aerobic effect", |a| {
        a.aerobic_training_effect
            .map(|effect| format!("{effect:.1}"))
    }),
    Column::left("Anaerobic effect", |a| {
        a.anaerobic_training_effect
            .map(|effect| format!("{effect:.1}"))
    }),
];

fn whole(value: Option<f64>, unit: &str) -> Option<String> {
    value.map(|value| format!("{value:.0} {unit}"))
}

/// Speed and, for runners, the same as pace: 10.0 km/h (6:00 /km).
fn speed(mps: f64) -> String {
    let speed = format!("{:.1} km/h", mps * 3.6);
    if mps <= 0.0 {
        return speed;
    }
    let pace = (1000.0 / mps).round() as u64;
    format!("{speed} ({}:{:02} /km)", pace / 60, pace % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speeds_have_a_pace() {
        assert_eq!(speed(10.0 / 3.6), "10.0 km/h (6:00 /km)");
        assert_eq!(speed(2.7789), "10.0 km/h (6:00 /km)");
        assert_eq!(speed(0.0), "0.0 km/h");
    }
}
