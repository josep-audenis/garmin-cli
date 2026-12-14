//! Where data commands read from: Garmin, or with `--offline`, the store that `garmin sync` keeps.

use std::{collections::HashMap, io};

use jiff::{ZonedDateTime, civil::Date};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{
    api::{
        ActivityFilter, Client,
        models::{Activity, SimpleActivityType},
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
        let main_sports = match filter.sport {
            Some(_) => main_sports(store)?,
            None => HashMap::new(),
        };
        let mut activities: Vec<Activity> = Vec::new();
        for (day, record) in store.records("activities")? {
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
        // Stable, so activities that start in the same second keep the order Garmin sent.
        activities.sort_by(|a, b| b.start_time_local.cmp(&a.start_time_local));
        if let Some(limit) = filter.limit {
            activities.truncate(limit);
        }
        Ok(activities)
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

/// Each sub-sport's main sport, by key.
fn main_sports(store: &Store) -> Result<HashMap<String, String>, Error> {
    let types = types(store)?;
    Ok(types
        .iter()
        .filter_map(|t| {
            let key = t.get("key")?.as_str()?;
            let parent = t.get("parent")?.as_str()?;
            Some((key.to_owned(), parent.to_owned()))
        })
        .collect())
}

fn types(store: &Store) -> Result<Vec<Value>, Error> {
    store.activity_types()?.ok_or(Error::NotSynced(
        "the store has no activity types. Run garmin sync",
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
    let Some(covered) = store.coverage()?.remove(kind) else {
        eprintln!("Nothing is stored for {kind}. Run garmin sync first.");
        return Ok(());
    };
    let Some((from, to)) = range else {
        return Ok(());
    };
    if from < covered.from {
        eprintln!(
            "The store has {kind} from {} on. garmin sync --since {from} fetches the days before.",
            covered.from
        );
    }
    if to.min(ZonedDateTime::now().date()) > covered.to {
        eprintln!(
            "The store has {kind} up to {}. garmin sync fetches the days after.",
            covered.to
        );
    }
    Ok(())
}
