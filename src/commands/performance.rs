//! Bests picked from the activity list. Defined in docs/metrics.md.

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
                date: activity
                    .start_time_local
                    .as_deref()
                    .and_then(|t| t.get(..10))
                    .map(str::to_owned),
                sport: activity
                    .activity_type
                    .as_ref()
                    .and_then(|t| t.type_key.clone()),
                activity_id: activity.activity_id,
                activity_name: activity.activity_name.clone(),
            })
        })
        .collect()
}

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
