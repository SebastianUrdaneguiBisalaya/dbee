//! Results of executing a statement.

use serde::Serialize;
use ts_rs::TS;

use crate::{Error, Result, Value};

/// A column of a result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    /// Column name or alias.
    pub name: String,
    /// Type name as the database calls it.
    pub type_name: String,
}

/// One page of the result of a statement.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultPage {
    /// Columns, empty for statements that return no rows.
    pub columns: Vec<Column>,
    /// Rows, each with one value per column.
    pub rows: Vec<Vec<Value>>,
    /// Whether more rows exist after this page.
    pub has_more: bool,
    /// Rows changed by a write statement.
    pub rows_affected: Option<u64>,
}

impl ResultPage {
    /// The number in the only cell of a `COUNT(*)` result.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if the result is not one non-negative
    /// integer.
    pub fn into_count(self) -> Result<u64> {
        match self.rows.first().and_then(|row| row.first()) {
            Some(Value::Int(count)) => u64::try_from(*count).ok(),
            Some(Value::Decimal(count)) => count.parse().ok(),
            _ => None,
        }
        .ok_or_else(|| Error::InvalidInput {
            message: "the count returned no number".into(),
        })
    }
}
