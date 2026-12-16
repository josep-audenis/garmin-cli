//! Bests and efficiency, from the activity list. Defined in docs/metrics.md.

use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;
use serde_json::Number;

use crate::{
    Context,
    api::{
        ActivityFilter,
        models::{Activity, MaxMet, Vo2Max},
    },
    dates,
    error::Error,
    output::{self, Column, clock},
    units::Units,
};

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    /// Your fastest time over each distance, from Garmin's best splits. Without dates, the last
    /// 365 days
    Bests {
        #[command(flatten)]
        dates: dates::Args,
        /// Only this sport, such as running, which includes trail_running, or cycling or swimming
        #[arg(long, default_value = "running", value_parser = NonEmptyStringValueParser::new())]
        sport: String,
        /// Read what garmin sync stored, and send no request
        #[arg(long)]
        offline: bool,
        #[command(flatten)]
        output: output::Args,
    },
    /// Speed per heartbeat for each activity of one sport, oldest first, from Garmin's
    /// grade-adjusted speed when it sends one. Without dates, the last 90 days
    Efficiency {
        #[command(flatten)]
        dates: dates::Args,
        /// Only this sport, such as running, which includes trail_running, or cycling
        #[arg(long, default_value = "running", value_parser = NonEmptyStringValueParser::new())]
        sport: String,
        /// Read what garmin sync stored, and send no request
        #[arg(long)]
        offline: bool,
        #[command(flatten)]
        output: output::Args,
    },
    /// Garmin's VO2 max estimates, on the days it has one. Without dates, the last 90 days
    Vo2max {
        #[command(flatten)]
        dates: dates::Args,
        /// Read what garmin sync stored, and send no request
        #[arg(long)]
        offline: bool,
        #[command(flatten)]
        output: output::Args,
    },
}

pub fn run(context: &Context, command: &Command) -> Result<(), Error> {
    let units = context.units;
    match command {
        Command::Bests {
            dates,
            sport,
            offline,
            output,
        } => {
            let range = dates.range_or_last(365)?;
            let activities = context.source(*offline)?.activities(&ActivityFilter {
                range: Some(range),
                sport: Some(sport),
                search: None,
                limit: None,
            })?;
            output::print(output, units, &bests(&activities), &COLUMNS)
        }
        Command::Efficiency {
            dates,
            sport,
            offline,
            output,
        } => {
            let range = dates.range_or_last(90)?;
            let activities = context.source(*offline)?.activities(&ActivityFilter {
                range: Some(range),
                sport: Some(sport),
                search: None,
                limit: None,
            })?;
            output::print(output, units, &efficiency(&activities), &EFFICIENCY)
        }
        Command::Vo2max {
            dates,
            offline,
            output,
        } => {
            let range = dates.range_or_last(90)?;
            let mut days: Vec<Day> = context
                .source(*offline)?
                .vo2max(range)?
                .into_iter()
                .map(Day::from)
                .collect();
            days.sort_by(|a, b| a.date.cmp(&b.date));
            output::print(output, units, &days, &VO2MAX)
        }
    }
}

type Split = fn(&Activity) -> Option<f64>;

/// Garmin's best split distances, shortest first, with their length in meters.
const DISTANCES: [(&str, f64, Split); 15] = [
    ("100 yd", 91.44, |a| a.fastest_split_91),
    ("100 m", 100.0, |a| a.fastest_split_100),
    ("400 m", 400.0, |a| a.fastest_split_400),
    ("500 yd", 457.2, |a| a.fastest_split_457),
    ("750 m", 750.0, |a| a.fastest_split_750),
    ("1000 yd", 914.4, |a| a.fastest_split_914),
    ("1 km", 1000.0, |a| a.fastest_split_1000),
    ("1500 m", 1500.0, |a| a.fastest_split_1500),
    ("1650 yd", 1508.76, |a| a.fastest_split_1508),
    ("1 mile", 1609.344, |a| a.fastest_split_1609),
    ("5 km", 5000.0, |a| a.fastest_split_5000),
    ("10 km", 10000.0, |a| a.fastest_split_10000),
    ("Half marathon", 21097.5, |a| a.fastest_split_21098),
    ("40 km", 40000.0, |a| a.fastest_split_40000),
    ("Marathon", 42195.0, |a| a.fastest_split_42195),
];

// The serialized fields are the public contract of `--json` and `--csv`. Adding one is fine,
// renaming or removing one is not.
#[derive(Serialize)]
struct Best {
    #[serde(skip)]
    distance: &'static str,
    distance_m: f64,
    duration_s: f64,
    /// The local day the activity started.
    date: Option<String>,
    sport: Option<String>,
    activity_id: Option<i64>,
    activity_name: Option<String>,
}

/// One row per distance that any activity has a time for.
fn bests(activities: &[Activity]) -> Vec<Best> {
    DISTANCES
        .iter()
        .filter_map(|&(distance, distance_m, split)| {
            // Oldest first, so that a tie keeps the first time it was run. Garmin sends 0 for
            // some splits, which is no time.
            let (activity, seconds) = activities
                .iter()
                .rev()
                .filter_map(|a| Some((a, split(a).filter(|s| *s > 0.0)?)))
                .reduce(|best, next| if next.1 < best.1 { next } else { best })?;
            Some(Best {
                distance,
                distance_m,
                duration_s: seconds,
                date: local_day(activity),
                sport: sport(activity),
                activity_id: activity.activity_id,
                activity_name: activity.activity_name.clone(),
            })
        })
        .collect()
}

/// The local day the activity started.
fn local_day(activity: &Activity) -> Option<String> {
    let start = activity.start_time_local.as_deref()?;
    start.get(..10).map(str::to_owned)
}

fn sport(activity: &Activity) -> Option<String> {
    activity.activity_type.as_ref()?.type_key.clone()
}

// The serialized fields are a public contract, like those of `Best`.
#[derive(Serialize)]
struct Efficiency {
    date: Option<String>,
    sport: Option<String>,
    activity_id: Option<i64>,
    activity_name: Option<String>,
    duration_s: Option<f64>,
    average_hr_bpm: f64,
    average_speed_m_s: Option<f64>,
    grade_adjusted_speed_m_s: Option<f64>,
    /// The grade-adjusted speed, or the average speed without one, per heartbeat.
    efficiency_m_per_beat: f64,
}

/// Oldest first. Activities without a heart rate or a speed are left out.
fn efficiency(activities: &[Activity]) -> Vec<Efficiency> {
    let positive = |value: Option<f64>| value.filter(|v| *v > 0.0);
    activities
        .iter()
        .rev()
        .filter_map(|activity| {
            let heart_rate = positive(activity.average_hr)?;
            let average = positive(activity.average_speed);
            let adjusted = positive(activity.avg_grade_adjusted_speed);
            let speed = adjusted.or(average)?;
            Some(Efficiency {
                date: local_day(activity),
                sport: sport(activity),
                activity_id: activity.activity_id,
                activity_name: activity.activity_name.clone(),
                duration_s: activity.duration,
                average_hr_bpm: heart_rate,
                average_speed_m_s: average,
                grade_adjusted_speed_m_s: adjusted,
                // Metres per second over beats per minute, so 60 seconds a minute.
                efficiency_m_per_beat: speed * 60.0 / heart_rate,
            })
        })
        .collect()
}

const EFFICIENCY: [Column<Efficiency>; 9] = [
    Column::left("DATE", |e| e.date.clone()),
    Column::left("SPORT", |e| e.sport.clone()),
    Column::right("TIME", |e| e.duration_s.map(clock)),
    Column::right("HR", |e| Some(format!("{:.0}", e.average_hr_bpm))),
    Column::measure("SPEED", |e| e.average_speed_m_s, Units::speed),
    Column::measure("ADJUSTED", |e| e.grade_adjusted_speed_m_s, Units::speed),
    Column::right("M/BEAT", |e| {
        Some(format!("{:.2}", e.efficiency_m_per_beat))
    }),
    Column::left("ID", |e| e.activity_id.map(|id| id.to_string())),
    Column::left("NAME", |e| e.activity_name.clone()),
];

const COLUMNS: [Column<Best>; 6] = [
    Column::left("DISTANCE", |b| Some(b.distance.to_owned())),
    Column::right("TIME", |b| Some(clock(b.duration_s))),
    Column::left("DATE", |b| b.date.clone()),
    Column::left("SPORT", |b| b.sport.clone()),
    Column::left("ID", |b| b.activity_id.map(|id| id.to_string())),
    Column::left("NAME", |b| b.activity_name.clone()),
];

#[derive(Serialize)]
struct Day {
    date: Option<String>,
    vo2max_ml_kg_min: Option<Number>,
    cycling_vo2max_ml_kg_min: Option<Number>,
}

impl From<MaxMet> for Day {
    fn from(day: MaxMet) -> Self {
        let date = [&day.generic, &day.cycling]
            .into_iter()
            .flatten()
            .find_map(|v| v.calendar_date.clone());
        // The precise value has a decimal; the other is the whole number Garmin Connect shows.
        let value = |v: Option<Vo2Max>| v.and_then(|v| v.vo2_max_precise_value.or(v.vo2_max_value));
        Self {
            date,
            vo2max_ml_kg_min: value(day.generic),
            cycling_vo2max_ml_kg_min: value(day.cycling),
        }
    }
}

const VO2MAX: [Column<Day>; 3] = [
    Column::left("DATE", |d| d.date.clone()),
    Column::right("VO2 MAX", |d| {
        d.vo2max_ml_kg_min.as_ref().map(Number::to_string)
    }),
    Column::right("CYCLING", |d| {
        d.cycling_vo2max_ml_kg_min.as_ref().map(Number::to_string)
    }),
];
