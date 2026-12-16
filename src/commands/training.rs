//! Numbers computed here from the activity list. Each is defined in docs/metrics.md.

use std::collections::{BTreeMap, HashMap};

use jiff::{ToSpan, ZonedDateTime, civil::Date};
use serde::Serialize;

use crate::{
    Context,
    api::{ActivityFilter, models::Activity},
    dates,
    error::Error,
    output::{self, Column, clock},
    source::Source,
    units::Units,
};

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    /// Totals per sport, most time first. Without dates, the last 28 days
    Summary {
        #[command(flatten)]
        args: Args,
        /// Count each sub-sport, such as treadmill_running, as its main sport. One more request
        #[arg(long)]
        main_sports: bool,
    },
    /// Totals per week or month. Without dates, the last 12 weeks
    Volume {
        #[command(flatten)]
        args: Args,
        /// Weeks start on Monday
        #[arg(long, value_enum, default_value_t = Period::Week)]
        by: Period,
    },
    /// Time in each heart rate zone. Without dates, the last 28 days
    Zones(Args),
    /// Garmin's training load per day, with 7-day and 28-day averages. Without dates, the last 28 days
    Load(Args),
    /// Fitness, fatigue and form per day, from Garmin's training load. Without dates, the last 90
    /// days. Also reads the 126 days before them
    Fitness(Args),
    /// Monotony and strain per week, from Garmin's training load. Weeks start on Monday. Without
    /// dates, the last 12 weeks
    Monotony(Args),
}

#[derive(Debug, clap::Args)]
pub struct Args {
    #[command(flatten)]
    dates: dates::Args,
    /// Read what garmin sync stored, and send no request
    #[arg(long)]
    offline: bool,
    #[command(flatten)]
    output: output::Args,
}

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum Period {
    Week,
    Month,
}

pub fn run(context: &Context, command: &Command) -> Result<(), Error> {
    let units = context.units;
    match command {
        Command::Summary { args, main_sports } => {
            let range = args.dates.range_or_last(28)?;
            let source = context.source(args.offline)?;
            let activities = activities(&source, range)?;
            let types = if *main_sports && !activities.is_empty() {
                source.activity_types()?
            } else {
                Vec::new()
            };
            let main: HashMap<&str, &str> = types
                .iter()
                .filter_map(|t| Some((t.key.as_deref()?, t.parent.as_deref()?)))
                .collect();
            let rows = summary(&activities, &main);
            output::print(&args.output, units, &rows, &SUMMARY)
        }
        Command::Volume { args, by } => {
            let (from, to) = args.dates.range_or_last(84)?;
            let range = (by.start(from), to);
            let rows = volume(
                &activities(&context.source(args.offline)?, range)?,
                range,
                *by,
            );
            output::print(&args.output, units, &rows, &VOLUME)
        }
        Command::Zones(args) => {
            let range = args.dates.range_or_last(28)?;
            let rows = zones(&activities(&context.source(args.offline)?, range)?);
            output::print(&args.output, units, &rows, &ZONES)
        }
        Command::Load(args) => {
            let (from, to) = args.dates.range_or_last(28)?;
            // The 28-day average of the first day needs the 27 days before it.
            let fetched = (from.saturating_sub(27.days()), to);
            let rows = load(
                &activities(&context.source(args.offline)?, fetched)?,
                (from, to),
            );
            output::print(&args.output, units, &rows, &LOAD)
        }
        Command::Fitness(args) => {
            let (from, to) = args.dates.range_or_last(90)?;
            // Days before the range count too, so that its first values are nearly settled.
            let start = from.saturating_sub(WARM_UP_DAYS.days());
            let activities = activities(&context.source(args.offline)?, (start, to))?;
            let rows = fitness(&activities, start, (from, to));
            output::print(&args.output, units, &rows, &FITNESS)
        }
        Command::Monotony(args) => {
            let (from, to) = args.dates.range_or_last(84)?;
            // Days after today would count as rest and change the week's numbers.
            let to = to.min(ZonedDateTime::now().date());
            let range = (Period::Week.start(from), to);
            let rows = monotony(&activities(&context.source(args.offline)?, range)?, range);
            output::print(&args.output, units, &rows, &MONOTONY)
        }
    }
}

fn activities(source: &Source, range: (Date, Date)) -> Result<Vec<Activity>, Error> {
    source.activities(&ActivityFilter {
        range: Some(range),
        sport: None,
        search: None,
        limit: None,
    })
}

/// The local day the activity started.
fn day(activity: &Activity) -> Option<Date> {
    activity
        .start_time_local
        .as_deref()?
        .get(..10)?
        .parse()
        .ok()
}

impl Period {
    fn start(self, date: Date) -> Date {
        match self {
            Self::Week => {
                let days = i64::from(date.weekday().to_monday_zero_offset());
                date.saturating_sub(days.days())
            }
            Self::Month => date.first_of_month(),
        }
    }
}

/// Missing values add nothing.
#[derive(Default)]
struct Totals {
    activities: u32,
    distance_m: f64,
    duration_s: f64,
    elevation_gain_m: f64,
    training_load: f64,
}

impl Totals {
    fn add(&mut self, activity: &Activity) {
        self.activities += 1;
        self.distance_m += activity.distance.unwrap_or(0.0);
        self.duration_s += activity.duration.unwrap_or(0.0);
        self.elevation_gain_m += activity.elevation_gain.unwrap_or(0.0);
        self.training_load += activity.activity_training_load.unwrap_or(0.0);
    }
}

// The fields of these structs are the public contract of `--json` and `--csv`. Adding one is fine,
// renaming or removing one is not.

#[derive(Serialize)]
struct Sport {
    sport: Option<String>,
    activities: u32,
    distance_m: f64,
    duration_s: f64,
    elevation_gain_m: f64,
    training_load: f64,
}

/// `main` maps a sub-sport to its main sport. Sports not in it stay as they are.
fn summary(activities: &[Activity], main: &HashMap<&str, &str>) -> Vec<Sport> {
    let mut sports: BTreeMap<Option<&str>, Totals> = BTreeMap::new();
    for activity in activities {
        let sport = activity
            .activity_type
            .as_ref()
            .and_then(|t| t.type_key.as_deref())
            .map(|key| main.get(key).copied().unwrap_or(key));
        sports.entry(sport).or_default().add(activity);
    }
    let mut rows: Vec<Sport> = sports
        .into_iter()
        .map(|(sport, t)| Sport {
            sport: sport.map(str::to_owned),
            activities: t.activities,
            distance_m: t.distance_m,
            duration_s: t.duration_s,
            elevation_gain_m: t.elevation_gain_m,
            training_load: t.training_load,
        })
        .collect();
    rows.sort_by(|a, b| b.duration_s.total_cmp(&a.duration_s));
    rows
}

const SUMMARY: [Column<Sport>; 6] = [
    Column::left("SPORT", |s| s.sport.clone()),
    Column::right("ACTIVITIES", |s| Some(s.activities.to_string())),
    Column::distance(|s| Some(s.distance_m)),
    Column::right("TIME", |s| Some(clock(s.duration_s))),
    Column::measure("ELEVATION", |s| Some(s.elevation_gain_m), Units::elevation),
    Column::right("LOAD", |s| Some(format!("{:.0}", s.training_load))),
];

#[derive(Serialize)]
struct Volume {
    /// The Monday of the week, or the first day of the month.
    period_start: String,
    activities: u32,
    distance_m: f64,
    duration_s: f64,
    elevation_gain_m: f64,
    training_load: f64,
}

/// One line per period from the start of the range, including periods without activities.
fn volume(activities: &[Activity], (from, to): (Date, Date), by: Period) -> Vec<Volume> {
    let step = match by {
        Period::Week => 1.week(),
        Period::Month => 1.month(),
    };
    let mut periods: BTreeMap<Date, Totals> = by
        .start(from)
        .series(step)
        .take_while(|start| *start <= to)
        .map(|start| (start, Totals::default()))
        .collect();
    for activity in activities {
        let period = day(activity).and_then(|day| periods.get_mut(&by.start(day)));
        if let Some(totals) = period {
            totals.add(activity);
        }
    }
    periods
        .into_iter()
        .map(|(start, t)| Volume {
            period_start: start.to_string(),
            activities: t.activities,
            distance_m: t.distance_m,
            duration_s: t.duration_s,
            elevation_gain_m: t.elevation_gain_m,
            training_load: t.training_load,
        })
        .collect()
}

const VOLUME: [Column<Volume>; 6] = [
    Column::left("PERIOD", |v| Some(v.period_start.clone())),
    Column::right("ACTIVITIES", |v| Some(v.activities.to_string())),
    Column::distance(|v| Some(v.distance_m)),
    Column::right("TIME", |v| Some(clock(v.duration_s))),
    Column::measure("ELEVATION", |v| Some(v.elevation_gain_m), Units::elevation),
    Column::right("LOAD", |v| Some(format!("{:.0}", v.training_load))),
];

#[derive(Serialize)]
struct Zone {
    zone: u8,
    duration_s: f64,
    /// Share of the time in all five zones.
    share_pct: f64,
}

/// No lines if no activity has zone times.
fn zones(activities: &[Activity]) -> Vec<Zone> {
    let mut seconds = [0.0; 5];
    for a in activities {
        let zones = [
            a.hr_time_in_zone_1,
            a.hr_time_in_zone_2,
            a.hr_time_in_zone_3,
            a.hr_time_in_zone_4,
            a.hr_time_in_zone_5,
        ];
        for (total, zone) in seconds.iter_mut().zip(zones) {
            *total += zone.unwrap_or(0.0);
        }
    }
    let all: f64 = seconds.iter().sum();
    if all <= 0.0 {
        return Vec::new();
    }
    (1..)
        .zip(seconds)
        .map(|(zone, duration_s)| Zone {
            zone,
            duration_s,
            share_pct: duration_s / all * 100.0,
        })
        .collect()
}

const ZONES: [Column<Zone>; 3] = [
    Column::left("ZONE", |z| Some(z.zone.to_string())),
    Column::right("TIME", |z| Some(clock(z.duration_s))),
    Column::right("SHARE", |z| Some(format!("{:.0}%", z.share_pct))),
];

#[derive(Serialize)]
struct Load {
    date: String,
    training_load: f64,
    load_7d_avg: f64,
    load_28d_avg: f64,
}

/// Garmin's training load of each day with activities.
fn daily_load(activities: &[Activity]) -> BTreeMap<Date, f64> {
    let mut daily: BTreeMap<Date, f64> = BTreeMap::new();
    for activity in activities {
        if let Some(day) = day(activity) {
            *daily.entry(day).or_default() += activity.activity_training_load.unwrap_or(0.0);
        }
    }
    daily
}

/// One line per day of the range. `activities` must also cover the 27 days before it.
fn load(activities: &[Activity], (from, to): (Date, Date)) -> Vec<Load> {
    let daily = daily_load(activities);
    let average = |last: Date, days: i64| {
        let first = last.saturating_sub((days - 1).days());
        daily.range(first..=last).map(|(_, load)| load).sum::<f64>() / days as f64
    };
    from.series(1.day())
        .take_while(|date| *date <= to)
        .map(|date| Load {
            date: date.to_string(),
            training_load: daily.get(&date).copied().unwrap_or(0.0),
            load_7d_avg: average(date, 7),
            load_28d_avg: average(date, 28),
        })
        .collect()
}

const LOAD: [Column<Load>; 4] = [
    Column::left("DATE", |l| Some(l.date.clone())),
    Column::right("LOAD", |l| Some(format!("{:.0}", l.training_load))),
    Column::right("7-DAY AVG", |l| Some(format!("{:.0}", l.load_7d_avg))),
    Column::right("28-DAY AVG", |l| Some(format!("{:.0}", l.load_28d_avg))),
];

/// Days for fitness and fatigue to fall to 1/e of a day's load. Coggan's nominal values, not
/// fitted per person: see docs/metrics.md.
const FITNESS_DAYS: f64 = 42.0;
const FATIGUE_DAYS: f64 = 7.0;
/// Three times the fitness days: what came before weighs e^-3, about 5%.
const WARM_UP_DAYS: i64 = 126;

#[derive(Serialize)]
struct Fitness {
    date: String,
    training_load: f64,
    fitness: f64,
    fatigue: f64,
    form: f64,
}

/// One line per day of the range. Each day's load is added to fitness and fatigue, which decay
/// exponentially. They start at 0 on `start`, so `activities` should cover from there.
fn fitness(activities: &[Activity], start: Date, (from, to): (Date, Date)) -> Vec<Fitness> {
    let daily = daily_load(activities);
    // The share of a day's load in each, so that the same load every day settles at that load.
    let fitness_share = 1.0 - (-1.0 / FITNESS_DAYS).exp();
    let fatigue_share = 1.0 - (-1.0 / FATIGUE_DAYS).exp();
    let (mut fitness, mut fatigue) = (0.0, 0.0);
    let mut rows = Vec::new();
    for date in start.series(1.day()).take_while(|date| *date <= to) {
        let load = daily.get(&date).copied().unwrap_or(0.0);
        fitness += fitness_share * (load - fitness);
        fatigue += fatigue_share * (load - fatigue);
        if date >= from {
            rows.push(Fitness {
                date: date.to_string(),
                training_load: load,
                fitness,
                fatigue,
                form: fitness - fatigue,
            });
        }
    }
    rows
}

const FITNESS: [Column<Fitness>; 5] = [
    Column::left("DATE", |f| Some(f.date.clone())),
    Column::right("LOAD", |f| Some(format!("{:.0}", f.training_load))),
    Column::right("FITNESS", |f| Some(format!("{:.0}", f.fitness))),
    Column::right("FATIGUE", |f| Some(format!("{:.0}", f.fatigue))),
    // Adding 0 turns -0 into 0, so that a form just below 0 does not print as -0.
    Column::right("FORM", |f| Some(format!("{:.0}", f.form.round() + 0.0))),
];

#[derive(Serialize)]
struct Monotony {
    /// The Monday of the week.
    week_start: String,
    /// Days of the week counted: 7, or fewer for a week that the range ends in.
    days: u32,
    training_load: f64,
    daily_load_mean: f64,
    /// Population standard deviation of the daily loads.
    daily_load_sd: f64,
    /// `None` for a week of fewer than 7 days, whose numbers are on another scale, and when every
    /// day had the same load, as the ratio is then undefined.
    monotony: Option<f64>,
    strain: Option<f64>,
}

/// One line per week from `from`, a Monday, to `to`. Days without activities count as 0.
fn monotony(activities: &[Activity], (from, to): (Date, Date)) -> Vec<Monotony> {
    let daily = daily_load(activities);
    let mut rows = Vec::new();
    for week in from.series(1.week()).take_while(|week| *week <= to) {
        let loads: Vec<f64> = week
            .series(1.day())
            .take(7)
            .take_while(|day| *day <= to)
            .map(|day| daily.get(&day).copied().unwrap_or(0.0))
            .collect();
        let days = loads.len() as f64;
        let total: f64 = loads.iter().sum();
        let mean = total / days;
        let sd = (loads.iter().map(|load| (load - mean).powi(2)).sum::<f64>() / days).sqrt();
        // Relative, because equal fractional loads leave a standard deviation of about 1e-14.
        let monotony = (loads.len() == 7 && sd > mean * 1e-9).then(|| mean / sd);
        rows.push(Monotony {
            week_start: week.to_string(),
            days: loads.len() as u32,
            training_load: total,
            daily_load_mean: mean,
            daily_load_sd: sd,
            monotony,
            strain: monotony.map(|monotony| total * monotony),
        });
    }
    rows
}

const MONOTONY: [Column<Monotony>; 7] = [
    Column::left("WEEK", |m| Some(m.week_start.clone())),
    Column::right("DAYS", |m| Some(m.days.to_string())),
    Column::right("LOAD", |m| Some(format!("{:.0}", m.training_load))),
    Column::right("DAILY MEAN", |m| Some(format!("{:.0}", m.daily_load_mean))),
    Column::right("DAILY SD", |m| Some(format!("{:.0}", m.daily_load_sd))),
    Column::right("MONOTONY", |m| m.monotony.map(|v| format!("{v:.2}"))),
    Column::right("STRAIN", |m| m.strain.map(|v| format!("{v:.0}"))),
];

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn periods_start_on_monday_or_the_first() {
        // 2026-03-01 is a Sunday.
        assert_eq!(Period::Week.start(date(2026, 3, 1)), date(2026, 2, 23));
        assert_eq!(Period::Week.start(date(2026, 3, 2)), date(2026, 3, 2));
        assert_eq!(Period::Week.start(date(2027, 1, 1)), date(2026, 12, 28));
        assert_eq!(Period::Month.start(date(2028, 2, 29)), date(2028, 2, 1));
    }

    fn on(day: Date, load: f64) -> Activity {
        Activity {
            start_time_local: Some(format!("{day} 08:00:00")),
            activity_training_load: Some(load),
            ..Activity::default()
        }
    }

    #[test]
    fn fitness_and_fatigue_decay_from_each_days_load() {
        let start = date(2026, 3, 1);
        let rows = fitness(&[on(start, 100.0)], start, (start, date(2026, 3, 2)));
        let (fit, tired) = (1.0 - (-1.0 / 42.0_f64).exp(), 1.0 - (-1.0 / 7.0_f64).exp());
        assert!((rows[0].fitness - 100.0 * fit).abs() < 1e-9);
        assert!((rows[0].fatigue - 100.0 * tired).abs() < 1e-9);
        // A day later, with no load, each has fallen by e^(-1/days).
        assert!((rows[1].fitness - 100.0 * fit * (-1.0 / 42.0_f64).exp()).abs() < 1e-9);
        assert!((rows[1].fatigue - 100.0 * tired * (-1.0 / 7.0_f64).exp()).abs() < 1e-9);
        assert!((rows[1].form - (rows[1].fitness - rows[1].fatigue)).abs() < 1e-9);
    }

    #[test]
    fn monotony_counts_rest_days_and_stops_at_the_range() {
        let monday = date(2026, 3, 2);
        let rows = monotony(
            &[on(monday, 100.0), on(date(2026, 3, 4), 80.0)],
            (monday, date(2026, 3, 10)),
        );
        let week = &rows[0];
        assert_eq!(week.days, 7);
        assert!((week.daily_load_mean - 180.0 / 7.0).abs() < 1e-9);
        assert!((week.daily_load_sd - 41.007714555449496).abs() < 1e-9);
        assert!((week.monotony.unwrap() - 0.6270597128624559).abs() < 1e-9);
        assert!((week.strain.unwrap() - 112.87074831524205).abs() < 1e-9);
        // The next week ends with the range, on Tuesday, and has no load.
        assert_eq!(rows[1].days, 2);
        assert_eq!(rows[1].monotony, None);
        assert_eq!(rows[1].strain, None);
    }

    #[test]
    fn monotony_is_empty_for_a_part_week_or_equal_days() {
        let monday = date(2026, 3, 2);
        // A load on Monday, seen on Tuesday: on a full week it would be a number.
        let part = monotony(&[on(monday, 50.0)], (monday, date(2026, 3, 3)));
        assert_eq!(
            (part[0].days, part[0].monotony, part[0].strain),
            (2, None, None)
        );
        // The same fractional load every day leaves a standard deviation of about 1e-14.
        let same: Vec<Activity> = monday
            .series(1.day())
            .take(7)
            .map(|day| on(day, 87.3))
            .collect();
        let week = monotony(&same, (monday, date(2026, 3, 8)));
        assert_eq!((week[0].days, week[0].monotony), (7, None));
    }

    #[test]
    fn the_same_load_every_day_settles_at_that_load() {
        let start = date(2025, 1, 1);
        let end = date(2026, 1, 1);
        let days: Vec<Activity> = start
            .series(1.day())
            .take_while(|day| *day <= end)
            .map(|day| on(day, 50.0))
            .collect();
        let last = fitness(&days, start, (end, end)).remove(0);
        assert!((last.fitness - 50.0).abs() < 0.01, "{}", last.fitness);
        assert!((last.fatigue - 50.0).abs() < 1e-9);
        assert!(last.form.abs() < 0.01);
    }
}
