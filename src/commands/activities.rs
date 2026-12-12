use clap::builder::NonEmptyStringValueParser;
use jiff::{civil::DateTime, tz::Offset};
use serde::Serialize;

use crate::{
    api::{ActivityFilter, Client, models},
    dates,
    error::Error,
    output::{self, Column},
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
    Column {
        header: "ID",
        align_right: false,
        cell: |a| a.id.map(|id| id.to_string()),
    },
    Column {
        header: "START",
        align_right: false,
        // Up to the minute: 2026-12-12T07:30:00+01:00
        cell: |a| Some(a.start_time.as_ref()?.get(..16)?.replace('T', " ")),
    },
    Column {
        header: "SPORT",
        align_right: false,
        cell: |a| a.sport.clone(),
    },
    Column {
        header: "KM",
        align_right: true,
        cell: |a| a.distance_m.map(|m| format!("{:.2}", m / 1000.0)),
    },
    Column {
        header: "TIME",
        align_right: true,
        cell: |a| a.duration_s.map(clock),
    },
    Column {
        header: "AVG HR",
        align_right: true,
        cell: |a| a.avg_hr_bpm.map(|hr| format!("{hr:.0}")),
    },
    Column {
        header: "LOAD",
        align_right: true,
        cell: |a| a.training_load.map(|load| format!("{load:.0}")),
    },
    Column {
        header: "NAME",
        align_right: false,
        cell: |a| a.name.clone(),
    },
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

const fn field(header: &'static str, cell: fn(&Detail) -> Option<String>) -> Column<Detail> {
    Column {
        header,
        align_right: false,
        cell,
    }
}

const DETAIL: [Column<Detail>; 23] = [
    field("Name", |a| a.name.clone()),
    field("Description", |a| a.description.clone()),
    field("ID", |a| a.id.map(|id| id.to_string())),
    field("Sport", |a| a.sport.clone()),
    field("Location", |a| a.location.clone()),
    field("Start", |a| a.start_time.clone()),
    field("Distance", |a| {
        a.distance_m.map(|m| format!("{:.2} km", m / 1000.0))
    }),
    field("Time", |a| a.duration_s.map(clock)),
    field("Moving time", |a| a.moving_duration_s.map(clock)),
    field("Elapsed time", |a| a.elapsed_duration_s.map(clock)),
    field("Elevation gain", |a| whole(a.elevation_gain_m, "m")),
    field("Elevation loss", |a| whole(a.elevation_loss_m, "m")),
    field("Avg speed", |a| a.avg_speed_mps.map(speed)),
    field("Max speed", |a| a.max_speed_mps.map(speed)),
    field("Avg heart rate", |a| whole(a.avg_hr_bpm, "bpm")),
    field("Max heart rate", |a| whole(a.max_hr_bpm, "bpm")),
    field("Avg cadence", |a| {
        whole(a.avg_run_cadence_spm, "steps/min").or_else(|| whole(a.avg_bike_cadence_rpm, "rpm"))
    }),
    field("Avg power", |a| whole(a.avg_power_w, "W")),
    field("Normalized power", |a| whole(a.normalized_power_w, "W")),
    field("Calories", |a| whole(a.calories_kcal, "kcal")),
    field("Training load", |a| {
        a.training_load.map(|load| format!("{load:.0}"))
    }),
    field("Aerobic effect", |a| {
        a.aerobic_training_effect
            .map(|effect| format!("{effect:.1}"))
    }),
    field("Anaerobic effect", |a| {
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

/// RFC 3339. Garmin sends local time and GMT without an offset, so the offset is their difference.
/// Without a usable GMT time, the result has no offset.
fn with_offset(local: &str, gmt: Option<&str>) -> String {
    let parse = |text: &str| text.parse::<DateTime>().ok();
    let Some(local_time) = parse(local) else {
        return local.to_owned();
    };
    let time = gmt.and_then(parse).and_then(|gmt| {
        let seconds = local_time.duration_since(gmt).as_secs();
        let offset = Offset::from_seconds(seconds.try_into().ok()?).ok()?;
        let time = offset.to_timestamp(local_time).ok()?;
        Some(time.display_with_offset(offset).to_string())
    });
    time.unwrap_or_else(|| local_time.to_string())
}

/// Hours, minutes and seconds, as in 1:02:03.
fn clock(seconds: f64) -> String {
    let seconds = seconds.round() as u64;
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    format!("{hours}:{minutes:02}:{:02}", seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_times_get_their_offset() {
        let local = "2026-12-12 07:30:00";
        for (gmt, expected) in [
            (Some("2026-12-12 06:30:00"), "2026-12-12T07:30:00+01:00"),
            (Some("2026-12-12 02:00:00"), "2026-12-12T07:30:00+05:30"),
            (Some("2026-12-12 15:30:00"), "2026-12-12T07:30:00-08:00"),
            (Some("2026-12-12 07:30:00"), "2026-12-12T07:30:00+00:00"),
            (Some("2020-01-01 00:00:00"), "2026-12-12T07:30:00"),
            (Some("?"), "2026-12-12T07:30:00"),
            (None, "2026-12-12T07:30:00"),
        ] {
            assert_eq!(with_offset(local, gmt), expected, "{gmt:?}");
        }
    }

    #[test]
    fn start_times_can_be_iso_8601() {
        assert_eq!(
            with_offset("2026-07-12T07:30:00.0", Some("2026-07-12T05:30:00.0")),
            "2026-07-12T07:30:00+02:00"
        );
    }

    #[test]
    fn speeds_have_a_pace() {
        assert_eq!(speed(10.0 / 3.6), "10.0 km/h (6:00 /km)");
        assert_eq!(speed(2.7789), "10.0 km/h (6:00 /km)");
        assert_eq!(speed(0.0), "0.0 km/h");
    }

    #[test]
    fn durations_round_to_seconds() {
        assert_eq!(clock(59.6), "0:01:00");
        assert_eq!(clock(3723.0), "1:02:03");
        assert_eq!(clock(90000.0), "25:00:00");
    }
}
