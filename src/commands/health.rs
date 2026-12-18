use std::collections::BTreeMap;

use jiff::{
    Timestamp, ToSpan, ZonedDateTime,
    civil::{Date, DateTime},
};
use serde::Serialize;
use serde_json::Number;

use crate::{
    Context,
    api::models,
    dates::{self, millis_with_offset},
    error::Error,
    output::{self, Column, clock},
    units::Units,
};

/// Most commands print one line per day, oldest first. Without dates, the last 7 days.
#[derive(Debug, clap::Subcommand)]
pub enum Command {
    /// Steps, calories, resting heart rate, stress and Body Battery per day
    Summary(Args),
    /// Sleep score, times and stages per night
    Sleep(Args),
    /// Overnight heart rate variability
    Hrv(Args),
    /// Resting heart rate per day
    RestingHr(Args),
    /// Overnight HRV and resting heart rate per day, each with its 7-day average and a band from
    /// the 60 days before. Without dates, the last 28 days. Also reads the 66 days before them
    Trends(Args),
    /// Stress level and duration per day
    Stress(Args),
    /// Body Battery per day
    BodyBattery(Args),
    /// Steps per day
    Steps(Args),
    /// Breathing rate per day
    Respiration(Args),
    /// Blood oxygen (pulse ox) per day
    Spo2(Args),
    /// Water drunk per day, as logged
    Hydration(Args),
    /// Weight and body composition, from the last weigh-in of each day. Without dates, the last
    /// 90 days
    Weight(Args),
    /// Heart rate through one day, every few minutes. Times use the offset from GMT at the start
    /// of the day, so on a day the clocks change, those after the change are an hour off
    HeartRate {
        /// The day, as YYYY-MM-DD. The default is today
        #[arg(long, value_name = "DATE")]
        date: Option<Date>,
        #[command(flatten)]
        output: output::Args,
    },
    /// Garmin's Fitness Age, the latest on or before a day
    FitnessAge {
        /// The day, as YYYY-MM-DD. The default is today
        #[arg(long, value_name = "DATE")]
        date: Option<Date>,
        #[command(flatten)]
        output: output::Args,
    },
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

pub fn run(context: &Context, command: &Command) -> Result<(), Error> {
    let units = context.units;
    match command {
        Command::Summary(args) => daily(context, args, Summary::from, &SUMMARY),
        Command::RestingHr(args) => daily(context, args, RestingHr::from, &RESTING_HR),
        Command::Stress(args) => daily(context, args, Stress::from, &STRESS),
        Command::BodyBattery(args) => daily(context, args, BodyBattery::from, &BODY_BATTERY),
        Command::Steps(args) => daily(context, args, Steps::from, &STEPS),
        Command::Respiration(args) => daily(context, args, Respiration::from, &RESPIRATION),
        Command::Spo2(args) => daily(context, args, Spo2::from, &SPO2),
        Command::Hydration(args) => daily(context, args, Hydration::from, &HYDRATION),
        Command::Weight(args) => {
            let range = args.dates.range_or_last(90)?;
            let mut days = context.source(args.offline)?.weight(range)?;
            days.sort_by(|a, b| a.summary_date.cmp(&b.summary_date));
            let days: Vec<_> = days.into_iter().map(Weight::from).collect();
            output::print(&args.output, units, &days, &WEIGHT)
        }
        Command::HeartRate { date, output } => {
            let date = date.unwrap_or_else(|| ZonedDateTime::now().date());
            let samples = context
                .connect()?
                .heart_rate(date)?
                .map(samples)
                .unwrap_or_default();
            output::print(output, units, &samples, &HEART_RATE)
        }
        Command::FitnessAge { date, output } => {
            let date = date.unwrap_or_else(|| ZonedDateTime::now().date());
            match context.connect()?.fitness_age(date)? {
                Some(age) => output::print_one(output, units, &FitnessAge::from(age), &FITNESS_AGE),
                None => {
                    eprintln!("No data.");
                    Ok(())
                }
            }
        }
        Command::Sleep(args) => {
            let range = args.dates.range_or_last(7)?;
            let mut nights = context.source(args.offline)?.sleep(range)?;
            nights.sort_by(|a, b| a.calendar_date.cmp(&b.calendar_date));
            let nights: Vec<_> = nights.into_iter().map(Sleep::from).collect();
            output::print(&args.output, units, &nights, &SLEEP)
        }
        Command::Trends(args) => {
            let (from, to) = args.dates.range_or_last(28)?;
            // Days after today have no data, and would only print empty rows.
            let to = to.min(ZonedDateTime::now().date());
            if from > to {
                return output::print(&args.output, units, &[], &TRENDS);
            }
            let start = from.saturating_sub((BASELINE_DAYS + WEEK_DAYS - 1).days());
            let source = context.source(args.offline)?;
            let resting_hr = by_day(source.daily_summaries((start, to))?.into_iter().map(|day| {
                let resting = day.heart_rate.and_then(|hr| hr.resting_value);
                (day.calendar_date, resting)
            }));
            let hrv = by_day(
                source
                    .hrv((start, to))?
                    .into_iter()
                    .map(|night| (night.calendar_date, night.last_night_avg)),
            );
            let rows = trends(&hrv, &resting_hr, (from, to));
            output::print(&args.output, units, &rows, &TRENDS)
        }
        Command::Hrv(args) => {
            let range = args.dates.range_or_last(7)?;
            let mut nights = context.source(args.offline)?.hrv(range)?;
            nights.sort_by(|a, b| a.calendar_date.cmp(&b.calendar_date));
            let nights: Vec<_> = nights.into_iter().map(Hrv::from).collect();
            output::print(&args.output, units, &nights, &HRV)
        }
    }
}

fn daily<T: Serialize>(
    context: &Context,
    args: &Args,
    row: fn(models::DailySummary) -> T,
    columns: &[Column<T>],
) -> Result<(), Error> {
    let range = args.dates.range_or_last(7)?;
    let mut days = context.source(args.offline)?.daily_summaries(range)?;
    days.sort_by(|a, b| a.calendar_date.cmp(&b.calendar_date));
    let rows: Vec<T> = days.into_iter().map(row).collect();
    output::print(&args.output, context.units, &rows, columns)
}

// The fields of these structs are the public contract of `--json` and `--csv`. Adding one is fine,
// renaming or removing one is not.

#[derive(Serialize)]
struct Summary {
    date: Option<String>,
    steps: Option<Number>,
    distance_m: Option<f64>,
    calories_kcal: Option<Number>,
    active_calories_kcal: Option<Number>,
    moderate_intensity_min: Option<Number>,
    vigorous_intensity_min: Option<Number>,
    resting_hr_bpm: Option<Number>,
    avg_stress: Option<Number>,
    body_battery_high: Option<Number>,
    body_battery_low: Option<Number>,
}

impl From<models::DailySummary> for Summary {
    fn from(day: models::DailySummary) -> Self {
        let steps = day.movement.and_then(|m| m.steps).unwrap_or_default();
        let calories = day.calories.unwrap_or_default();
        let intensity = day.intensity_minutes.unwrap_or_default();
        let body_battery = day.body_battery.unwrap_or_default();
        Self {
            date: day.calendar_date,
            steps: steps.value,
            distance_m: steps.distance_in_meters,
            calories_kcal: calories.burned_total,
            active_calories_kcal: calories.burned_active,
            moderate_intensity_min: intensity.moderate,
            vigorous_intensity_min: intensity.vigorous,
            resting_hr_bpm: day.heart_rate.and_then(|hr| hr.resting_value),
            avg_stress: day.stress.and_then(|stress| stress.avg_level),
            body_battery_high: body_battery.max_value,
            body_battery_low: body_battery.min_value,
        }
    }
}

const SUMMARY: [Column<Summary>; 8] = [
    Column::left("DATE", |d| d.date.clone()),
    Column::right("STEPS", |d| text(&d.steps)),
    Column::distance(|d| d.distance_m),
    Column::right("KCAL", |d| text(&d.calories_kcal)),
    Column::right("RESTING HR", |d| text(&d.resting_hr_bpm)),
    Column::right("STRESS", |d| text(&d.avg_stress)),
    Column::right("BATTERY HIGH", |d| text(&d.body_battery_high)),
    Column::right("BATTERY LOW", |d| text(&d.body_battery_low)),
];

#[derive(Serialize)]
struct Steps {
    date: Option<String>,
    steps: Option<Number>,
    steps_goal: Option<Number>,
    distance_m: Option<f64>,
}

impl From<models::DailySummary> for Steps {
    fn from(day: models::DailySummary) -> Self {
        let steps = day.movement.and_then(|m| m.steps).unwrap_or_default();
        Self {
            date: day.calendar_date,
            steps: steps.value,
            steps_goal: steps.goal,
            distance_m: steps.distance_in_meters,
        }
    }
}

const STEPS: [Column<Steps>; 4] = [
    Column::left("DATE", |d| d.date.clone()),
    Column::right("STEPS", |d| text(&d.steps)),
    Column::right("GOAL", |d| text(&d.steps_goal)),
    Column::distance(|d| d.distance_m),
];

#[derive(Serialize)]
struct RestingHr {
    date: Option<String>,
    resting_hr_bpm: Option<Number>,
    min_hr_bpm: Option<Number>,
    max_hr_bpm: Option<Number>,
}

impl From<models::DailySummary> for RestingHr {
    fn from(day: models::DailySummary) -> Self {
        let hr = day.heart_rate.unwrap_or_default();
        Self {
            date: day.calendar_date,
            resting_hr_bpm: hr.resting_value,
            min_hr_bpm: hr.min_value,
            max_hr_bpm: hr.max_value,
        }
    }
}

const RESTING_HR: [Column<RestingHr>; 4] = [
    Column::left("DATE", |d| d.date.clone()),
    Column::right("RESTING HR", |d| text(&d.resting_hr_bpm)),
    Column::right("MIN HR", |d| text(&d.min_hr_bpm)),
    Column::right("MAX HR", |d| text(&d.max_hr_bpm)),
];

#[derive(Serialize)]
struct Stress {
    date: Option<String>,
    avg_stress: Option<Number>,
    max_stress: Option<Number>,
    rest_s: Option<f64>,
    low_stress_s: Option<f64>,
    medium_stress_s: Option<f64>,
    high_stress_s: Option<f64>,
}

impl From<models::DailySummary> for Stress {
    fn from(day: models::DailySummary) -> Self {
        let stress = day.stress.unwrap_or_default();
        let seconds = |millis: Option<f64>| millis.map(|millis| millis / 1000.0);
        Self {
            date: day.calendar_date,
            avg_stress: stress.avg_level,
            max_stress: stress.max_level,
            rest_s: seconds(stress.rest_duration_in_millis),
            low_stress_s: seconds(stress.low_stress_duration_in_millis),
            medium_stress_s: seconds(stress.medium_stress_duration_in_millis),
            high_stress_s: seconds(stress.high_stress_duration_in_millis),
        }
    }
}

const STRESS: [Column<Stress>; 7] = [
    Column::left("DATE", |d| d.date.clone()),
    Column::right("AVG", |d| text(&d.avg_stress)),
    Column::right("MAX", |d| text(&d.max_stress)),
    Column::right("REST", |d| d.rest_s.map(clock)),
    Column::right("LOW", |d| d.low_stress_s.map(clock)),
    Column::right("MEDIUM", |d| d.medium_stress_s.map(clock)),
    Column::right("HIGH", |d| d.high_stress_s.map(clock)),
];

#[derive(Serialize)]
struct BodyBattery {
    date: Option<String>,
    body_battery_high: Option<Number>,
    body_battery_low: Option<Number>,
    body_battery_charged: Option<Number>,
    body_battery_drained: Option<Number>,
}

impl From<models::DailySummary> for BodyBattery {
    fn from(day: models::DailySummary) -> Self {
        let body_battery = day.body_battery.unwrap_or_default();
        Self {
            date: day.calendar_date,
            body_battery_high: body_battery.max_value,
            body_battery_low: body_battery.min_value,
            body_battery_charged: body_battery.charged_value,
            body_battery_drained: body_battery.drained_value,
        }
    }
}

const BODY_BATTERY: [Column<BodyBattery>; 5] = [
    Column::left("DATE", |d| d.date.clone()),
    Column::right("HIGH", |d| text(&d.body_battery_high)),
    Column::right("LOW", |d| text(&d.body_battery_low)),
    Column::right("CHARGED", |d| text(&d.body_battery_charged)),
    Column::right("DRAINED", |d| text(&d.body_battery_drained)),
];

#[derive(Serialize)]
struct Sleep {
    date: Option<String>,
    sleep_score: Option<Number>,
    start_time: Option<String>,
    end_time: Option<String>,
    sleep_s: Option<f64>,
    deep_s: Option<f64>,
    light_s: Option<f64>,
    rem_s: Option<f64>,
    awake_s: Option<f64>,
    nap_s: Option<f64>,
    avg_hr_bpm: Option<f64>,
}

impl From<models::Sleep> for Sleep {
    fn from(night: models::Sleep) -> Self {
        let time = |local: Option<i64>, gmt| millis_with_offset(local?, gmt);
        let scores = night.sleep_scores.unwrap_or_default();
        Self {
            date: night.calendar_date,
            sleep_score: scores.overall.and_then(|score| score.value),
            start_time: time(night.start_local, night.start_gmt),
            end_time: time(night.end_local, night.end_gmt),
            sleep_s: night.sleep_time_seconds,
            deep_s: night.deep_sleep_seconds,
            light_s: night.light_sleep_seconds,
            rem_s: night.rem_sleep_seconds,
            awake_s: night.awake_sleep_seconds,
            nap_s: night.nap_time_seconds,
            avg_hr_bpm: night.avg_heart_rate,
        }
    }
}

const SLEEP: [Column<Sleep>; 9] = [
    Column::left("DATE", |n| n.date.clone()),
    Column::right("SCORE", |n| text(&n.sleep_score)),
    Column::left("FROM", |n| hour(&n.start_time)),
    Column::left("TO", |n| hour(&n.end_time)),
    Column::right("SLEEP", |n| n.sleep_s.map(clock)),
    Column::right("DEEP", |n| n.deep_s.map(clock)),
    Column::right("LIGHT", |n| n.light_s.map(clock)),
    Column::right("REM", |n| n.rem_s.map(clock)),
    Column::right("AWAKE", |n| n.awake_s.map(clock)),
];

#[derive(Serialize)]
struct Hrv {
    date: Option<String>,
    last_night_avg_ms: Option<Number>,
    last_night_5min_high_ms: Option<Number>,
    weekly_avg_ms: Option<Number>,
    baseline_low_ms: Option<Number>,
    baseline_high_ms: Option<Number>,
    status: Option<String>,
}

impl From<models::Hrv> for Hrv {
    fn from(night: models::Hrv) -> Self {
        let baseline = night.baseline.unwrap_or_default();
        Self {
            date: night.calendar_date,
            last_night_avg_ms: night.last_night_avg,
            last_night_5min_high_ms: night.last_night_5_min_high,
            weekly_avg_ms: night.weekly_avg,
            baseline_low_ms: baseline.balanced_low,
            baseline_high_ms: baseline.balanced_upper,
            status: night.status,
        }
    }
}

const HRV: [Column<Hrv>; 6] = [
    Column::left("DATE", |n| n.date.clone()),
    Column::right("LAST NIGHT", |n| text(&n.last_night_avg_ms)),
    Column::right("7-DAY AVG", |n| text(&n.weekly_avg_ms)),
    Column::right("BASELINE LOW", |n| text(&n.baseline_low_ms)),
    Column::right("BASELINE HIGH", |n| text(&n.baseline_high_ms)),
    Column::left("STATUS", |n| n.status.clone()),
];

#[derive(Serialize)]
struct Respiration {
    date: Option<String>,
    avg_brpm: Option<Number>,
    min_brpm: Option<Number>,
    max_brpm: Option<Number>,
}

impl From<models::DailySummary> for Respiration {
    fn from(day: models::DailySummary) -> Self {
        let reading = day.respiration.unwrap_or_default();
        Self {
            date: day.calendar_date,
            avg_brpm: reading.avg_value,
            min_brpm: reading.min_value,
            max_brpm: reading.max_value,
        }
    }
}

const RESPIRATION: [Column<Respiration>; 4] = [
    Column::left("DATE", |d| d.date.clone()),
    Column::right("AVG", |d| text(&d.avg_brpm)),
    Column::right("LOW", |d| text(&d.min_brpm)),
    Column::right("HIGH", |d| text(&d.max_brpm)),
];

#[derive(Serialize)]
struct Spo2 {
    date: Option<String>,
    avg_spo2_pct: Option<Number>,
    min_spo2_pct: Option<Number>,
}

impl From<models::DailySummary> for Spo2 {
    fn from(day: models::DailySummary) -> Self {
        let reading = day.pulse_ox.unwrap_or_default();
        Self {
            date: day.calendar_date,
            avg_spo2_pct: reading.avg_value,
            min_spo2_pct: reading.min_value,
        }
    }
}

const SPO2: [Column<Spo2>; 3] = [
    Column::left("DATE", |d| d.date.clone()),
    Column::right("AVG %", |d| text(&d.avg_spo2_pct)),
    Column::right("LOW %", |d| text(&d.min_spo2_pct)),
];

#[derive(Serialize)]
struct Hydration {
    date: Option<String>,
    consumed_ml: Option<Number>,
    goal_ml: Option<Number>,
}

impl From<models::DailySummary> for Hydration {
    fn from(day: models::DailySummary) -> Self {
        let hydration = day.hydration.unwrap_or_default();
        Self {
            date: day.calendar_date,
            consumed_ml: hydration.consumed_in_ml,
            goal_ml: hydration.goal_in_ml,
        }
    }
}

// shortcut: milliliters in every unit system, add fluid ounces when someone asks.
const HYDRATION: [Column<Hydration>; 3] = [
    Column::left("DATE", |d| d.date.clone()),
    Column::right("ML", |d| text(&d.consumed_ml)),
    Column::right("GOAL ML", |d| text(&d.goal_ml)),
];

#[derive(Serialize)]
struct Sample {
    time: Option<String>,
    hr_bpm: Option<Number>,
}

fn samples(day: models::DailyHeartRate) -> Vec<Sample> {
    let column = |name: &str, default: usize| {
        let descriptors = day
            .heart_rate_value_descriptors
            .as_deref()
            .unwrap_or_default();
        descriptors
            .iter()
            .find(|d| d.key.as_deref() == Some(name))
            .and_then(|d| d.index)
            .unwrap_or(default)
    };
    let (time, bpm) = (column("timestamp", 0), column("heartrate", 1));
    // Local time minus GMT at the start of the day.
    let parse = |text: &Option<String>| text.as_deref()?.parse::<DateTime>().ok();
    let shift = parse(&day.start_timestamp_local)
        .zip(parse(&day.start_timestamp_gmt))
        .and_then(|(local, gmt)| i64::try_from(local.duration_since(gmt).as_millis()).ok());
    // shortcut: one offset for the whole day, wrong after a clock change. Garmin sends no time
    // zone; use one if it ever does.
    let time_of = |millis: &Number| {
        let millis = millis.as_i64()?;
        match shift {
            Some(shift) => millis_with_offset(millis.checked_add(shift)?, Some(millis)),
            // Without an offset, GMT says so with a Z.
            None => Timestamp::from_millisecond(millis)
                .ok()
                .map(|t| t.to_string()),
        }
    };
    day.heart_rate_values
        .unwrap_or_default()
        .into_iter()
        .map(|row| Sample {
            time: row.get(time).and_then(Option::as_ref).and_then(time_of),
            hr_bpm: row.get(bpm).cloned().flatten(),
        })
        .collect()
}

const HEART_RATE: [Column<Sample>; 2] = [
    Column::left("TIME", |s| hour(&s.time)),
    Column::right("HR", |s| text(&s.hr_bpm)),
];

#[derive(Serialize)]
struct Weight {
    date: Option<String>,
    weight_kg: Option<f64>,
    bmi: Option<f64>,
    body_fat_pct: Option<f64>,
    body_water_pct: Option<f64>,
    muscle_mass_kg: Option<f64>,
    bone_mass_kg: Option<f64>,
}

impl From<models::DailyWeight> for Weight {
    fn from(day: models::DailyWeight) -> Self {
        let weight = day.latest_weight.unwrap_or_default();
        let kilograms = |grams: Option<f64>| grams.map(|grams| grams / 1000.0);
        Self {
            date: day.summary_date,
            weight_kg: kilograms(weight.weight),
            bmi: weight.bmi,
            body_fat_pct: weight.body_fat,
            body_water_pct: weight.body_water,
            muscle_mass_kg: kilograms(weight.muscle_mass),
            bone_mass_kg: kilograms(weight.bone_mass),
        }
    }
}

const WEIGHT: [Column<Weight>; 5] = [
    Column::left("DATE", |d| d.date.clone()),
    Column::measure("WEIGHT", |d| d.weight_kg, Units::weight),
    Column::right("BMI", |d| d.bmi.map(|bmi| format!("{bmi:.1}"))),
    Column::right("BODY FAT %", |d| {
        d.body_fat_pct.map(|fat| format!("{fat:.1}"))
    }),
    Column::measure("MUSCLE", |d| d.muscle_mass_kg, Units::weight),
];

#[derive(Serialize)]
struct FitnessAge {
    fitness_age_years: Option<f64>,
    age_years: Option<Number>,
    achievable_fitness_age_years: Option<f64>,
    previous_fitness_age_years: Option<f64>,
}

impl From<models::FitnessAge> for FitnessAge {
    fn from(age: models::FitnessAge) -> Self {
        Self {
            fitness_age_years: age.fitness_age,
            age_years: age.chronological_age,
            achievable_fitness_age_years: age.achievable_fitness_age,
            previous_fitness_age_years: age.previous_fitness_age,
        }
    }
}

const FITNESS_AGE: [Column<FitnessAge>; 4] = [
    Column::right("Fitness Age", |a| years(a.fitness_age_years)),
    Column::right("Age", |a| text(&a.age_years)),
    Column::right("Achievable", |a| years(a.achievable_fitness_age_years)),
    Column::right("Previous", |a| years(a.previous_fitness_age_years)),
];

fn years(age: Option<f64>) -> Option<String> {
    age.map(|age| format!("{age:.1}"))
}

fn text(number: &Option<Number>) -> Option<String> {
    number.as_ref().map(Number::to_string)
}

/// 23:10 from 2026-12-12T23:10:00+01:00.
fn hour(time: &Option<String>) -> Option<String> {
    Some(time.as_ref()?.get(11..16)?.to_owned())
}

/// Days in each average.
const WEEK_DAYS: i64 = 7;
/// The fewest values an average needs.
const WEEK_VALUES: usize = 3;
/// Days before a day whose averages give its band.
const BASELINE_DAYS: i64 = 60;
/// The fewest averages a band needs.
const BASELINE_VALUES: usize = 30;

#[derive(Serialize)]
struct Trend {
    date: String,
    hrv_ms: Option<f64>,
    hrv_7d_avg_ms: Option<f64>,
    hrv_band_low_ms: Option<f64>,
    hrv_band_high_ms: Option<f64>,
    resting_hr_bpm: Option<f64>,
    resting_hr_7d_avg_bpm: Option<f64>,
    resting_hr_band_low_bpm: Option<f64>,
    resting_hr_band_high_bpm: Option<f64>,
}

/// The positive values by day. A day Garmin sends twice keeps its last positive value.
fn by_day(days: impl Iterator<Item = (Option<String>, Option<Number>)>) -> BTreeMap<Date, f64> {
    days.filter_map(|(date, value)| {
        let value = value?.as_f64().filter(|v| *v > 0.0)?;
        Some((date?.parse().ok()?, value))
    })
    .collect()
}

/// One row per day of the range.
fn trends(
    hrv: &BTreeMap<Date, f64>,
    resting_hr: &BTreeMap<Date, f64>,
    (from, to): (Date, Date),
) -> Vec<Trend> {
    from.series(1.day())
        .take_while(|day| *day <= to)
        .map(|day| {
            let (hrv_low, hrv_high) = band(hrv, day).unzip();
            let (resting_low, resting_high) = band(resting_hr, day).unzip();
            Trend {
                date: day.to_string(),
                hrv_ms: hrv.get(&day).copied(),
                hrv_7d_avg_ms: average(hrv, day),
                hrv_band_low_ms: hrv_low,
                hrv_band_high_ms: hrv_high,
                resting_hr_bpm: resting_hr.get(&day).copied(),
                resting_hr_7d_avg_bpm: average(resting_hr, day),
                resting_hr_band_low_bpm: resting_low,
                resting_hr_band_high_bpm: resting_high,
            }
        })
        .collect()
}

/// The mean of the values in the 7 days to `day`, if there are at least 3.
fn average(values: &BTreeMap<Date, f64>, day: Date) -> Option<f64> {
    let first = day.saturating_sub((WEEK_DAYS - 1).days());
    let week: Vec<f64> = values.range(first..=day).map(|(_, v)| *v).collect();
    (week.len() >= WEEK_VALUES).then(|| week.iter().sum::<f64>() / week.len() as f64)
}

/// The mean of the 7-day averages of the 60 days before `day`, plus and minus half their
/// population standard deviation, if there are at least 30 of them.
fn band(values: &BTreeMap<Date, f64>, day: Date) -> Option<(f64, f64)> {
    let averages: Vec<f64> = day
        .saturating_sub(BASELINE_DAYS.days())
        .series(1.day())
        .take_while(|d| *d < day)
        .filter_map(|d| average(values, d))
        .collect();
    if averages.len() < BASELINE_VALUES {
        return None;
    }
    let count = averages.len() as f64;
    let mean = averages.iter().sum::<f64>() / count;
    let sd = (averages.iter().map(|a| (a - mean).powi(2)).sum::<f64>() / count).sqrt();
    Some((mean - sd / 2.0, mean + sd / 2.0))
}

fn range_text(low: Option<f64>, high: Option<f64>) -> Option<String> {
    Some(format!("{:.1}-{:.1}", low?, high?))
}

const TRENDS: [Column<Trend>; 7] = [
    Column::left("DATE", |t| Some(t.date.clone())),
    Column::right("HRV", |t| t.hrv_ms.map(|v| format!("{v:.0}"))),
    Column::right("HRV 7D", |t| t.hrv_7d_avg_ms.map(|v| format!("{v:.1}"))),
    Column::right("HRV NORMAL", |t| {
        range_text(t.hrv_band_low_ms, t.hrv_band_high_ms)
    }),
    Column::right("RHR", |t| t.resting_hr_bpm.map(|v| format!("{v:.0}"))),
    Column::right("RHR 7D", |t| {
        t.resting_hr_7d_avg_bpm.map(|v| format!("{v:.1}"))
    }),
    Column::right("RHR NORMAL", |t| {
        range_text(t.resting_hr_band_low_bpm, t.resting_hr_band_high_bpm)
    }),
];

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    /// The value on each day is its number of days after 1 January.
    fn counting(first: i64, last: i64) -> BTreeMap<Date, f64> {
        let start = date(2026, 1, 1);
        (first..=last)
            .map(|i| (start.saturating_add(i.days()), i as f64))
            .collect()
    }

    #[test]
    fn only_positive_values_with_a_date_count() {
        let days = [
            (Some("2026-01-01".to_owned()), Some(Number::from(50))),
            (Some("2026-01-02".to_owned()), Some(Number::from(0))),
            (Some("2026-01-03".to_owned()), None),
            (None, Some(Number::from(51))),
            (Some("bad".to_owned()), Some(Number::from(52))),
            (Some("2026-01-04".to_owned()), Some(Number::from(53))),
            (Some("2026-01-04".to_owned()), Some(Number::from(54))),
        ];
        let expected = BTreeMap::from([(date(2026, 1, 1), 50.0), (date(2026, 1, 4), 54.0)]);
        assert_eq!(by_day(days.into_iter()), expected);
    }

    #[test]
    fn an_average_needs_3_values_in_7_days() {
        let values = counting(0, 1);
        assert_eq!(average(&values, date(2026, 1, 2)), None);
        let values = counting(0, 2);
        assert_eq!(average(&values, date(2026, 1, 3)), Some(1.0));
        // Day 0 is 7 days before 8 January, so only days 1 and 2 count.
        assert_eq!(average(&values, date(2026, 1, 8)), None);
        let values = counting(0, 9);
        assert_eq!(average(&values, date(2026, 1, 10)), Some(6.0));
    }

    #[test]
    fn the_band_is_half_a_deviation_around_60_days_of_averages() {
        // Day 70: the averages of days 10 to 69 are 7 to 66, each three less than its day.
        let values = counting(0, 70);
        let (low, high) = band(&values, date(2026, 3, 12)).unwrap();
        let sd = (3599.0_f64 / 12.0).sqrt();
        assert!((low - (36.5 - sd / 2.0)).abs() < 1e-9, "{low}");
        assert!((high - (36.5 + sd / 2.0)).abs() < 1e-9, "{high}");
        // With 29 averages before it, a day has no range.
        let values = counting(0, 34);
        assert_eq!(band(&values, date(2026, 2, 1)), None);
        assert!(band(&values, date(2026, 2, 2)).is_some());
    }

    #[test]
    fn the_example_in_the_docs_has_a_narrow_band() {
        // 58 and 62 in turn give 7-day averages of 59.71 and 60.29 in turn.
        let start = date(2026, 1, 1);
        let values: BTreeMap<Date, f64> = (0..80_i64)
            .map(|i| {
                (
                    start.saturating_add(i.days()),
                    if i % 2 == 0 { 58.0 } else { 62.0 },
                )
            })
            .collect();
        let (low, high) = band(&values, date(2026, 3, 21)).unwrap();
        assert!((low - (60.0 - 1.0 / 7.0)).abs() < 1e-9, "{low}");
        assert!((high - (60.0 + 1.0 / 7.0)).abs() < 1e-9, "{high}");
    }
}
