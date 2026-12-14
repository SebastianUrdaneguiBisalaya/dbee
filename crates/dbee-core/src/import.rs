//! Reads CSV files into the rows of a table, one at a time.
//!
//! The reading matches [`ExportFile`](crate::ExportFile): an empty field is
//! `NULL`, `""` is an empty string and `\x` with hexadecimal is binary data.

use std::{
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
};
use ts_rs::TS;

use serde::{Deserialize, Serialize};

use crate::{Error, Result, SqlDialect, TableRef, TableStructure, Value};

// A quote that is never closed would otherwise load the rest of the file.
const MAX_RECORD: usize = 16 * 1024 * 1024;

/// Where the fields of a CSV file go.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CsvImport {
    /// Table receiving the rows.
    pub table: TableRef,
    /// For each field of the file, in order, its column or `None` to skip it.
    pub columns: Vec<Option<String>>,
    /// Whether the first record holds names and is not imported.
    pub header: bool,
}

/// Reads the first records of a file, so its fields can be mapped.
///
/// # Errors
///
/// Returns [`Error::Storage`] if the file cannot be read and
/// [`Error::ImportRow`] if it is not valid CSV.
pub fn read_csv_sample(path: &Path, limit: usize) -> Result<Vec<Vec<Option<String>>>> {
    let mut reader = Reader::open(path)?;
    let mut records = Vec::new();
    while records.len() < limit.min(100) {
        match reader.record()? {
            Some((_, record)) => records.push(record),
            None => break,
        }
    }
    Ok(records)
}

/// The rows of an import, ready to be inserted.
pub struct ImportRows {
    /// Parameterized insert of one row.
    pub sql: String,
    reader: Reader,
    width: usize,
    // For each parameter, the field it takes and whether it is binary.
    fields: Vec<(usize, bool)>,
}

impl ImportRows {
    /// Opens the file and checks the mapping against the table.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if no column is mapped, one is unknown or
    /// repeated, and the errors of [`read_csv_sample`].
    pub fn open(
        import: &CsvImport,
        path: &Path,
        structure: &TableStructure,
        dialect: SqlDialect,
    ) -> Result<Self> {
        let mut names = Vec::new();
        let mut fields = Vec::new();
        for (index, name) in import.columns.iter().enumerate() {
            let Some(name) = name else { continue };
            let column = structure
                .columns
                .iter()
                .find(|column| &column.name == name)
                .ok_or_else(|| invalid("unknown column"))?;
            let quoted = dialect.quote_identifier(name)?;
            if names.contains(&quoted) {
                return Err(invalid("a column appears twice"));
            }
            names.push(quoted);
            // PostgreSQL reads the hexadecimal form itself.
            let type_name = column.type_name.to_ascii_uppercase();
            let binary = match dialect {
                SqlDialect::Postgres => false,
                SqlDialect::Sqlite => type_name.contains("BLOB"),
                SqlDialect::Mysql => type_name.contains("BLOB") || type_name.contains("BINARY"),
                // Not a list or struct that holds one.
                SqlDialect::Duckdb => type_name == "BLOB",
            };
            fields.push((index, binary));
        }
        if names.is_empty() {
            return Err(invalid("map at least one column"));
        }
        let placeholders: Vec<String> = (1..=names.len())
            .map(|position| dialect.placeholder(position))
            .collect();
        let sql = format!(
            "INSERT INTO {} ({}) VALUES ({})",
            dialect.quote_table(&import.table)?,
            names.join(", "),
            placeholders.join(", ")
        );
        let mut reader = Reader::open(path)?;
        if import.header {
            reader.record()?;
        }
        Ok(Self {
            sql,
            reader,
            width: import.columns.len(),
            fields,
        })
    }

    /// The line and parameters of the next row.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ImportRow`] for invalid CSV or a wrong number of fields,
    /// and [`Error::Storage`] if the file cannot be read.
    pub fn next_row(&mut self) -> Result<Option<(u64, Vec<Value>)>> {
        loop {
            let Some((line, record)) = self.reader.record()? else {
                return Ok(None);
            };
            // A blank line is only a row when there is a single field.
            if self.width > 1 && record == [None] {
                continue;
            }
            if record.len() != self.width {
                let message = format!("expected {} fields, found {}", self.width, record.len());
                return Err(Error::ImportRow { line, message });
            }
            let values = self
                .fields
                .iter()
                .map(|&(index, binary)| match &record[index] {
                    None => Value::Null,
                    Some(text) => binary
                        .then(|| from_hex(text))
                        .flatten()
                        .map_or_else(|| Value::Text(text.clone()), Value::Bytes),
                })
                .collect();
            return Ok(Some((line, values)));
        }
    }
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let digits = text.strip_prefix("\\x")?.as_bytes();
    if digits.len() % 2 != 0 || !digits.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

struct Reader {
    input: BufReader<File>,
    // Lines read so far.
    line: u64,
}

impl Reader {
    fn open(path: &Path) -> Result<Self> {
        let mut input = BufReader::new(File::open(path).map_err(storage)?);
        // Spreadsheets often start the file with a byte order mark.
        if input
            .fill_buf()
            .map_err(storage)?
            .starts_with(b"\xef\xbb\xbf")
        {
            input.consume(3);
        }
        Ok(Self { input, line: 0 })
    }

    // The next record and the line it starts on.
    fn record(&mut self) -> Result<Option<(u64, Vec<Option<String>>)>> {
        let start = self.line + 1;
        let fail = |message: &str| Error::ImportRow {
            line: start,
            message: message.into(),
        };
        let mut text = Vec::new();
        let mut quotes = 0;
        // A record continues while a quote is open.
        loop {
            let from = text.len();
            let room = (MAX_RECORD - from) as u64 + 1;
            let read = std::io::Read::take(&mut self.input, room)
                .read_until(b'\n', &mut text)
                .map_err(storage)?;
            if text.len() > MAX_RECORD {
                return Err(fail("the row is too long"));
            }
            if read == 0 {
                if text.is_empty() {
                    return Ok(None);
                }
                break;
            }
            self.line += 1;
            quotes += text[from..].iter().filter(|&&byte| byte == b'"').count();
            if quotes % 2 == 0 {
                break;
            }
        }
        let text = String::from_utf8(text).map_err(|_| fail("the text is not UTF-8"))?;
        let text = text.strip_suffix('\n').unwrap_or(&text);
        let text = text.strip_suffix('\r').unwrap_or(text);
        parse(text)
            .map(|record| Some((start, record)))
            .ok_or_else(|| fail("a quoted field is not closed properly"))
    }
}

// Splits one record, or `None` if its quoting is broken.
fn parse(text: &str) -> Option<Vec<Option<String>>> {
    let mut fields = Vec::new();
    let mut rest = text;
    loop {
        if let Some(mut quoted) = rest.strip_prefix('"') {
            let mut field = String::new();
            loop {
                let (before, after) = quoted.split_once('"')?;
                field.push_str(before);
                match after.strip_prefix('"') {
                    Some(more) => {
                        field.push('"');
                        quoted = more;
                    }
                    None => {
                        rest = after;
                        break;
                    }
                }
            }
            fields.push(Some(field));
            if rest.is_empty() {
                return Some(fields);
            }
            rest = rest.strip_prefix(',')?;
        } else {
            let (field, after) = match rest.split_once(',') {
                Some((field, after)) => (field, Some(after)),
                None => (rest, None),
            };
            // A stray quote would have joined lines that are separate rows.
            if field.contains('"') {
                return None;
            }
            fields.push((!field.is_empty()).then(|| field.to_owned()));
            match after {
                Some(after) => rest = after,
                None => return Some(fields),
            }
        }
    }
}

fn storage(error: std::io::Error) -> Error {
    Error::Storage {
        message: error.to_string(),
    }
}

fn invalid(message: &str) -> Error {
    Error::InvalidInput {
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::{CsvImport, ImportRows, parse, read_csv_sample};
    use crate::{ColumnInfo, Error, SqlDialect, TableRef, TableStructure, Value};

    fn text(value: &str) -> Option<String> {
        Some(value.into())
    }

    #[test]
    fn reads_quotes_nulls_and_multiline_fields() {
        let path = std::env::temp_dir().join(format!("dbee-sample-{}.csv", std::process::id()));
        std::fs::write(
            &path,
            "\u{feff}a,b,c\r\n1,,\"\"\r\n\"x,\"\"y\"\"\r\nz\",ñ,3",
        )
        .unwrap();
        assert_eq!(
            read_csv_sample(&path, 10).unwrap(),
            [
                vec![text("a"), text("b"), text("c")],
                vec![text("1"), None, text("")],
                vec![text("x,\"y\"\r\nz"), text("ñ"), text("3")],
            ]
        );
        std::fs::write(&path, "a\n\"open\nmore\n").unwrap();
        let broken = read_csv_sample(&path, 10);
        assert!(matches!(broken, Err(Error::ImportRow { line: 2, .. })));
        std::fs::remove_file(path).unwrap();
    }

    // Opens a file with one row of two binary-looking fields.
    fn open_binary(name: &str, dialect: SqlDialect, types: [&str; 2]) -> ImportRows {
        let path = std::env::temp_dir().join(format!("dbee-{name}-{}.csv", std::process::id()));
        std::fs::write(&path, "\\x00ff,\\x00ff\n").unwrap();
        let column = |name: &str, type_name: &str| ColumnInfo {
            name: name.into(),
            type_name: type_name.into(),
            nullable: true,
            default: None,
            primary_key_position: None,
        };
        let structure = TableStructure {
            columns: vec![column("a", types[0]), column("b", types[1])],
            indexes: Vec::new(),
            foreign_keys: Vec::new(),
        };
        let import = CsvImport {
            table: TableRef {
                schema: None,
                name: "t".into(),
            },
            columns: vec![text("a"), text("b")],
            header: false,
        };
        let rows = ImportRows::open(&import, &path, &structure, dialect).unwrap();
        std::fs::remove_file(path).unwrap();
        rows
    }

    #[test]
    fn rows_are_parameters_and_binary_is_decoded() {
        let mysql = open_binary("mysql", SqlDialect::Mysql, ["varbinary(8)", "varchar(8)"]);
        assert_eq!(mysql.sql, "INSERT INTO `t` (`a`, `b`) VALUES (?, ?)");
        let duckdb = open_binary("duckdb", SqlDialect::Duckdb, ["BLOB", "BLOB[]"]);
        assert_eq!(duckdb.sql, r#"INSERT INTO "t" ("a", "b") VALUES ($1, $2)"#);
        for mut rows in [mysql, duckdb] {
            let (_, values) = rows.next_row().unwrap().unwrap();
            assert_eq!(
                values,
                [Value::Bytes(vec![0, 255]), Value::Text("\\x00ff".into())]
            );
        }
    }

    #[test]
    fn broken_quoting_is_refused() {
        for record in ["a\"b", "\"a\"b", "\"a"] {
            assert_eq!(parse(record), None, "{record}");
        }
    }
}
