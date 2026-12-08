//! Writes results to CSV and JSON files, one row at a time.
//!
//! CSV follows RFC 4180. `NULL` is an empty field and an empty string is `""`,
//! so they stay different. Binary data is written as `\x` and hexadecimal.

use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use ts_rs::TS;

use serde::{Deserialize, de::IgnoredAny};

use crate::{Column, Error, Result, TableQuery, Value};

/// File format of an export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ExportFormat {
    /// Comma separated values with a header row.
    Csv,
    /// An array with one object per row.
    Json,
}

/// What to export. Every row is written, not one page.
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ExportSource {
    /// The result of a statement that only reads. It is run again.
    Query {
        /// A single statement.
        sql: String,
    },
    /// A table or view with its filters and sorting.
    Table {
        /// What to read.
        query: TableQuery,
    },
}

/// An export being written. The destination only changes on
/// [`ExportFile::finish`], so a failed or cancelled export leaves it as it was.
pub struct ExportFile {
    writer: BufWriter<File>,
    format: ExportFormat,
    // Column names, ready to be JSON keys.
    keys: Vec<String>,
    rows: u64,
    path: PathBuf,
    partial: PathBuf,
    finished: bool,
}

impl ExportFile {
    /// Starts an export to `path`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if the file cannot be written.
    pub fn create(path: &Path, format: ExportFormat, columns: &[Column]) -> Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let mut partial = path.as_os_str().to_owned();
        partial.push(format!(
            ".{}-{}.part",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let partial = PathBuf::from(partial);
        let file = File::create_new(&partial).map_err(storage)?;
        let mut export = Self {
            writer: BufWriter::new(file),
            format,
            keys: Vec::new(),
            rows: 0,
            path: path.to_owned(),
            partial,
            finished: false,
        };
        export.header(columns).map_err(storage)?;
        Ok(export)
    }

    /// Writes one row, with a value for each column.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if the file cannot be written.
    pub fn row(&mut self, values: &[Value]) -> Result<()> {
        match self.format {
            ExportFormat::Csv => self.csv_row(values),
            ExportFormat::Json => self.json_row(values),
        }
        .map_err(storage)?;
        self.rows += 1;
        Ok(())
    }

    /// Completes the file, replaces the destination and returns the rows written.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if the file cannot be saved.
    pub fn finish(mut self) -> Result<u64> {
        if self.format == ExportFormat::Json {
            self.writer.write_all(b"\n]\n").map_err(storage)?;
        }
        self.writer.flush().map_err(storage)?;
        self.writer.get_ref().sync_all().map_err(storage)?;
        fs::rename(&self.partial, &self.path).map_err(storage)?;
        self.finished = true;
        Ok(self.rows)
    }

    fn header(&mut self, columns: &[Column]) -> io::Result<()> {
        match self.format {
            ExportFormat::Csv => {
                for (index, column) in columns.iter().enumerate() {
                    if index > 0 {
                        self.writer.write_all(b",")?;
                    }
                    csv_text(&mut self.writer, &column.name)?;
                }
                self.writer.write_all(b"\r\n")
            }
            ExportFormat::Json => {
                // Repeated names, as in joins, would lose values in an object.
                let mut used = HashSet::new();
                for column in columns {
                    let mut name = column.name.clone();
                    let mut number = 1;
                    while !used.insert(name.clone()) {
                        number += 1;
                        name = format!("{}_{number}", column.name);
                    }
                    self.keys.push(serde_json::to_string(&name)?);
                }
                self.writer.write_all(b"[")
            }
        }
    }

    fn csv_row(&mut self, values: &[Value]) -> io::Result<()> {
        let out = &mut self.writer;
        for (index, value) in values.iter().enumerate() {
            if index > 0 {
                out.write_all(b",")?;
            }
            match value {
                Value::Null => {}
                Value::Bool(flag) => write!(out, "{flag}")?,
                Value::Int(number) => write!(out, "{number}")?,
                Value::Float(number) => write!(out, "{number}")?,
                Value::Bytes(bytes) => hex(out, bytes)?,
                Value::Decimal(text)
                | Value::Text(text)
                | Value::Json(text)
                | Value::Temporal(text)
                | Value::Other(text) => csv_text(out, text)?,
            }
        }
        out.write_all(b"\r\n")
    }

    fn json_row(&mut self, values: &[Value]) -> io::Result<()> {
        let out = &mut self.writer;
        out.write_all(if self.rows == 0 { b"\n{" } else { b",\n{" })?;
        for (index, (key, value)) in self.keys.iter().zip(values).enumerate() {
            if index > 0 {
                out.write_all(b",")?;
            }
            write!(out, "{key}:")?;
            match value {
                Value::Null => out.write_all(b"null")?,
                Value::Bool(flag) => write!(out, "{flag}")?,
                Value::Int(number) => write!(out, "{number}")?,
                Value::Float(number) if number.is_finite() => {
                    serde_json::to_writer(&mut *out, number)?;
                }
                // JSON has no NaN or infinity.
                Value::Float(number) => write!(out, "\"{number}\"")?,
                Value::Bytes(bytes) => {
                    out.write_all(b"\"\\")?;
                    hex(out, bytes)?;
                    out.write_all(b"\"")?;
                }
                // Copied as it is, which keeps the precision of its numbers.
                Value::Json(text) if serde_json::from_str::<IgnoredAny>(text).is_ok() => {
                    out.write_all(text.as_bytes())?;
                }
                // Decimals stay text so no reader rounds them.
                Value::Decimal(text)
                | Value::Text(text)
                | Value::Json(text)
                | Value::Temporal(text)
                | Value::Other(text) => serde_json::to_writer(&mut *out, text)?,
            }
        }
        out.write_all(b"}")
    }
}

impl Drop for ExportFile {
    fn drop(&mut self) {
        if !self.finished {
            // Best effort: there is no one to report to.
            let _ = fs::remove_file(&self.partial);
        }
    }
}

fn csv_text(out: &mut impl Write, text: &str) -> io::Result<()> {
    if text.is_empty() || text.contains([',', '"', '\r', '\n']) {
        write!(out, "\"{}\"", text.replace('"', "\"\""))
    } else {
        out.write_all(text.as_bytes())
    }
}

fn hex(out: &mut impl Write, bytes: &[u8]) -> io::Result<()> {
    out.write_all(b"\\x")?;
    bytes.iter().try_for_each(|byte| write!(out, "{byte:02x}"))
}

fn storage(error: io::Error) -> Error {
    Error::Storage {
        message: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{ExportFile, ExportFormat};
    use crate::{Column, Value};

    fn columns(names: &[&str]) -> Vec<Column> {
        names
            .iter()
            .map(|name| Column {
                name: (*name).into(),
                type_name: String::new(),
            })
            .collect()
    }

    fn export(format: ExportFormat, names: &[&str], rows: &[Vec<Value>]) -> String {
        let path = std::env::temp_dir().join(format!(
            "dbee-export-{}-{format:?}-{}",
            std::process::id(),
            names.len()
        ));
        let mut file = ExportFile::create(&path, format, &columns(names)).unwrap();
        for row in rows {
            file.row(row).unwrap();
        }
        assert_eq!(file.finish().unwrap(), rows.len() as u64);
        let written = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        written
    }

    fn row() -> Vec<Value> {
        vec![
            Value::Null,
            Value::Text(String::new()),
            Value::Text("a,\"b\"\r\nñ".into()),
            Value::Bytes(vec![0, 255]),
            Value::Int(i64::MIN),
            Value::Float(f64::NAN),
            Value::Decimal("1.10".into()),
            Value::Json(r#"{"n":12345678901234567890}"#.into()),
        ]
    }

    const NAMES: [&str; 8] = ["a", "a", "a_2", "b,c", "d", "e", "f", "g"];

    #[test]
    fn csv_keeps_null_empty_and_special_characters_apart() {
        assert_eq!(
            export(ExportFormat::Csv, &NAMES, &[row()]),
            "a,a,a_2,\"b,c\",d,e,f,g\r\n\
             ,\"\",\"a,\"\"b\"\"\r\nñ\",\\x00ff,-9223372036854775808,NaN,1.10,\
             \"{\"\"n\"\":12345678901234567890}\"\r\n"
        );
    }

    #[test]
    fn json_is_valid_and_keeps_every_value() {
        let written = export(ExportFormat::Json, &NAMES, &[row()]);
        assert_eq!(
            written,
            "[\n{\"a\":null,\"a_2\":\"\",\"a_2_2\":\"a,\\\"b\\\"\\r\\nñ\",\"b,c\":\"\\\\x00ff\",\
             \"d\":-9223372036854775808,\"e\":\"NaN\",\"f\":\"1.10\",\
             \"g\":{\"n\":12345678901234567890}}\n]\n"
        );
        serde_json::from_str::<serde_json::Value>(&written).unwrap();
        assert_eq!(export(ExportFormat::Json, &["x"], &[]), "[\n]\n");
    }

    #[test]
    fn an_unfinished_export_leaves_the_destination_alone() {
        let directory = std::env::temp_dir().join(format!("dbee-partial-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("out.csv");
        std::fs::write(&path, "previous").unwrap();
        let mut file = ExportFile::create(&path, ExportFormat::Csv, &columns(&["a"])).unwrap();
        file.row(&[Value::Int(1)]).unwrap();
        drop(file);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "previous");
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
