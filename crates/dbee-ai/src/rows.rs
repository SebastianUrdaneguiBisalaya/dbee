//! The rows a model can read in analysis mode, and who allows it.

use std::{future::Future, pin::Pin};

use dbee_core::{Column, Result, ResultPage, Value};
use serde::Serialize;
use ts_rs::TS;

// Enough to read a result of totals. The rest is for the user.
const MAX_ROWS: usize = 50;
const MAX_COLUMNS: usize = 50;
pub(crate) const MAX_VALUE_CHARS: usize = 200;
/// Characters of rows that one answer can send.
pub(crate) const MAX_ANSWER_CHARS: usize = 40_000;
// What JSON adds to each value.
const CELL_CHARS: usize = 3;
const BINARY: &str = "[binary]";

/// Rows exactly as a model would receive them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct SharedRows {
    /// Names of the columns.
    pub columns: Vec<String>,
    /// Their values as text, or `None` for `NULL`.
    pub rows: Vec<Vec<Option<String>>>,
    /// Whether the result has more rows or columns than these.
    pub partial: bool,
}

impl SharedRows {
    /// The rows of `page` that fit in `chars`, with what they take of it, or
    /// `None` if there are some but none fits.
    pub(crate) fn fitting(page: &ResultPage, chars: usize) -> Option<(Self, usize)> {
        let columns = &page.columns[..page.columns.len().min(MAX_COLUMNS)];
        let mut used = 0;
        let mut rows = Vec::new();
        for row in page.rows.iter().take(MAX_ROWS) {
            let row: Vec<_> = columns.iter().zip(row).map(cell).collect();
            let length = |cell: &Option<String>| {
                cell.as_ref()
                    .map_or(CELL_CHARS, |text| text.chars().count())
                    + CELL_CHARS
            };
            let taken: usize = row.iter().map(length).sum();
            if used + taken > chars {
                break;
            }
            used += taken;
            rows.push(row);
        }
        if rows.is_empty() && !page.rows.is_empty() {
            return None;
        }
        let partial =
            page.has_more || rows.len() < page.rows.len() || columns.len() < page.columns.len();
        let shared = Self {
            columns: columns.iter().map(|column| column.name.clone()).collect(),
            rows,
            partial,
        };
        Some((shared, used))
    }
}

fn cell((column, value): (&Column, &Value)) -> Option<String> {
    let kind = column.type_name.to_lowercase();
    // Lists of binary values arrive as text.
    let binary = ["bytea", "blob", "binary"]
        .iter()
        .any(|name| kind.contains(name));
    Some(match value {
        Value::Null => return None,
        Value::Bytes(_) => BINARY.into(),
        _ if binary => BINARY.into(),
        Value::Bool(value) => value.to_string(),
        Value::Int(value) => value.to_string(),
        Value::Float(value) => value.to_string(),
        Value::Decimal(text)
        | Value::Text(text)
        | Value::Json(text)
        | Value::Temporal(text)
        | Value::Other(text) => clipped(text),
    })
}

pub(crate) fn clipped(text: &str) -> String {
    match text.char_indices().nth(MAX_VALUE_CHARS) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

/// Decides, for a connection in analysis mode, which rows a model can read.
pub trait Analysis: Send + Sync {
    /// Whether the user lets the model read `rows`, of the query at position
    /// `query` of the answer. It can wait for the user as long as needed, which
    /// does not count as time of the answer.
    ///
    /// # Errors
    ///
    /// Any error ends the answer.
    fn allows<'a>(
        &'a self,
        query: usize,
        rows: SharedRows,
    ) -> Pin<Box<dyn Future<Output = Result<bool>> + Send + 'a>>;
}

#[cfg(test)]
mod tests {
    use dbee_core::{Column, ResultPage, Value};

    use super::{MAX_ANSWER_CHARS, SharedRows};

    fn page(types: &[&str], rows: Vec<Vec<Value>>) -> ResultPage {
        let column = |name: &&str| Column {
            name: "c".into(),
            type_name: (*name).into(),
        };
        ResultPage {
            columns: types.iter().map(column).collect(),
            rows,
            ..ResultPage::default()
        }
    }

    #[test]
    fn values_are_cut_and_binary_ones_left_out() {
        let row = vec![
            Value::Null,
            Value::Text("é".repeat(201)),
            Value::Bytes(b"secret".into()),
            Value::Other(r#"{"\\x736563726574"}"#.into()),
            Value::Int(-5),
        ];
        let types = ["text", "text", "", "bytea[]", "int8"];
        let (shared, _) = SharedRows::fitting(&page(&types, vec![row]), MAX_ANSWER_CHARS).unwrap();
        let binary = Some("[binary]".to_owned());
        assert_eq!(
            shared.rows,
            [[
                None,
                Some(format!("{}…", "é".repeat(200))),
                binary.clone(),
                binary,
                Some("-5".into())
            ]]
        );
        assert!(!shared.partial);
    }

    #[test]
    fn rows_columns_and_the_total_are_limited() {
        let long = || Value::Text("x".repeat(500));
        let many = page(&["text"], (0..60).map(|_| vec![long()]).collect());
        let (shared, used) = SharedRows::fitting(&many, MAX_ANSWER_CHARS).unwrap();
        assert_eq!((shared.rows.len(), shared.partial), (50, true));
        assert_eq!(used, 50 * 204);
        let (shared, _) = SharedRows::fitting(&many, 500).unwrap();
        assert_eq!((shared.rows.len(), shared.partial), (2, true));
        assert_eq!(SharedRows::fitting(&many, 100), None);

        let wide = page(&["int"; 60], vec![vec![Value::Int(1); 60]]);
        let (shared, _) = SharedRows::fitting(&wide, MAX_ANSWER_CHARS).unwrap();
        assert_eq!((shared.rows[0].len(), shared.columns.len()), (50, 50));
        assert!(shared.partial);

        let (empty, used) = SharedRows::fitting(&page(&["int"], Vec::new()), 0).unwrap();
        assert_eq!((empty.rows.len(), used, empty.partial), (0, 0, false));
    }
}
