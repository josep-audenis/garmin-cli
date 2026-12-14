//! The history that `garmin sync` keeps: Garmin's JSON, in one file per kind and month.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

use jiff::{Timestamp, ToSpan, civil::Date};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{api, error::Error};

/// One month of one kind: Garmin's records by calendar date.
type Month = BTreeMap<String, Vec<Value>>;

/// The days of one kind that sync has fetched, both included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Covered {
    pub from: Date,
    pub to: Date,
    pub synced_at: Timestamp,
}

/// How [`Covered`] is written in `sync.json`.
#[derive(Serialize, Deserialize)]
struct Saved {
    from: String,
    to: String,
    synced_at: String,
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub const fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// What has been fetched, by kind.
    pub fn coverage(&self) -> Result<BTreeMap<String, Covered>, Error> {
        let path = self.dir.join("sync.json");
        let Some(saved) = read::<BTreeMap<String, Saved>>(&path)? else {
            return Ok(BTreeMap::new());
        };
        let damaged = || Error::File {
            path: path.clone(),
            source: io::Error::new(io::ErrorKind::InvalidData, "a date cannot be read"),
        };
        saved
            .into_iter()
            .map(|(kind, saved)| {
                let covered = Covered {
                    from: saved.from.parse().map_err(|_| damaged())?,
                    to: saved.to.parse().map_err(|_| damaged())?,
                    synced_at: saved.synced_at.parse().map_err(|_| damaged())?,
                };
                Ok((kind, covered))
            })
            .collect()
    }

    /// Replaces what is stored for every day from `from` to `to` with `records`, which removes
    /// records that Garmin no longer sends, and adds those days to the coverage.
    pub fn save(
        &self,
        kind: &str,
        (from, to): (Date, Date),
        records: Vec<(Date, Value)>,
    ) -> Result<(), Error> {
        let mut by_month: BTreeMap<String, Vec<(Date, Value)>> = BTreeMap::new();
        for (date, record) in records {
            by_month
                .entry(month(date))
                .or_default()
                .push((date, record));
        }
        let (first, last) = (from.first_of_month(), to.first_of_month());
        for start in first.series(1.month()).take_while(|start| *start <= last) {
            let path = self.dir.join(kind).join(format!("{}.json", month(start)));
            let mut days: Month = read(&path)?.unwrap_or_default();
            // ISO dates sort as text.
            let (low, high) = (from.to_string(), to.to_string());
            days.retain(|day, _| *day < low || *day > high);
            for (date, record) in by_month.remove(&month(start)).unwrap_or_default() {
                days.entry(date.to_string()).or_default().push(record);
            }
            if days.is_empty() {
                remove(&path)?;
            } else {
                write(&path, &days)?;
            }
        }

        let mut coverage = self.coverage()?;
        let covered = match coverage.get(kind) {
            // Only touching or overlapping days make one interval. Otherwise claim the new days only.
            Some(old)
                if from <= old.to.tomorrow().unwrap_or(old.to)
                    && to >= old.from.yesterday().unwrap_or(old.from) =>
            {
                (old.from.min(from), old.to.max(to))
            }
            _ => (from, to),
        };
        coverage.insert(
            kind.to_owned(),
            Covered {
                from: covered.0,
                to: covered.1,
                synced_at: Timestamp::now(),
            },
        );
        let saved: BTreeMap<_, _> = coverage
            .into_iter()
            .map(|(kind, c)| {
                let saved = Saved {
                    from: c.from.to_string(),
                    to: c.to.to_string(),
                    synced_at: c.synced_at.to_string(),
                };
                (kind, saved)
            })
            .collect();
        write(&self.dir.join("sync.json"), &saved)
    }

    /// Every stored record of a kind, by date.
    pub fn records(&self, kind: &str) -> Result<Vec<(Date, Value)>, Error> {
        let dir = self.dir.join(kind);
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(source) => return Err(Error::File { path: dir, source }),
        };
        let mut paths = Vec::new();
        for entry in entries {
            let path = entry
                .map_err(|source| Error::File {
                    path: dir.clone(),
                    source,
                })?
                .path();
            if path.extension().is_some_and(|e| e == "json") {
                paths.push(path);
            }
        }
        paths.sort();
        let mut records = Vec::new();
        for path in paths {
            for (day, list) in read::<Month>(&path)?.unwrap_or_default() {
                let Ok(date) = day.parse() else { continue };
                records.extend(list.into_iter().map(|record| (date, record)));
            }
        }
        Ok(records)
    }

    /// Deletes the whole store. Returns whether there was one.
    pub fn clear(&self) -> Result<bool, Error> {
        match fs::remove_dir_all(&self.dir) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(source) => Err(Error::File {
                path: self.dir.clone(),
                source,
            }),
        }
    }
}

fn month(date: Date) -> String {
    format!("{:04}-{:02}", date.year(), date.month())
}

fn read<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Option<T>, Error> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| Error::File {
                path: path.to_owned(),
                source: e.into(),
            }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::File {
            path: path.to_owned(),
            source,
        }),
    }
}

fn write<T: Serialize>(path: &Path, value: &T) -> Result<(), Error> {
    let result = (|| {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        api::write_private(path, &serde_json::to_vec(value)?)
    })();
    result.map_err(|source| Error::File {
        path: path.to_owned(),
        source,
    })
}

fn remove(path: &Path) -> Result<(), Error> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(Error::File {
            path: path.to_owned(),
            source: e,
        }),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use serde_json::json;

    fn store(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("garmin-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Store::new(dir)
    }

    #[test]
    fn a_window_replaces_its_days_across_months() {
        let store = store("replace");
        let day = |m, d| date(2026, m, d);
        let records = vec![
            (day(1, 30), json!({"id": 1})),
            (day(2, 2), json!({"id": 2})),
            (day(2, 2), json!({"id": 3})),
        ];
        store
            .save("activities", (day(1, 1), day(2, 28)), records)
            .unwrap();

        // Fetched again: activity 1 is gone, 3 is edited.
        let again = vec![(day(2, 2), json!({"id": 3, "edited": true}))];
        store
            .save("activities", (day(1, 25), day(2, 5)), again)
            .unwrap();

        let ids: Vec<_> = store.records("activities").unwrap();
        assert_eq!(ids, vec![(day(2, 2), json!({"id": 3, "edited": true}))]);
        // An emptied month has no file.
        assert!(!store.dir().join("activities/2026-01.json").exists());

        let covered = store.coverage().unwrap()["activities"];
        assert_eq!((covered.from, covered.to), (day(1, 1), day(2, 28)));
        store.clear().unwrap();
    }

    #[test]
    fn coverage_joins_only_touching_days() {
        let store = store("coverage");
        let day = |m, d| date(2026, m, d);
        store
            .save("daily", (day(3, 1), day(3, 31)), vec![])
            .unwrap();
        store
            .save("daily", (day(2, 1), day(2, 28)), vec![])
            .unwrap();
        let c = store.coverage().unwrap()["daily"];
        assert_eq!((c.from, c.to), (day(2, 1), day(3, 31)));

        // A gap would claim days that were never fetched.
        store
            .save("daily", (day(5, 1), day(5, 31)), vec![])
            .unwrap();
        let c = store.coverage().unwrap()["daily"];
        assert_eq!((c.from, c.to), (day(5, 1), day(5, 31)));

        assert!(store.clear().unwrap());
        assert!(!store.clear().unwrap());
        assert!(store.coverage().unwrap().is_empty());
    }
}
