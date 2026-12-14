//! `garmin store`: what `garmin sync` keeps.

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
    from: String,
    to: String,
    records: usize,
    synced_at: String,
}

const COLUMNS: [Column<Kind>; 5] = [
    Column::left("KIND", |k| Some(k.kind.clone())),
    Column::left("FROM", |k| Some(k.from.clone())),
    Column::left("TO", |k| Some(k.to.clone())),
    Column::right("RECORDS", |k| Some(k.records.to_string())),
    Column::left("SYNCED", |k| {
        k.synced_at.get(..16).map(|t| t.replace('T', " "))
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
                    from: covered.from.to_string(),
                    to: covered.to.to_string(),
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
