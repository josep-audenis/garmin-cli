//! Where data commands read from: Garmin, or with `--offline`, the store that `garmin sync` keeps.

use std::{collections::HashMap, io};

use jiff::{ZonedDateTime, civil::Date};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{
    api::{
        self, ActivityFilter, Client,
        models::{Activity, DailySummary, DailyWeight, Hrv, MaxMet, SimpleActivityType, Sleep},
    },
    error::Error,
    store::Store,
};

pub enum Source {
    Garmin(Client),
    Store(Store),
}

impl Source {
    /// Newest first. Offline, filtered here as Garmin would: a main sport includes its sub-sports.
    pub fn activities(&self, filter: &ActivityFilter) -> Result<Vec<Activity>, Error> {
        let store = match self {
            Source::Garmin(client) => return Ok(client.activities(filter)?),
            Source::Store(store) => store,
        };
        warn_missing(store, "activities", filter.range)?;
        let records = store.records("activities")?;
        // Without activities, nothing to filter, so no need for the types either.
        let main_sports = match filter.sport {
            Some(sport) if !records.is_empty() => main_sports(store, sport)?,
            _ => HashMap::new(),
        };
        let mut activities: Vec<Activity> = Vec::new();
        for (day, record) in records {
            if filter
                .range
                .is_some_and(|(from, to)| !(from..=to).contains(&day))
            {
                continue;
            }
            if let Some(sport) = filter.sport {
                let key = record
                    .pointer("/activityType/typeKey")
                    .and_then(Value::as_str);
                let main = key.and_then(|key| main_sports.get(key)).map(String::as_str);
                if key != Some(sport) && main != Some(sport) {
                    continue;
                }
            }
            if let Some(text) = filter.search
                && !mentions(&record, text)
            {
                continue;
            }
            activities.push(typed(store, "activities", record)?);
        }
        // Stable, so activities that start in the same second keep the order Garmin sent. Sync
        // keeps an activity without a local time under its GMT day, so sort it by that.
        let start = |a: &Activity| a.start_time_local.clone().or(a.start_time_gmt.clone());
        activities.sort_by_key(|a| std::cmp::Reverse(start(a)));
        if let Some(limit) = filter.limit {
            activities.truncate(limit);
        }
        Ok(activities)
    }

    pub fn daily_summaries(&self, range: (Date, Date)) -> Result<Vec<DailySummary>, Error> {
        match self {
            Source::Garmin(client) => Ok(client.daily_summaries(range)?),
            Source::Store(store) => days(store, "daily", range),
        }
    }

    pub fn sleep(&self, range: (Date, Date)) -> Result<Vec<Sleep>, Error> {
        match self {
            Source::Garmin(client) => Ok(client.sleep(range)?),
            Source::Store(store) => days(store, "sleep", range),
        }
    }

    pub fn hrv(&self, range: (Date, Date)) -> Result<Vec<Hrv>, Error> {
        match self {
            Source::Garmin(client) => Ok(client.hrv(range)?),
            Source::Store(store) => days(store, "hrv", range),
        }
    }

    pub fn weight(&self, range: (Date, Date)) -> Result<Vec<DailyWeight>, Error> {
        match self {
            Source::Garmin(client) => Ok(client.weight(range)?),
            Source::Store(store) => days(store, "weight", range),
        }
    }

    pub fn vo2max(&self, range: (Date, Date)) -> Result<Vec<MaxMet>, Error> {
        match self {
            Source::Garmin(client) => Ok(client.vo2max(range)?),
            Source::Store(store) => days(store, "vo2max", range),
        }
    }

    pub fn activity_types(&self) -> Result<Vec<SimpleActivityType>, Error> {
        match self {
            Source::Garmin(client) => Ok(client.activity_types()?),
            Source::Store(store) => types(store)?
                .into_iter()
                .map(|record| typed(store, "activity types", record))
                .collect(),
        }
    }
}

/// The records of `kind` stored for the days in `range`, oldest first.
fn days<T: DeserializeOwned>(
    store: &Store,
    kind: &str,
    range: (Date, Date),
) -> Result<Vec<T>, Error> {
    warn_missing(store, kind, Some(range))?;
    store
        .records(kind)?
        .into_iter()
        .filter(|(day, _)| (range.0..=range.1).contains(day))
        .map(|(_, record)| typed(store, kind, record))
        .collect()
}

/// Each sub-sport's main sport, by key. An error for a sport Garmin does not know, as online.
fn main_sports(store: &Store, sport: &str) -> Result<HashMap<String, String>, Error> {
    let types = types(store)?;
    if !types
        .iter()
        .any(|t| t.get("key").and_then(Value::as_str) == Some(sport))
    {
        return Err(api::Error::Sport(sport.to_owned()).into());
    }
    Ok(types
        .iter()
        .filter_map(|t| {
            let key = t.get("key")?.as_str()?;
            let parent = t.get("parent")?.as_str()?;
            Some((key.to_owned(), parent.to_owned()))
        })
        .collect())
}

/// Sync never saves an empty list.
fn types(store: &Store) -> Result<Vec<Value>, Error> {
    store.activity_types()?.ok_or(Error::NotSynced(
        "the store has no activity types. Run garmin sync first",
    ))
}

/// Whether the name or description has `text`, ignoring case. Garmin's own search may differ.
fn mentions(record: &Value, text: &str) -> bool {
    let text = text.to_lowercase();
    ["activityName", "description"].iter().any(|field| {
        record
            .get(field)
            .and_then(Value::as_str)
            .is_some_and(|value| value.to_lowercase().contains(&text))
    })
}

fn typed<T: DeserializeOwned>(store: &Store, kind: &str, record: Value) -> Result<T, Error> {
    serde_json::from_value(record).map_err(|e| Error::File {
        path: store.dir().to_owned(),
        source: io::Error::new(io::ErrorKind::InvalidData, format!("{kind}: {e}")),
    })
}

/// Says on stderr which of the days asked for the store does not have, and how to fetch them.
fn warn_missing(store: &Store, kind: &str, range: Option<(Date, Date)>) -> Result<(), Error> {
    let covered = store.coverage()?.remove(kind);
    // The store's names for kinds are short; these read as English.
    let kind = match kind {
        "daily" => "daily summaries",
        "hrv" => "HRV",
        "vo2max" => "VO2 max",
        kind => kind,
    };
    let Some(covered) = covered else {
        eprintln!("Nothing is stored for {kind}. Run garmin sync to fetch it.");
        return Ok(());
    };
    let today = ZonedDateTime::now().date();
    // Without dates, the newest are asked for, so only a stale store needs saying.
    let (from, to) = range.unwrap_or((covered.from, today));
    if from < covered.from {
        eprintln!(
            "The store has {kind} from {} on. garmin sync --since {from} fetches the days before.",
            covered.from
        );
    }
    if to.min(today) > covered.to {
        eprintln!(
            "The store has {kind} up to {}. garmin sync fetches the days after.",
            covered.to
        );
    }
    Ok(())
}
