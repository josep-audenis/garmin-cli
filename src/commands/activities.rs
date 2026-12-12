use jiff::{civil::DateTime, tz::Offset};
use serde::Serialize;

use crate::{
    api::{Client, models},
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
        /// Stop after this many activities
        #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..))]
        limit: Option<u32>,
        #[command(flatten)]
        output: output::Args,
    },
}

pub fn run(client: &Client, command: &Command) -> Result<(), Error> {
    match command {
        Command::List {
            dates,
            limit,
            output,
        } => {
            let range = dates.range()?;
            let limit = limit
                .map(|limit| limit as usize)
                .or(range.is_none().then_some(20));
            let activities = client.activities(range, limit)?;
            let activities: Vec<_> = activities.into_iter().map(Activity::from).collect();
            output::print(output, &activities, &COLUMNS)
        }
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
    fn durations_round_to_seconds() {
        assert_eq!(clock(59.6), "0:01:00");
        assert_eq!(clock(3723.0), "1:02:03");
        assert_eq!(clock(90000.0), "25:00:00");
    }
}
