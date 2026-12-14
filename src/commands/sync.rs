//! `garmin sync`: keeps Garmin's data in the store, fetching only what is missing.

use jiff::{ToSpan, ZonedDateTime, civil::Date};
use serde_json::Value;

use crate::{
    api::{ActivityFilter, Client},
    error::Error,
    store::{Covered, Store},
};

/// Days fetched again on every sync, because devices sync late and people edit activities.
const REFETCH_DAYS: i32 = 7;

#[derive(Debug, clap::Args)]
pub struct Args {
    /// First day to keep, as YYYY-MM-DD. The default is 365 days ago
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

const KINDS: [Kind; 1] = [Kind {
    name: "activities",
    days: 365,
    fetch: activities,
}];

pub fn run(client: &Client, store: &Store, args: &Args) -> Result<(), Error> {
    let today = ZonedDateTime::now().date();
    let since = args
        .since
        .unwrap_or_else(|| today.saturating_sub(364.days()));
    let coverage = store.coverage()?;
    for kind in &KINDS {
        let windows = plan(coverage.get(kind.name), since, today, kind.days);
        let mut stored = 0;
        for window in windows {
            let records = (kind.fetch)(client, window.0, window.1).inspect_err(|_| {
                eprintln!(
                    "Stopped while fetching {}. Run garmin sync again to continue.",
                    kind.name
                );
            })?;
            stored += records.len();
            store.save(kind.name, window, records)?;
        }
        match store.coverage()?.get(kind.name) {
            Some(c) => eprintln!("{}: {} to {}, {stored} fetched", kind.name, c.from, c.to),
            None => eprintln!("{}: nothing to fetch", kind.name),
        }
    }
    Ok(())
}

/// The windows to fetch, in an order that keeps the stored days one interval: forward from the
/// newest stored days, fetching the last few again, then back from the oldest to `since`.
fn plan(covered: Option<&Covered>, since: Date, today: Date, days: i32) -> Vec<(Date, Date)> {
    let Some(covered) = covered else {
        return backward(since, today, days);
    };
    let start = covered
        .to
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

fn activities(client: &Client, from: Date, to: Date) -> Result<Records, Error> {
    let filter = ActivityFilter {
        range: Some((from, to)),
        ..ActivityFilter::default()
    };
    let activities = client.activities_json(&filter)?;
    // Filed under the day it started, in its local time, as the training commands count it.
    Ok(activities
        .into_iter()
        .filter_map(|activity| {
            let start = activity
                .get("startTimeLocal")?
                .as_str()?
                .get(..10)?
                .parse()
                .ok()?;
            Some((start, activity))
        })
        .collect())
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
}
