use serde::Serialize;
use serde_json::Number;

use crate::{
    api::{Client, models},
    dates::{self, millis_with_offset},
    error::Error,
    output::{self, Column, clock},
};

/// Each command prints one line per day, oldest first. Without dates, the last 7 days.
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
    /// Stress level and duration per day
    Stress(Args),
    /// Body Battery per day
    BodyBattery(Args),
    /// Steps per day
    Steps(Args),
}

#[derive(Debug, clap::Args)]
pub struct Args {
    #[command(flatten)]
    dates: dates::Args,
    #[command(flatten)]
    output: output::Args,
}

pub fn run(client: &Client, command: &Command) -> Result<(), Error> {
    match command {
        Command::Summary(args) => daily(client, args, Summary::from, &SUMMARY),
        Command::RestingHr(args) => daily(client, args, RestingHr::from, &RESTING_HR),
        Command::Stress(args) => daily(client, args, Stress::from, &STRESS),
        Command::BodyBattery(args) => daily(client, args, BodyBattery::from, &BODY_BATTERY),
        Command::Steps(args) => daily(client, args, Steps::from, &STEPS),
        Command::Sleep(args) => {
            let mut nights = client.sleep(args.dates.range_or_week()?)?;
            nights.sort_by(|a, b| a.calendar_date.cmp(&b.calendar_date));
            let nights: Vec<_> = nights.into_iter().map(Sleep::from).collect();
            output::print(&args.output, &nights, &SLEEP)
        }
        Command::Hrv(args) => {
            let mut nights = client.hrv(args.dates.range_or_week()?)?;
            nights.sort_by(|a, b| a.calendar_date.cmp(&b.calendar_date));
            let nights: Vec<_> = nights.into_iter().map(Hrv::from).collect();
            output::print(&args.output, &nights, &HRV)
        }
    }
}

fn daily<T: Serialize>(
    client: &Client,
    args: &Args,
    row: fn(models::DailySummary) -> T,
    columns: &[Column<T>],
) -> Result<(), Error> {
    let mut days = client.daily_summaries(args.dates.range_or_week()?)?;
    days.sort_by(|a, b| a.calendar_date.cmp(&b.calendar_date));
    let rows: Vec<T> = days.into_iter().map(row).collect();
    output::print(&args.output, &rows, columns)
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
    Column::right("KM", |d| km(d.distance_m)),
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
    Column::right("KM", |d| km(d.distance_m)),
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

fn text(number: &Option<Number>) -> Option<String> {
    number.as_ref().map(Number::to_string)
}

fn km(meters: Option<f64>) -> Option<String> {
    meters.map(|meters| format!("{:.2}", meters / 1000.0))
}

/// 23:10 from 2026-12-12T23:10:00+01:00.
fn hour(time: &Option<String>) -> Option<String> {
    Some(time.as_ref()?.get(11..16)?.to_owned())
}
