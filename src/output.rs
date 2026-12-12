use std::io::{self, IsTerminal, Write};

use serde::Serialize;

use crate::error::Error;

#[derive(Debug, clap::Args)]
#[group(id = "format", multiple = false)]
pub struct Args {
    /// Print JSON, with every field and metric units
    #[arg(long)]
    json: bool,
    /// Print CSV, with every field and metric units
    #[arg(long)]
    csv: bool,
    /// Print tab-separated columns without a header. The default when piped
    #[arg(long)]
    plain: bool,
}

#[derive(Clone, Copy)]
enum Format {
    Table,
    Plain,
    Csv,
    Json,
}

/// A column of the table and plain formats. Put free text last: it is not padded, so its display
/// width does not matter.
pub struct Column<T> {
    pub header: &'static str,
    pub align_right: bool,
    pub cell: fn(&T) -> Option<String>,
}

/// JSON and CSV print the fields of `T`, which are a public contract. The others print `columns`.
pub fn print<T: Serialize>(args: &Args, rows: &[T], columns: &[Column<T>]) -> Result<(), Error> {
    let mut out = io::stdout().lock();
    let format = match args {
        Args { json: true, .. } => Format::Json,
        Args { csv: true, .. } => Format::Csv,
        Args { plain: true, .. } => Format::Plain,
        _ if out.is_terminal() => Format::Table,
        _ => Format::Plain,
    };
    if rows.is_empty() {
        eprintln!("No data.");
    }
    out.write_all(&render(format, rows, columns)?)?;
    Ok(out.flush()?)
}

fn render<T: Serialize>(
    format: Format,
    rows: &[T],
    columns: &[Column<T>],
) -> Result<Vec<u8>, io::Error> {
    match format {
        Format::Json => {
            let mut out = serde_json::to_vec_pretty(rows)?;
            out.push(b'\n');
            Ok(out)
        }
        Format::Csv => {
            let mut out = csv::Writer::from_writer(Vec::new());
            for row in rows {
                out.serialize(row)?;
            }
            out.into_inner().map_err(|e| e.into_error())
        }
        Format::Plain => Ok(lines(cells(rows, columns, ""), |row| row.join("\t"))),
        Format::Table if rows.is_empty() => Ok(Vec::new()),
        Format::Table => {
            let mut table = vec![columns.iter().map(|c| c.header.to_owned()).collect()];
            table.extend(cells(rows, columns, "-"));
            let width = |i: usize| {
                table
                    .iter()
                    .map(move |row: &Vec<String>| row[i].chars().count())
            };
            let widths: Vec<usize> = (0..columns.len())
                .map(|i| width(i).max().unwrap_or(0))
                .collect();
            Ok(lines(table, |row| {
                let padded = row.iter().zip(columns).zip(&widths);
                let padded = padded.map(|((cell, column), &width)| {
                    if column.align_right {
                        format!("{cell:>width$}")
                    } else {
                        format!("{cell:<width$}")
                    }
                });
                padded.collect::<Vec<_>>().join("  ").trim_end().to_owned()
            }))
        }
    }
}

/// Without control characters, which could break the columns or the terminal.
fn cells<T>(rows: &[T], columns: &[Column<T>], missing: &str) -> Vec<Vec<String>> {
    let cell = |row: &T, column: &Column<T>| match (column.cell)(row) {
        Some(text) => text.replace(|c: char| c.is_control(), " "),
        None => missing.to_owned(),
    };
    rows.iter()
        .map(|row| columns.iter().map(|column| cell(row, column)).collect())
        .collect()
}

fn lines(rows: Vec<Vec<String>>, line: impl Fn(&[String]) -> String) -> Vec<u8> {
    let text: String = rows.iter().map(|row| line(row) + "\n").collect();
    text.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Serialize)]
    struct Row {
        distance_m: Option<f64>,
        name: &'static str,
    }

    const COLUMNS: [Column<Row>; 2] = [
        Column {
            header: "KM",
            align_right: true,
            cell: |row| row.distance_m.map(|m| format!("{:.1}", m / 1000.0)),
        },
        Column {
            header: "NAME",
            align_right: false,
            cell: |row| Some(row.name.into()),
        },
    ];

    fn text(format: Format, rows: &[Row]) -> String {
        String::from_utf8(render(format, rows, &COLUMNS).unwrap()).unwrap()
    }

    #[test]
    fn each_format() {
        let rows = [
            Row {
                distance_m: Some(10500.0),
                name: "Run, \"easy\"",
            },
            Row {
                distance_m: None,
                name: "a\tb\x1b[31m",
            },
        ];
        assert_eq!(
            text(Format::Table, &rows),
            "  KM  NAME\n10.5  Run, \"easy\"\n   -  a b [31m\n"
        );
        assert_eq!(
            text(Format::Plain, &rows),
            "10.5\tRun, \"easy\"\n\ta b [31m\n"
        );
        assert_eq!(
            text(Format::Csv, &rows),
            "distance_m,name\n10500.0,\"Run, \"\"easy\"\"\"\n,a\tb\x1b[31m\n"
        );
        let json: serde_json::Value = serde_json::from_str(&text(Format::Json, &rows)).unwrap();
        assert_eq!(json[0]["distance_m"], 10500.0);
        assert!(json[1]["distance_m"].is_null());
    }

    #[test]
    fn no_rows() {
        for format in [Format::Table, Format::Plain, Format::Csv] {
            assert_eq!(text(format, &[]), "");
        }
        assert_eq!(text(Format::Json, &[]), "[]\n");
    }
}
