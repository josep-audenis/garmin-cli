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
    header: &'static str,
    align_right: bool,
    cell: fn(&T) -> Option<String>,
}

impl<T> Column<T> {
    pub const fn left(header: &'static str, cell: fn(&T) -> Option<String>) -> Self {
        Self {
            header,
            align_right: false,
            cell,
        }
    }

    pub const fn right(header: &'static str, cell: fn(&T) -> Option<String>) -> Self {
        Self {
            header,
            align_right: true,
            cell,
        }
    }
}

impl Args {
    fn format(&self) -> Format {
        match self {
            Self { json: true, .. } => Format::Json,
            Self { csv: true, .. } => Format::Csv,
            Self { plain: true, .. } => Format::Plain,
            _ if io::stdout().is_terminal() => Format::Table,
            _ => Format::Plain,
        }
    }
}

/// JSON and CSV print the fields of `T`, which are a public contract. The others print `columns`.
pub fn print<T: Serialize>(args: &Args, rows: &[T], columns: &[Column<T>]) -> Result<(), Error> {
    if rows.is_empty() {
        eprintln!("No data.");
    }
    write(&render(args.format(), rows, columns)?)
}

/// Like [`print`], but JSON is an object, and the table and plain formats have a line per column.
pub fn print_one<T: Serialize>(args: &Args, row: &T, columns: &[Column<T>]) -> Result<(), Error> {
    write(&render_one(args.format(), row, columns)?)
}

fn write(bytes: &[u8]) -> Result<(), Error> {
    let mut out = io::stdout().lock();
    out.write_all(bytes)?;
    Ok(out.flush()?)
}

fn render_one<T: Serialize>(
    format: Format,
    row: &T,
    columns: &[Column<T>],
) -> Result<Vec<u8>, io::Error> {
    let rows = std::slice::from_ref(row);
    let headers = columns.iter().map(|column| column.header);
    let pairs = headers.zip(cells(rows, columns, "").into_iter().flatten());
    let text: String = match format {
        Format::Json => serde_json::to_string_pretty(row)? + "\n",
        Format::Csv => return render(format, rows, columns),
        Format::Plain => pairs
            .map(|(header, cell)| format!("{header}\t{cell}\n"))
            .collect(),
        Format::Table => {
            let width = columns.iter().map(|c| c.header.len()).max().unwrap_or(0);
            pairs
                .filter(|(_, cell)| !cell.is_empty())
                .map(|(header, cell)| format!("{header:<width$}  {cell}\n"))
                .collect()
        }
    };
    Ok(text.into_bytes())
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

/// Hours, minutes and seconds, as in 1:02:03.
pub fn clock(seconds: f64) -> String {
    let seconds = seconds.round() as u64;
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    format!("{hours}:{minutes:02}:{:02}", seconds % 60)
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
    fn one_row() {
        let row = Row {
            distance_m: None,
            name: "a\tb",
        };
        let text = |format| String::from_utf8(render_one(format, &row, &COLUMNS).unwrap()).unwrap();
        assert_eq!(text(Format::Table), "NAME  a b\n");
        assert_eq!(text(Format::Plain), "KM\t\nNAME\ta b\n");
        assert_eq!(text(Format::Csv), "distance_m,name\n,a\tb\n");
        assert_eq!(
            text(Format::Json),
            "{\n  \"distance_m\": null,\n  \"name\": \"a\\tb\"\n}\n"
        );
    }

    #[test]
    fn no_rows() {
        for format in [Format::Table, Format::Plain, Format::Csv] {
            assert_eq!(text(format, &[]), "");
        }
        assert_eq!(text(Format::Json, &[]), "[]\n");
    }

    #[test]
    fn durations_round_to_seconds() {
        assert_eq!(clock(59.6), "0:01:00");
        assert_eq!(clock(3723.0), "1:02:03");
        assert_eq!(clock(90000.0), "25:00:00");
    }
}
