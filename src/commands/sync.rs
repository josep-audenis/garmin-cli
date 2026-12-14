//! `garmin sync`: keeps Garmin's data in the store, fetching only what is missing.

use std::{collections::HashSet, time::Duration};

use jiff::{
    ToSpan, ZonedDateTime,
    civil::{Date, date},
};
use serde_json::Value;

use crate::{
    api::{self, ActivityFilter, Client},
    error::Error,
    store::{Covered, Store},
};

/// Days fetched again on every sync, because devices sync late and people edit activities.
const REFETCH_DAYS: i32 = 7;

/// Earlier than any Garmin data. A typo such as 1026 would otherwise spend the day's requests.
const EARLIEST: Date = date(2000, 1, 1);

#[derive(Debug, clap::Args)]
pub struct Args {
    /// Fetch back to this day, as YYYY-MM-DD, from 2000 on. The default is 365 days ago
    #[arg(long, value_name = "DATE")]
    since: Option<Date>,
}

/// Garmin's records, each with the day it belongs to.
type Records = Vec<(Date, Value)>;

/// One kind of data, and how to fetch a window of it.
struct Kind {
    name: &'static str,
    /// Days in one window. Each window is saved before the next is fetched.
    days: i32,
    fetch: fn(&Client, Date, Date) -> Result<Records, Error>,
}

/// In the order they are fetched: cheapest first, so that a rate limit while backfilling sleep,
/// which takes a request per 31 days, leaves the others complete. Windows match each endpoint's
/// days per request, so that every request is saved before the next, except activities, which come
/// in pages.
const KINDS: [Kind; 6] = [
    Kind {
        name: "activities",
        days: 365,
        fetch: activities,
    },
    Kind {
        name: "daily",
        days: api::SUMMARY_DAYS,
        fetch: |client, from, to| {
            let records = client.daily_summaries_json((from, to))?;
            Ok(dated("daily", records, &[&["calendarDate"]], (from, to)))
        },
    },
    Kind {
        name: "weight",
        days: api::WEIGHT_DAYS,
        fetch: |client, from, to| {
            let records = client.weight_json((from, to))?;
            Ok(dated("weight", records, &[&["summaryDate"]], (from, to)))
        },
    },
    Kind {
        name: "vo2max",
        days: api::VO2MAX_DAYS,
        fetch: |client, from, to| {
            let records = client.vo2max_json((from, to))?;
            let paths: &[&[&str]] = &[&["generic", "calendarDate"], &["cycling", "calendarDate"]];
            Ok(dated("vo2max", records, paths, (from, to)))
        },
    },
    Kind {
        name: "hrv",
        days: api::HRV_DAYS,
        fetch: |client, from, to| {
            let records = client.hrv_json((from, to))?;
            Ok(dated("hrv", records, &[&["calendarDate"]], (from, to)))
        },
    },
    Kind {
        name: "sleep",
        days: api::SLEEP_DAYS,
        fetch: |client, from, to| {
            let records = client.sleep_json((from, to))?;
            Ok(dated("sleep", records, &[&["calendarDate"]], (from, to)))
        },
    },
];

pub fn run(client: &Client, store: &Store, args: &Args) -> Result<(), Error> {
    let today = ZonedDateTime::now().date();
    let since = args
        .since
        .unwrap_or_else(|| today.saturating_sub(364.days()));
    if since < EARLIEST {
        return Err(Error::Dates("--since must be in 2000 or later"));
    }
    let _lock = store.lock()?;
    let coverage = store.coverage()?;
    let mut skipped = 0;
    let mut types_seen = HashSet::new();
    for kind in &KINDS {
        let windows = plan(coverage.get(kind.name), since, today, kind.days);
        if windows.len() > 20 {
            eprintln!(
                "{}: this takes {} requests or more.",
                kind.name,
                windows.len()
            );
        }
        let mut stored = 0;
        let mut failed = None;
        for window in windows {
            let records = match (kind.fetch)(client, window.0, window.1) {
                Ok(records) => records,
                Err(e) => {
                    failed = Some(e);
                    break;
                }
            };
            stored += records.len();
            if kind.name == "activities" {
                types_seen.extend(records.iter().filter_map(|(_, activity)| {
                    let key = activity.pointer("/activityType/typeKey")?.as_str()?;
                    Some(key.to_owned())
                }));
            }
            store.save(kind.name, window, records).inspect_err(|_| {
                eprintln!("If a store file is damaged, garmin store clear deletes the store.");
            })?;
        }
        if let Some(e) = failed {
            eprintln!(
                "Stopped while fetching {}. What was fetched before is kept.",
                kind.name
            );
            // A kind that Garmin refuses for this account must not keep the others from syncing.
            if !only_this_kind(&e) {
                if matches!(e, Error::Api(api::Error::RateLimited { .. })) {
                    eprintln!("Run garmin sync again later to continue.");
                }
                return Err(e);
            }
            eprintln!("{}: {e}", kind.name);
            skipped += 1;
        }
        match store.coverage()?.get(kind.name) {
            Some(c) => eprintln!("{}: {} to {}, {stored} fetched", kind.name, c.from, c.to),
            None => eprintln!("{}: nothing to fetch", kind.name),
        }
    }
    if let Err(e) = activity_types(client, store, &types_seen) {
        if !only_this_kind(&e) {
            if matches!(e, Error::Api(api::Error::RateLimited { .. })) {
                eprintln!("Run garmin sync again later to fetch the activity types.");
            }
            return Err(e);
        }
        eprintln!("activity types: {e}");
        skipped += 1;
    }
    match skipped {
        0 => Ok(()),
        n => Err(Error::Problems(n)),
    }
}

/// Offline, `--sport` needs each type's main sport. One request on the first sync, and again only
/// when an activity has a type the stored list does not know, at most once a day, in case Garmin's
/// list never has it.
fn activity_types(client: &Client, store: &Store, seen: &HashSet<String>) -> Result<(), Error> {
    if let Some(types) = store.activity_types()?
        && !types.is_empty()
    {
        let known: HashSet<&str> = types
            .iter()
            .filter_map(|t| t.get("key")?.as_str())
            .collect();
        if seen.iter().all(|key| known.contains(key.as_str()))
            || store.activity_types_age()? < Duration::from_secs(24 * 60 * 60)
        {
            return Ok(());
        }
    }
    let types = client.activity_types_json()?;
    if types.is_empty() {
        // Saving it would make every sub-sport look unknown offline.
        return Err(Error::NotSynced("Garmin sent no activity types"));
    }
    store.save_activity_types(&types)?;
    eprintln!("activity types: fetched");
    Ok(())
}

/// Errors that say Garmin will not answer this kind, rather than that it will not answer at all.
fn only_this_kind(error: &Error) -> bool {
    matches!(
        error,
        Error::Api(
            api::Error::Status {
                status: 400..=499,
                ..
            } | api::Error::Unexpected { .. }
        )
    )
}

/// The windows to fetch, in an order that keeps the stored days one interval: forward from the
/// newest stored days, fetching the last few again, then back from the oldest to `since`.
fn plan(covered: Option<&Covered>, since: Date, today: Date, days: i32) -> Vec<(Date, Date)> {
    let Some(covered) = covered else {
        return backward(since, today, days);
    };
    // A clock that was ahead may have stored days that had not happened yet.
    let start = covered
        .to
        .min(today)
        .saturating_sub((REFETCH_DAYS - 1).days())
        .max(covered.from);
    let mut windows = forward(start, today, days);
    if let Some(before) = covered
        .from
        .yesterday()
        .ok()
        .filter(|_| since < covered.from)
    {
        windows.extend(backward(since, before, days));
    }
    windows
}

/// Oldest window first.
fn forward(from: Date, to: Date, days: i32) -> Vec<(Date, Date)> {
    let starts = from.series(days.days()).take_while(|start| *start <= to);
    starts
        .map(|start| (start, start.saturating_add((days - 1).days()).min(to)))
        .collect()
}

/// Newest window first.
fn backward(from: Date, to: Date, days: i32) -> Vec<(Date, Date)> {
    let mut windows = Vec::new();
    let mut end = to;
    while end >= from {
        let start = end.saturating_sub((days - 1).days()).max(from);
        windows.push((start, end));
        match start.yesterday() {
            Ok(day) => end = day,
            Err(_) => break,
        }
    }
    windows
}

/// Files each record under the latest date found at `paths`, keeping the window's days. The
/// latest, because an older date in a record is a value carried forward, and whichever window
/// asked for the record's own day is the one that gets it.
fn dated(kind: &str, records: Vec<Value>, paths: &[&[&str]], (from, to): (Date, Date)) -> Records {
    let date = |record: &Value| {
        paths
            .iter()
            .filter_map(|path| {
                let field = path.iter().try_fold(record, |value, key| value.get(key))?;
                field.as_str()?.get(..10)?.parse::<Date>().ok()
            })
            .max()
    };
    let mut undated = 0;
    let mut kept = Vec::new();
    for record in records {
        match date(&record) {
            Some(day) if (from..=to).contains(&day) => kept.push((day, record)),
            Some(_) => {}
            None => undated += 1,
        }
    }
    if undated > 0 {
        eprintln!("Left out {undated} {kind} records without a date.");
    }
    kept
}

fn activities(client: &Client, from: Date, to: Date) -> Result<Records, Error> {
    // Garmin may filter on GMT dates, which differ from local ones by less than a day. A day more
    // on each side finds every activity of the window; the others are left out below.
    let filter = ActivityFilter {
        range: Some((
            from.yesterday().unwrap_or(from),
            to.tomorrow().unwrap_or(to),
        )),
        ..ActivityFilter::default()
    };
    let activities = client.activities_json(&filter)?;
    Ok(window(activities, from, to))
}

/// Files each activity under the day it started, in its local time, as the training commands
/// count it, or in GMT without a local time. Keeps the days from `from` to `to`, once each.
fn window(activities: Vec<Value>, from: Date, to: Date) -> Records {
    let day = |activity: &Value, field: &str| -> Option<Date> {
        activity.get(field)?.as_str()?.get(..10)?.parse().ok()
    };
    // Pages can shift if an activity is added or deleted between two requests.
    let mut seen = HashSet::new();
    let mut undated = 0;
    let mut records = Vec::new();
    for activity in activities {
        if let Some(id) = activity.get("activityId")
            && !seen.insert(id.to_string())
        {
            continue;
        }
        match day(&activity, "startTimeLocal").or_else(|| day(&activity, "startTimeGMT")) {
            Some(day) if (from..=to).contains(&day) => records.push((day, activity)),
            Some(_) => {}
            None => undated += 1,
        }
    }
    if undated > 0 {
        eprintln!("Left out {undated} activities without a start time.");
    }
    records
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::{Timestamp, civil::date};

    fn covered(from: Date, to: Date) -> Covered {
        Covered {
            from,
            to,
            synced_at: Timestamp::UNIX_EPOCH,
        }
    }

    #[test]
    fn the_first_sync_goes_back_from_today() {
        let day = |m, d| date(2026, m, d);
        assert_eq!(
            plan(None, day(1, 1), day(12, 14), 200),
            vec![(day(5, 29), day(12, 14)), (day(1, 1), day(5, 28))]
        );
    }

    #[test]
    fn a_later_sync_fetches_the_last_week_again_then_older_days() {
        let day = |m, d| date(2026, m, d);
        let stored = covered(day(6, 1), day(12, 10));
        assert_eq!(
            plan(Some(&stored), day(5, 1), day(12, 14), 365),
            vec![(day(12, 4), day(12, 14)), (day(5, 1), day(5, 31))]
        );
        // Nothing older is wanted.
        assert_eq!(
            plan(Some(&stored), day(7, 1), day(12, 14), 365),
            vec![(day(12, 4), day(12, 14))]
        );
        // Fewer stored days than the refetch.
        let short = covered(day(12, 13), day(12, 13));
        assert_eq!(
            plan(Some(&short), day(12, 13), day(12, 14), 365),
            vec![(day(12, 13), day(12, 14))]
        );
    }

    #[test]
    fn days_stored_in_the_future_do_not_stop_syncing() {
        let day = |m, d| date(2026, m, d);
        let ahead = covered(day(6, 1), date(2027, 1, 30));
        assert_eq!(
            plan(Some(&ahead), day(6, 1), day(12, 14), 365),
            vec![(day(12, 8), day(12, 14))]
        );
    }

    #[test]
    fn records_are_dated_by_the_latest_date_in_them() {
        let day = |d| date(2026, 3, d);
        let records = vec![
            serde_json::json!({"generic": {"calendarDate": "2026-03-02"}}),
            serde_json::json!({"generic": null, "cycling": {"calendarDate": "2026-03-03"}}),
            serde_json::json!({"cycling": {"calendarDate": "2026-04-01"}}),
            serde_json::json!({"other": 1}),
            // Running carried forward from February, cycling from today.
            serde_json::json!({
                "generic": {"calendarDate": "2026-02-26"},
                "cycling": {"calendarDate": "2026-03-04"}
            }),
        ];
        let paths: &[&[&str]] = &[&["generic", "calendarDate"], &["cycling", "calendarDate"]];
        let days: Vec<_> = dated("vo2max", records, paths, (day(1), day(31)))
            .into_iter()
            .map(|(day, _)| day)
            .collect();
        assert_eq!(days, [day(2), day(3), day(4)]);
    }

    #[test]
    fn a_window_keeps_its_own_days_once() {
        let day = |d| date(2026, 3, d);
        let activities = vec![
            serde_json::json!({"activityId": 1, "startTimeLocal": "2026-03-05 23:30:00"}),
            serde_json::json!({"activityId": 2, "startTimeLocal": "2026-03-06 07:00:00"}),
            serde_json::json!({"activityId": 2, "startTimeLocal": "2026-03-06 07:00:00"}),
            serde_json::json!({"activityId": 3, "startTimeGMT": "2026-03-10 06:00:00"}),
            serde_json::json!({"activityId": 4, "startTimeLocal": "2026-03-11 00:10:00"}),
            serde_json::json!({"activityId": 5}),
        ];
        let ids: Vec<_> = window(activities, day(6), day(10))
            .into_iter()
            .map(|(day, a)| (day, a["activityId"].clone()))
            .collect();
        assert_eq!(ids, [(day(6), 2.into()), (day(10), 3.into())]);
    }
}
