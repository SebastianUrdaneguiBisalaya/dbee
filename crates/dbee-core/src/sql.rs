//! SQL text generation shared by the SQL drivers.

use crate::{Error, Result, TableRef, Value};

/// The SQL variant of a database.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqlDialect {
    /// PostgreSQL.
    Postgres,
    /// SQLite.
    Sqlite,
    /// MySQL.
    Mysql,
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
        Ok(match self {
            Self::Postgres | Self::Sqlite => format!("\"{}\"", name.replace('"', "\"\"")),
            Self::Mysql => format!("`{}`", name.replace('`', "``")),
        })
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

    /// Writes `text` as a literal of a statement that takes no parameters, such
    /// as `COMMENT`. Everything else has to use parameters. In MySQL it is only
    /// right while `sql_mode` lacks `NO_BACKSLASH_ESCAPES`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if it holds a NUL byte.
    pub fn quote_text(self, text: &str) -> Result<String> {
        if text.contains('\0') {
            return Err(Error::InvalidInput {
                message: "invalid text".into(),
            });
        }
        let quoted = text.replace('\'', "''");
        Ok(match self {
            // Whether a plain one escapes backslashes depends on the session.
            Self::Postgres if text.contains('\\') => {
                format!("E'{}'", quoted.replace('\\', "\\\\"))
            }
            Self::Postgres | Self::Sqlite => format!("'{quoted}'"),
            Self::Mysql => format!("'{}'", quoted.replace('\\', "\\\\")),
        })
    }

    /// Placeholder of the parameter at `position`, starting at 1. MySQL has no
    /// numbers: its placeholders take the parameters in order.
    pub fn placeholder(self, position: usize) -> String {
        match self {
            Self::Postgres => format!("${position}"),
            Self::Sqlite => format!("?{position}"),
            Self::Mysql => "?".into(),
        }
    }

    pub(crate) fn false_literal(self) -> &'static str {
        match self {
            Self::Postgres | Self::Mysql => "FALSE",
            Self::Sqlite => "0",
        }
    }

    /// Function the SQLite driver registers to lowercase any letter, because the
    /// built-in `LIKE` and `lower` only know ASCII.
    pub const SQLITE_LOWER: &'static str = "dbee_lower";

    // A search pattern prepared for `text_match`.
    pub(crate) fn pattern(self, pattern: String) -> String {
        match self {
            Self::Postgres => pattern,
            Self::Sqlite | Self::Mysql => pattern.to_lowercase(),
        }
    }

    // What escapes a wildcard in a search pattern. MySQL reads `'\'` as an open
    // string or not depending on its `sql_mode`, so it uses another character.
    pub(crate) fn pattern_escape(self) -> char {
        match self {
            Self::Postgres | Self::Sqlite => '\\',
            Self::Mysql => '|',
        }
    }

    // The left side of a case-insensitive pattern match on a column's text.
    pub(crate) fn text_match(self, column: &str) -> String {
        match self {
            Self::Postgres => format!("{column}::text ILIKE "),
            Self::Sqlite => format!("{}(CAST({column} AS TEXT)) LIKE ", Self::SQLITE_LOWER),
            // The column's collation may be case-sensitive.
            Self::Mysql => format!("LOWER(CAST({column} AS CHAR)) LIKE "),
        }
    }

    // The left side of a test that a column still holds a value, `NULL` included.
    pub(crate) fn unchanged(self, column: &str, type_name: &str) -> String {
        // These have no equality, or one that compares something else.
        const AS_TEXT: &[&str] = &[
            "json", "xml", "point", "line", "lseg", "box", "path", "polygon", "circle",
        ];
        // Their collation may ignore case, accents or trailing spaces, which
        // would hide a change made by someone else.
        const COLLATED: &[&str] = &[
            "char",
            "varchar",
            "tinytext",
            "text",
            "mediumtext",
            "longtext",
            "enum",
            "set",
            "json",
        ];
        match self {
            Self::Sqlite => format!("{column} IS "),
            Self::Mysql => {
                // Such as `varchar(20)`.
                let base = type_name.split(['(', ' ']).next().unwrap_or_default();
                if COLLATED.contains(&base.to_ascii_lowercase().as_str()) {
                    format!("CAST(CONVERT({column} USING utf8mb4) AS BINARY) <=> ")
                } else if base.eq_ignore_ascii_case("float") {
                    // A `float` never equals the double that was read from it.
                    format!("CAST({column} AS CHAR) <=> ")
                } else {
                    format!("{column} <=> ")
                }
            }
            Self::Postgres if AS_TEXT.contains(&type_name.trim_end_matches("[]")) => {
                format!("{column}::text IS NOT DISTINCT FROM ")
            }
            Self::Postgres => format!("{column} IS NOT DISTINCT FROM "),
        }
    }

    // How a value reads in a preview. Never used to build executed SQL.
    pub(crate) fn literal(self, value: &Value) -> String {
        let quoted = |text: &str| {
            let text = text.replace('\'', "''");
            match self {
                Self::Postgres | Self::Sqlite => format!("'{text}'"),
                // Backslash escapes by default.
                Self::Mysql => format!("'{}'", text.replace('\\', "\\\\")),
            }
        };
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
                    Self::Sqlite | Self::Mysql => format!("X'{hex}'"),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SqlDialect::Mysql;
    use crate::{TableRef, Value};

    #[test]
    fn mysql_identifiers_use_backticks() {
        let table = TableRef {
            schema: Some("s".into()),
            name: "a`b\"; --".into(),
        };
        assert_eq!(Mysql.quote_table(&table).unwrap(), "`s`.`a``b\"; --`");
        assert!(Mysql.quote_identifier("").is_err());
        assert!(Mysql.quote_identifier("a\0b").is_err());
    }

    #[test]
    fn text_never_leaves_its_literal() {
        use super::SqlDialect::{Postgres, Sqlite};
        let text = r"\'; DROP TABLE t; --";
        assert_eq!(Mysql.quote_text(text).unwrap(), r"'\\''; DROP TABLE t; --'");
        assert_eq!(
            Postgres.quote_text(text).unwrap(),
            r"E'\\''; DROP TABLE t; --'"
        );
        assert_eq!(Postgres.quote_text("it's").unwrap(), "'it''s'");
        assert_eq!(Sqlite.quote_text(text).unwrap(), r"'\''; DROP TABLE t; --'");
        assert!(Postgres.quote_text("a\0b").is_err());
    }

    #[test]
    fn mysql_previews_escape_backslashes() {
        let text = Value::Text("\\'; DROP TABLE t; --".into());
        assert_eq!(Mysql.literal(&text), r"'\\''; DROP TABLE t; --'");
        assert_eq!(Mysql.literal(&Value::Bytes(vec![0, 255])), "X'00ff'");
    }

    #[test]
    fn mysql_compares_loaded_text_byte_by_byte() {
        for type_name in ["varchar(20)", "TEXT", "enum('a','b')", "json"] {
            assert_eq!(
                Mysql.unchanged("`c`", type_name),
                "CAST(CONVERT(`c` USING utf8mb4) AS BINARY) <=> "
            );
        }
        for type_name in ["int unsigned", "varbinary(8)", "datetime(6)", ""] {
            assert_eq!(Mysql.unchanged("`c`", type_name), "`c` <=> ");
        }
        let float = Mysql.unchanged("`c`", "float");
        assert_eq!(float, "CAST(`c` AS CHAR) <=> ");
    }
}
