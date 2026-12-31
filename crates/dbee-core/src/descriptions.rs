//! What the user writes about tables and columns.
//!
//! PostgreSQL and MySQL keep it as comments. SQLite has none, so dbee stores it
//! and adds it to the structure that the driver reads.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Error, Result, TableRef, TableStructure};

/// A description to write or remove.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DescriptionChange {
    /// The table or view.
    pub table: TableRef,
    /// The column, or `None` for the table itself.
    pub column: Option<String>,
    /// The new text. `None` or a blank one removes the description.
    pub description: Option<String>,
}

impl DescriptionChange {
    /// Longest description in characters: what MySQL accepts for a column.
    pub const MAX_CHARS: usize = 1024;

    /// The text to save, or `None` to remove the description.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if it is too long or holds a NUL byte.
    pub fn text(&self) -> Result<Option<&str>> {
        let text = self.description.as_deref().unwrap_or_default().trim();
        if text.contains('\0') {
            return Err(invalid("a description cannot hold a NUL byte"));
        }
        if text.chars().count() > Self::MAX_CHARS {
            return Err(invalid("a description can have up to 1024 characters"));
        }
        Ok((!text.is_empty()).then_some(text))
    }

    /// Checks that `structure`, that of the table, has the column.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if it does not.
    pub fn check_column(&self, structure: &TableStructure) -> Result<()> {
        let Some(name) = &self.column else {
            return Ok(());
        };
        if structure.columns.iter().any(|column| column.name == *name) {
            Ok(())
        } else {
            Err(invalid("the column does not exist"))
        }
    }
}

/// A description that dbee keeps for a database without comments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Description {
    /// The table or view.
    pub table: TableRef,
    /// The column, or `None` for the table itself.
    pub column: Option<String>,
    /// What the user wrote, never empty.
    pub text: String,
}

impl TableStructure {
    /// Adds what `descriptions` say about `table`, whose structure this is.
    /// Names match as in SQLite: in any case, and in `main` without a schema.
    pub fn add_descriptions(&mut self, table: &TableRef, descriptions: &[Description]) {
        fn schema(table: &TableRef) -> &str {
            table.schema.as_deref().unwrap_or("main")
        }
        for found in descriptions {
            if !found.table.name.eq_ignore_ascii_case(&table.name)
                || !schema(&found.table).eq_ignore_ascii_case(schema(table))
            {
                continue;
            }
            let Some(name) = &found.column else {
                self.comment = Some(found.text.clone());
                continue;
            };
            for column in &mut self.columns {
                if column.name.eq_ignore_ascii_case(name) {
                    column.comment = Some(found.text.clone());
                }
            }
        }
    }
}

fn invalid(message: &str) -> Error {
    Error::InvalidInput {
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::DescriptionChange;
    use crate::TableRef;

    #[test]
    fn blank_descriptions_are_removed_and_invalid_ones_refused() {
        let text = |description: &str| {
            let change = DescriptionChange {
                table: TableRef {
                    schema: None,
                    name: "t".into(),
                },
                column: None,
                description: Some(description.into()),
            };
            change.text().map(|text| text.map(str::to_owned))
        };
        assert_eq!(text(" \n "), Ok(None));
        assert_eq!(text(" a\nb "), Ok(Some("a\nb".into())));
        assert!(text("a\0b").is_err());
        assert!(text(&"é".repeat(1024)).is_ok());
        assert!(text(&"é".repeat(1025)).is_err());
    }
}
