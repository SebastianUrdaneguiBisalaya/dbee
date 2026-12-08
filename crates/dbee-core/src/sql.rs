//! SQL text generation shared by the SQL drivers.

use crate::{Error, Result, TableRef, Value};

/// The SQL variant of a database.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqlDialect {
    /// PostgreSQL.
    Postgres,
    /// SQLite.
    Sqlite,
}

impl SqlDialect {
    /// Quotes an identifier so it is never read as SQL.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if it is empty or holds a NUL byte.
    pub fn quote_identifier(self, name: &str) -> Result<String> {
        if name.is_empty() || name.contains('\0') {
            return Err(Error::InvalidInput {
                message: "invalid identifier".into(),
            });
        }
        Ok(format!("\"{}\"", name.replace('"', "\"\"")))
    }

    /// Quotes a table name, with its schema when it has one.
    ///
    /// # Errors
    ///
    /// Same as [`SqlDialect::quote_identifier`].
    pub fn quote_table(self, table: &TableRef) -> Result<String> {
        let name = self.quote_identifier(&table.name)?;
        match &table.schema {
            Some(schema) => Ok(format!("{}.{name}", self.quote_identifier(schema)?)),
            None => Ok(name),
        }
    }

    /// Placeholder of the parameter at `position`, starting at 1.
    pub fn placeholder(self, position: usize) -> String {
        match self {
            Self::Postgres => format!("${position}"),
            Self::Sqlite => format!("?{position}"),
        }
    }

    // How a value reads in a preview. Never used to build executed SQL.
    pub(crate) fn literal(self, value: &Value) -> String {
        let quoted = |text: &str| format!("'{}'", text.replace('\'', "''"));
        match value {
            Value::Null => "NULL".into(),
            Value::Bool(flag) => flag.to_string().to_uppercase(),
            Value::Int(number) => number.to_string(),
            Value::Float(number) if number.is_finite() => number.to_string(),
            Value::Float(number) => quoted(&number.to_string()),
            Value::Decimal(text)
            | Value::Text(text)
            | Value::Json(text)
            | Value::Temporal(text)
            | Value::Other(text) => quoted(text),
            Value::Bytes(bytes) => {
                let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
                match self {
                    Self::Postgres => format!("'\\x{hex}'"),
                    Self::Sqlite => format!("X'{hex}'"),
                }
            }
        }
    }
}
