//! `garmin store`: what `garmin sync` keeps.

use jiff::{Timestamp, tz::TimeZone};
use serde::Serialize;

use crate::{
    error::Error,
    output::{self, Column},
    store::Store,
    units::Units,
};

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    /// The days stored for each kind of data, and when they were synced
    Status(output::Args),
    /// Delete everything that sync stored. Fetching it again costs requests
    Clear,
}

#[derive(Serialize)]
struct Kind {
    kind: String,
    first_date: String,
    last_date: String,
    /// Can include records outside those days, left by an interrupted sync.
    records: usize,
    /// In UTC, with a `Z`.
    synced_at: String,
}

const COLUMNS: [Column<Kind>; 5] = [
    Column::left("KIND", |k| Some(k.kind.clone())),
    Column::left("FROM", |k| Some(k.first_date.clone())),
    Column::left("TO", |k| Some(k.last_date.clone())),
    Column::right("RECORDS", |k| Some(k.records.to_string())),
    // Local time, to the minute.
    Column::left("SYNCED", |k| {
        let time: Timestamp = k.synced_at.parse().ok()?;
        let local = time.to_zoned_datetime(TimeZone::system());
        Some(local.strftime("%Y-%m-%d %H:%M").to_string())
    }),
];

pub fn run(store: &Store, units: Units, command: &Command) -> Result<(), Error> {
    match command {
        Command::Status(output) => {
            eprintln!("Store: {}", store.dir().display());
            let mut kinds = Vec::new();
            for (kind, covered) in store.coverage()? {
                kinds.push(Kind {
                    records: store.records(&kind)?.len(),
                    kind,
                    first_date: covered.from.to_string(),
                    last_date: covered.to.to_string(),
                    synced_at: covered.synced_at.to_string(),
                });
            }
            output::print(output, units, &kinds, &COLUMNS)
        }
        Command::Clear => {
            if store.clear()? {
                eprintln!("Deleted {}.", store.dir().display());
            } else {
                eprintln!("There was no store.");
            }
            Ok(())
        }
    }
}
