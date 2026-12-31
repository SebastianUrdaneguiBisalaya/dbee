//! What the user wrote about the tables and columns of a database that cannot
//! hold comments, per connection.

use dbee_core::{Description, DescriptionChange, Result, TableRef};
use rusqlite::params;

use crate::{ConnectionId, Store, store::storage_error};

// The schema of a table without one.
const MAIN: &str = "main";

impl Store {
    /// Most descriptions read of one connection.
    pub const MAX_DESCRIPTIONS: usize = 20_000;

    /// Reads the descriptions of a connection.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`](dbee_core::Error::Storage) if they cannot be
    /// read.
    pub fn descriptions(&self, connection: &ConnectionId) -> Result<Vec<Description>> {
        let database = self.database();
        let mut statement = database
            .prepare(
                "SELECT schema_name, table_name, column_name, description FROM descriptions
                 WHERE connection_id = ?1
                 ORDER BY schema_name, table_name, column_name LIMIT ?2",
            )
            .map_err(storage_error)?;
        let rows = statement
            .query_map(
                params![connection.0, Self::MAX_DESCRIPTIONS as i64],
                |row| {
                    let column: String = row.get(2)?;
                    Ok(Description {
                        table: TableRef {
                            schema: Some(row.get(0)?),
                            name: row.get(1)?,
                        },
                        column: (!column.is_empty()).then_some(column),
                        text: row.get(3)?,
                    })
                },
            )
            .map_err(storage_error)?;
        rows.map(|row| row.map_err(storage_error)).collect()
    }

    /// Writes or removes one description.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`DescriptionChange::text`], and
    /// [`Error::Storage`](dbee_core::Error::Storage) if it cannot be written.
    pub fn save_description(
        &self,
        connection: &ConnectionId,
        change: &DescriptionChange,
    ) -> Result<()> {
        let schema = change.table.schema.as_deref().unwrap_or(MAIN);
        // An empty name stands for the table itself.
        let column = change.column.as_deref().unwrap_or_default();
        let text = change.text()?;
        let database = self.database();
        match text {
            Some(text) => database.execute(
                "INSERT INTO descriptions
                 (connection_id, schema_name, table_name, column_name, description)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT DO UPDATE SET description = excluded.description",
                params![connection.0, schema, change.table.name, column, text],
            ),
            None => database.execute(
                "DELETE FROM descriptions WHERE connection_id = ?1 AND schema_name = ?2
                 AND table_name = ?3 AND column_name = ?4",
                params![connection.0, schema, change.table.name, column],
            ),
        }
        .map_err(storage_error)?;
        Ok(())
    }

    /// Forgets every description of a connection.
    pub(crate) fn clear_descriptions(&self, connection: &ConnectionId) -> Result<()> {
        self.database()
            .execute(
                "DELETE FROM descriptions WHERE connection_id = ?1",
                [&connection.0],
            )
            .map_err(storage_error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_replaces_and_removes_per_connection() {
        let store = Store::open_in_memory().unwrap();
        let (a, b) = (ConnectionId("a".into()), ConnectionId("b".into()));
        let save = |connection, schema: Option<&str>, table: &str, column: Option<&str>, text| {
            let change = DescriptionChange {
                table: TableRef {
                    schema: schema.map(Into::into),
                    name: table.into(),
                },
                column: column.map(Into::into),
                description: Some(String::from(text)),
            };
            store.save_description(connection, &change).unwrap();
        };
        let read = |connection| {
            let found = store.descriptions(connection).unwrap();
            let short = |found: Description| (found.table.name, found.column, found.text);
            found.into_iter().map(short).collect::<Vec<_>>()
        };
        let row = |table: &str, column: Option<&str>, text: &str| {
            (table.to_owned(), column.map(str::to_owned), text.to_owned())
        };
        save(&a, Some("main"), "users", None, "People");
        save(&a, Some("main"), "users", Some("id"), "Number");
        save(&b, Some("main"), "users", None, "Others");
        // The same table, as SQLite sees it.
        save(&a, None, "USERS", None, " Customers ");
        assert_eq!(
            read(&a),
            [
                row("users", None, "Customers"),
                row("users", Some("id"), "Number")
            ]
        );
        save(&a, Some("main"), "users", Some("ID"), "  ");
        assert_eq!(read(&a), [row("users", None, "Customers")]);

        store.clear_descriptions(&a).unwrap();
        assert!(read(&a).is_empty());
        assert_eq!(read(&b), [row("users", None, "Others")]);
    }
}
