//! The SQLite connection exposed to the rest of dbee.

use std::path::Path;

use async_trait::async_trait;
use dbee_core::{Driver, Error, ExecutionContext, Result, TableRef, TableStructure, TableSummary};
use rusqlite::{Connection, OpenFlags};

use crate::{schema, worker::Worker};

/// An open SQLite database.
pub struct SqliteDriver {
    worker: Worker,
}

impl SqliteDriver {
    /// Opens an existing database file. A missing file is not created, so a
    /// mistyped path cannot produce an empty database.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Connection`] if the file is missing, unreadable or not a
    /// SQLite database.
    pub fn open(path: &Path, read_only: bool) -> Result<Self> {
        let access = if read_only {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        } else {
            OpenFlags::SQLITE_OPEN_READ_WRITE
        };
        let connection =
            Connection::open_with_flags(path, access | OpenFlags::SQLITE_OPEN_NO_MUTEX)
                .and_then(|connection| {
                    // Opening is lazy: reading the header rejects other files now.
                    connection.query_row("PRAGMA schema_version", [], |_| Ok(()))?;
                    Ok(connection)
                })
                .map_err(|error| Error::Connection {
                    message: error.to_string(),
                })?;
        Ok(Self {
            worker: Worker::spawn(connection)?,
        })
    }

    /// Lists tables and views.
    ///
    /// # Errors
    ///
    /// Fails if the catalog cannot be read within `context`.
    pub async fn list_tables(&self, context: &ExecutionContext) -> Result<Vec<TableSummary>> {
        self.worker.run(context, schema::list_tables).await
    }

    /// Describes the columns, indexes and foreign keys of a table or view.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if it does not exist, or fails if it
    /// cannot be read within `context`.
    pub async fn describe_table(
        &self,
        table: &TableRef,
        context: &ExecutionContext,
    ) -> Result<TableStructure> {
        let table = table.clone();
        self.worker
            .run(context, move |connection| {
                schema::describe_table(connection, &table)
            })
            .await?
            .ok_or_else(|| Error::InvalidInput {
                message: "table does not exist".into(),
            })
    }
}

#[async_trait]
impl Driver for SqliteDriver {
    async fn ping(&self, context: &ExecutionContext) -> Result<()> {
        self.worker
            .run(context, |connection| {
                connection.query_row("SELECT 1", [], |_| Ok(()))
            })
            .await
    }

    async fn close(&self) -> Result<()> {
        self.worker.close().await
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use dbee_core::{Driver, Error, ExecutionContext, TableKind, TableRef};
    use rusqlite::Connection;

    use super::SqliteDriver;

    // In-memory database prepared before it moves to the worker.
    fn driver(setup: &str) -> SqliteDriver {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(setup).unwrap();
        SqliteDriver {
            worker: crate::worker::Worker::spawn(connection).unwrap(),
        }
    }

    fn table(name: &str) -> TableRef {
        TableRef {
            schema: Some("main".into()),
            name: name.into(),
        }
    }

    #[tokio::test]
    async fn explores_tables_views_and_relations() {
        let driver = driver(
            r#"
            CREATE TABLE author (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
            CREATE TABLE "odd 'name" (
                a INTEGER, b TEXT DEFAULT 'x', author_id INTEGER REFERENCES author,
                PRIMARY KEY (b, a)
            );
            CREATE INDEX by_expression ON "odd 'name" (lower(b), a);
            CREATE VIEW names AS SELECT name FROM author;
            "#,
        );
        let context = ExecutionContext::default();

        let tables = driver.list_tables(&context).await.unwrap();
        let found: Vec<_> = tables
            .iter()
            .map(|entry| (entry.table.name.as_str(), entry.kind))
            .collect();
        assert_eq!(
            found,
            [
                ("author", TableKind::Table),
                ("names", TableKind::View),
                ("odd 'name", TableKind::Table),
            ]
        );

        let odd = driver
            .describe_table(&table("odd 'name"), &context)
            .await
            .unwrap();
        let keys: Vec<_> = odd
            .columns
            .iter()
            .map(|column| (column.name.as_str(), column.primary_key_position))
            .collect();
        assert_eq!(keys, [("a", Some(2)), ("b", Some(1)), ("author_id", None)]);
        assert_eq!(odd.columns[1].default.as_deref(), Some("'x'"));
        let index = odd
            .indexes
            .iter()
            .find(|index| index.name == "by_expression")
            .unwrap();
        assert_eq!(index.columns, ["<expression>", "a"]);
        assert!(odd.indexes.iter().any(|index| index.primary));
        // `REFERENCES author` names no column, so the primary key is implied.
        assert_eq!(odd.foreign_keys[0].referenced_table.name, "author");
        assert_eq!(odd.foreign_keys[0].columns, ["author_id"]);
        assert_eq!(odd.foreign_keys[0].referenced_columns, ["id"]);

        let missing = driver.describe_table(&table("nope"), &context).await;
        assert!(matches!(missing, Err(Error::InvalidInput { .. })));
    }

    #[tokio::test]
    async fn open_rejects_missing_and_foreign_files() {
        let missing = std::env::temp_dir().join("dbee-does-not-exist.db");
        assert!(SqliteDriver::open(&missing, false).is_err());
        assert!(!missing.exists());
        let not_a_database = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        assert!(SqliteDriver::open(&not_a_database, true).is_err());
    }

    #[tokio::test]
    async fn timeout_interrupts_the_statement_and_frees_the_connection() {
        let driver = driver("");
        let context = ExecutionContext {
            timeout: std::time::Duration::from_millis(50),
            ..ExecutionContext::default()
        };
        // Never finishes on its own.
        let endless = driver
            .worker
            .run(&context, |connection| {
                connection.query_row(
                    "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n)
                     SELECT count(*) FROM n",
                    [],
                    |_| Ok(()),
                )
            })
            .await;
        assert_eq!(endless, Err(Error::Timeout));
        driver.ping(&ExecutionContext::default()).await.unwrap();
        driver.close().await.unwrap();
        assert!(driver.ping(&ExecutionContext::default()).await.is_err());
    }
}
