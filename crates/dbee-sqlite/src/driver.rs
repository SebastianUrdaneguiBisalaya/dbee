//! The SQLite connection exposed to the rest of dbee.

use std::{
    ffi::OsString,
    fs::{self, OpenOptions},
    io::ErrorKind,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use async_trait::async_trait;
use dbee_core::{
    ChangeSet, Driver, Error, ExecutionContext, Metadata, PageRequest, ReferencingKey, Result,
    ResultPage, SqlDialect, SqlDriver, TableRef, TableStructure, TableSummary, TransactionState,
    Value,
};
use dbee_core::{
    CsvImport, ExportFormat, ExportSource, ImportRows, PlannedStatement, SchemaDiagram, TableQuery,
};
use rusqlite::{Connection, OpenFlags};

use crate::{changes, execute, schema, worker::Worker};

/// An open SQLite database.
pub struct SqliteDriver {
    worker: Worker,
    read_only: bool,
}

impl SqliteDriver {
    /// Creates an empty database at `path` and opens it. Nothing that exists is
    /// ever overwritten.
    ///
    /// # Errors
    ///
    /// Returns [`Error::FileExists`] if the file, or one SQLite keeps next to
    /// it, already exists, and [`Error::Connection`] if it cannot be written.
    pub fn create(path: &Path) -> Result<Self> {
        // A journal left by an older database would be applied to the new one.
        if COMPANIONS
            .iter()
            .any(|suffix| companion(path, suffix).exists())
        {
            return Err(Error::FileExists);
        }
        // Atomic, so a file that appears meanwhile is not overwritten either.
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|error| match error.kind() {
                ErrorKind::AlreadyExists => Error::FileExists,
                _ => Error::Connection {
                    message: error.to_string(),
                },
            })?;
        let created = Self::open(path, false).and_then(|driver| {
            // An empty file is valid, but only a header tells what it is.
            Connection::open(path)
                .and_then(|connection| connection.execute_batch("VACUUM"))
                .map_err(|error| Error::Connection {
                    message: error.to_string(),
                })?;
            Ok(driver)
        });
        if created.is_err() {
            // The first failure is the one worth reporting.
            let _ = fs::remove_file(path);
        }
        created
    }

    /// Opens an existing database file. A missing file is not created, so a
    /// mistyped path cannot produce an empty database. With `read_only`, SQLite
    /// itself rejects every write, also to attached files.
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
            read_only,
        })
    }
}

// What SQLite may keep next to a database, named after it.
const COMPANIONS: [&str; 3] = ["-journal", "-wal", "-shm"];

/// When the file at `path` was created, in nanoseconds, to tell later whether
/// another one took its place. `None` if the system does not say.
pub fn creation_stamp(path: &Path) -> Option<i64> {
    let created = fs::symlink_metadata(path).ok()?.created().ok()?;
    let since = created.duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(since.as_nanos()).ok()
}

/// The files to delete to remove the database dbee created at `path`, with the
/// database itself last. None of them if `stamp` shows that another file is
/// there now.
pub fn database_files(path: &Path, stamp: Option<i64>) -> Vec<PathBuf> {
    let current = creation_stamp(path);
    if stamp.is_some() && current.is_some() && stamp != current {
        return Vec::new();
    }
    COMPANIONS
        .iter()
        .map(|suffix| companion(path, suffix))
        .chain([path.to_owned()])
        .filter(|file| fs::symlink_metadata(file).is_ok())
        .collect()
}

/// Deletes one file of [`database_files`]. One already gone is not an error.
///
/// # Errors
///
/// Returns [`Error::Storage`] if it cannot be deleted.
pub fn delete_file(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(Error::Storage {
            message: format!("{} could not be deleted: {error}", path.display()),
        }),
        _ => Ok(()),
    }
}

// The path of a file SQLite keeps next to the database.
fn companion(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(suffix);
    name.into()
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

#[async_trait]
impl SqlDriver for SqliteDriver {
    fn dialect(&self) -> SqlDialect {
        SqlDialect::Sqlite
    }

    fn read_only(&self) -> bool {
        self.read_only
    }

    async fn query_table(
        &self,
        query: &TableQuery,
        page: PageRequest,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        let structure = self.describe_table(&query.table, context).await?;
        let plan = query.plan(&structure, self.dialect(), page)?;
        self.worker
            .run(context, move |connection| {
                execute::select(connection, &plan, page)
            })
            .await
    }

    async fn count_table(&self, query: &TableQuery, context: &ExecutionContext) -> Result<u64> {
        let structure = self.describe_table(&query.table, context).await?;
        let plan = query.plan_count(&structure, self.dialect())?;
        let page = PageRequest::new(0, 1);
        self.worker
            .run(context, move |connection| {
                execute::select(connection, &plan, page)
            })
            .await?
            .into_count()
    }

    async fn export(
        &self,
        source: &ExportSource,
        format: ExportFormat,
        path: &Path,
        context: &ExecutionContext,
    ) -> Result<u64> {
        let plan = match source {
            ExportSource::Query { sql } => PlannedStatement {
                sql: sql.clone(),
                params: Vec::new(),
                targets_one_row: false,
                preview: String::new(),
            },
            ExportSource::Table { query } => {
                let structure = self.describe_table(&query.table, context).await?;
                query.plan_all(&structure, self.dialect())?
            }
        };
        let path = path.to_owned();
        let cancellation = context.cancellation.clone();
        self.worker
            .run(context, move |connection| {
                execute::export(connection, &plan, format, &path, &cancellation)
            })
            .await?
    }

    async fn import_csv(
        &self,
        import: &CsvImport,
        path: &Path,
        context: &ExecutionContext,
    ) -> Result<u64> {
        let structure = self.describe_table(&import.table, context).await?;
        let (import, path) = (import.clone(), path.to_owned());
        let dialect = self.dialect();
        self.worker
            .run_to_end(context, move |connection, stop| {
                let rows = ImportRows::open(&import, &path, &structure, dialect)?;
                changes::import(connection, rows, stop)
            })
            .await?
    }

    async fn apply_changes(&self, changes: &ChangeSet, context: &ExecutionContext) -> Result<u64> {
        let plan = self.plan_changes(changes, context).await?;
        self.worker
            .run(context, move |connection| changes::apply(connection, &plan))
            .await?
            .ok_or(Error::RowMismatch)
    }

    async fn list_tables(&self, context: &ExecutionContext) -> Result<Vec<TableSummary>> {
        self.worker.run(context, schema::list_tables).await
    }

    async fn metadata(&self, context: &ExecutionContext) -> Result<Metadata> {
        self.worker
            .run(context, |connection| {
                schema::metadata(connection, Metadata::MAX_COLUMNS)
            })
            .await
    }

    async fn describe_table(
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

    async fn referencing_keys(
        &self,
        table: &TableRef,
        context: &ExecutionContext,
    ) -> Result<Vec<ReferencingKey>> {
        let table = table.clone();
        self.worker
            .run(context, move |connection| {
                schema::referencing_keys(connection, &table)
            })
            .await
    }

    async fn diagram(
        &self,
        schema: Option<&str>,
        context: &ExecutionContext,
    ) -> Result<SchemaDiagram> {
        let schema = schema.map(str::to_owned);
        self.worker
            .run(context, move |connection| {
                schema::diagram(connection, schema.as_deref())
            })
            .await
    }

    async fn transaction_state(&self, context: &ExecutionContext) -> Result<TransactionState> {
        self.worker
            .run(context, |connection| {
                Ok(if connection.is_autocommit() {
                    TransactionState::Idle
                } else {
                    TransactionState::Active
                })
            })
            .await
    }

    async fn execute(
        &self,
        sql: &str,
        params: &[Value],
        page: PageRequest,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        let sql = sql.to_owned();
        let params = params.to_vec();
        self.worker
            .run(context, move |connection| {
                execute::execute(connection, &sql, &params, page)
            })
            .await
    }

    async fn execute_expecting(
        &self,
        sql: &str,
        params: &[Value],
        page: PageRequest,
        expected: Option<u64>,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        let sql = sql.to_owned();
        let params = params.to_vec();
        // Interrupting a write makes SQLite roll back the whole transaction.
        // Only counting must never lose what the user did in it.
        let interruptible =
            move |connection: &Connection| expected.is_some() || connection.is_autocommit();
        self.worker
            .run_interruptible(context, interruptible, move |connection| {
                execute::execute_expecting(connection, &sql, &params, page, expected)
            })
            .await
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use dbee_core::{
        Driver, Error, ExecutionContext, PageRequest, SqlDriver, TableKind, TableRef,
        TransactionState, Value, run_script,
    };
    use rusqlite::Connection;

    use super::{SqliteDriver, creation_stamp, database_files, delete_file};
    use dbee_core::{ChangeSet, Field, RowChange};

    // In-memory database prepared before it moves to the worker.
    fn driver(setup: &str) -> SqliteDriver {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(setup).unwrap();
        SqliteDriver {
            worker: crate::worker::Worker::spawn(connection).unwrap(),
            read_only: false,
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
        assert_eq!((&odd.comment, &odd.columns[0].comment), (&None, &None));
        assert_eq!(driver.database_comment(&context).await, Ok(None));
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

        // Matched despite the case, as SQLite names are insensitive to it.
        let incoming = driver
            .referencing_keys(&table("AUTHOR"), &context)
            .await
            .unwrap();
        assert_eq!(incoming.len(), 1);
        assert_eq!(incoming[0].table.name, "odd 'name");
        assert_eq!(incoming[0].columns, ["author_id"]);
        assert_eq!(incoming[0].referenced_columns, ["id"]);

        let missing = driver.describe_table(&table("nope"), &context).await;
        assert!(matches!(missing, Err(Error::InvalidInput { .. })));
    }

    #[tokio::test]
    async fn diagram_reads_tables_columns_and_relations() {
        let driver = driver(
            r#"
            CREATE TABLE Author (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
            CREATE TABLE book (
                id INTEGER PRIMARY KEY,
                author_id INTEGER REFERENCES AUTHOR,
                editor_id INTEGER REFERENCES author (id),
                parent_id INTEGER REFERENCES book (id)
            );
            CREATE TABLE pair (a INTEGER, b INTEGER, PRIMARY KEY (a, b));
            CREATE TABLE tag (a INTEGER, b INTEGER, FOREIGN KEY (a, b) REFERENCES pair);
            CREATE TABLE orphan (x INTEGER REFERENCES gone (id));
            CREATE TABLE broken (id INTEGER);
            CREATE VIEW stale AS SELECT id FROM broken;
            DROP TABLE broken;
            "#,
        );
        let diagram = driver
            .diagram(None, &ExecutionContext::default())
            .await
            .unwrap();
        assert!(!diagram.truncated);
        assert_eq!(diagram.schema, "main");
        let names: Vec<_> = diagram
            .tables
            .iter()
            .map(|table| (table.table.name.as_str(), table.kind))
            .collect();
        assert_eq!(
            names,
            [
                ("Author", TableKind::Table),
                ("book", TableKind::Table),
                ("orphan", TableKind::Table),
                ("pair", TableKind::Table),
                // A view of a dropped table is still drawn, without columns.
                ("stale", TableKind::View),
                ("tag", TableKind::Table),
            ]
        );
        assert!(diagram.tables[4].columns.is_empty());
        let author = &diagram.tables[0];
        assert_eq!(author.table.schema.as_deref(), Some("main"));
        assert!(author.columns[0].primary_key && !author.columns[1].primary_key);
        assert!(!author.columns[1].nullable);

        let relations: Vec<_> = diagram
            .relations
            .iter()
            .map(|relation| {
                (
                    relation.table.name.as_str(),
                    relation.columns.clone(),
                    relation.referenced_table.name.as_str(),
                    relation.referenced_columns.clone(),
                )
            })
            .collect();
        let strings = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
        // Targets take the spelling of the table, and keys that name no
        // column point at its primary key. `orphan` points at no table.
        assert_eq!(
            relations,
            [
                ("book", strings(&["parent_id"]), "book", strings(&["id"])),
                ("book", strings(&["editor_id"]), "Author", strings(&["id"])),
                ("book", strings(&["author_id"]), "Author", strings(&["id"])),
                ("tag", strings(&["a", "b"]), "pair", strings(&["a", "b"])),
            ]
        );
    }

    #[tokio::test]
    async fn creates_a_database_without_overwriting_anything() {
        let directory = std::env::temp_dir().join(format!("dbee-create-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("new.db");
        let driver = SqliteDriver::create(&path).unwrap();
        driver.ping(&ExecutionContext::default()).await.unwrap();
        driver.close().await.unwrap();
        let written = std::fs::read(&path).unwrap();
        assert!(written.starts_with(b"SQLite format 3"));

        let again = SqliteDriver::create(&path);
        assert!(matches!(again, Err(Error::FileExists)));
        assert_eq!(std::fs::read(&path).unwrap(), written);

        let other = directory.join("other.db");
        std::fs::write(directory.join("other.db-wal"), "old").unwrap();
        assert!(SqliteDriver::create(&other).is_err());
        assert!(!other.exists());
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn removes_a_database_with_its_companions_but_no_other_file() {
        let directory = std::env::temp_dir().join(format!("dbee-remove-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("a.db");
        let neighbour = directory.join("a.db.bak");
        for file in ["a.db", "a.db-wal", "a.db-shm", "a.db.bak"] {
            std::fs::write(directory.join(file), "x").unwrap();
        }
        let stamp = creation_stamp(&path);
        // Another file took its place.
        if let Some(stamp) = stamp {
            assert!(database_files(&path, Some(stamp - 1)).is_empty());
        }
        let files = database_files(&path, stamp);
        assert_eq!(files.len(), 3);
        assert_eq!(files.last(), Some(&path));
        for file in &files {
            delete_file(file).unwrap();
            delete_file(file).unwrap();
        }
        assert!(database_files(&path, stamp).is_empty());
        assert!(neighbour.exists());
        std::fs::remove_dir_all(&directory).unwrap();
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
    async fn read_only_rejects_every_write() {
        let path = std::env::temp_dir().join(format!("dbee-ro-{}.db", std::process::id()));
        let other = path.with_extension("other");
        for file in [&path, &other] {
            let _ = std::fs::remove_file(file);
            Connection::open(file)
                .unwrap()
                .execute_batch("CREATE TABLE t (n INTEGER PRIMARY KEY)")
                .unwrap();
        }
        let driver = SqliteDriver::open(&path, true).unwrap();
        let context = ExecutionContext::default();
        let page = PageRequest::default();
        run(
            &driver,
            &format!("ATTACH '{}' AS other", other.display()),
            page,
        )
        .await;
        for sql in [
            "INSERT INTO t VALUES (1)",
            "DROP TABLE t",
            "INSERT INTO other.t VALUES (1)",
        ] {
            let outcome = driver.execute(sql, &[], page, &context).await;
            assert_eq!(outcome, Err(Error::ReadOnly), "{sql}");
        }
        let changes = ChangeSet {
            table: table("t"),
            changes: vec![RowChange::Insert {
                values: vec![int("n", 1)],
            }],
        };
        assert_eq!(
            driver.apply_changes(&changes, &context).await,
            Err(Error::ReadOnly)
        );
        driver.close().await.unwrap();
        std::fs::remove_file(path).unwrap();
        std::fs::remove_file(other).unwrap();
    }

    #[tokio::test]
    async fn metadata_is_cached_until_refreshed() {
        let driver = driver(
            "CREATE TABLE gone (n); CREATE VIEW broken AS SELECT n FROM gone;
             DROP TABLE gone; CREATE TABLE t (id INTEGER, name TEXT)",
        );
        let context = ExecutionContext::default();
        let cache = dbee_core::MetadataCache::default();
        let names = |metadata: &dbee_core::Metadata| -> Vec<(String, usize)> {
            metadata
                .tables
                .iter()
                .map(|entry| (entry.table.name.clone(), entry.columns.len()))
                .collect()
        };
        let first = cache.get(&driver, &context).await.unwrap();
        assert!(first.schemas.contains(&"main".into()));
        assert_eq!(names(&first), [("broken".into(), 0), ("t".into(), 2)]);

        run(&driver, "CREATE TABLE u (n)", PageRequest::default()).await;
        let cached = cache.get(&driver, &context).await.unwrap();
        assert_eq!(cached, first);
        let fresh = cache.refresh(&driver, &context).await.unwrap();
        assert_eq!(fresh.tables.len(), 3);
        assert_eq!(cache.get(&driver, &context).await.unwrap(), fresh);

        let cut = driver
            .worker
            .run(&context, |connection| {
                crate::schema::metadata(connection, 1)
            })
            .await
            .unwrap();
        assert!(cut.truncated);
        assert_eq!(names(&cut), [("broken".into(), 0), ("t".into(), 1)]);
    }

    #[tokio::test]
    async fn exports_every_row_of_queries_and_tables() {
        use dbee_core::{ExportFormat, ExportSource, Filter, TableQuery};

        let driver = driver(
            "CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT);
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n LIMIT 20000)
             INSERT INTO t SELECT i, NULL FROM n",
        );
        let context = ExecutionContext::with_timeout(None);
        let path = std::env::temp_dir().join(format!("dbee-rows-{}.csv", std::process::id()));
        let export = async |source| {
            driver
                .export(&source, ExportFormat::Csv, &path, &context)
                .await
        };
        let query = |sql: &str| ExportSource::Query { sql: sql.into() };

        assert_eq!(export(query("SELECT * FROM t")).await, Ok(20_000));
        let table = ExportSource::Table {
            query: TableQuery {
                table: table("t"),
                filters: vec![Filter {
                    column: "id".into(),
                    condition: dbee_core::Condition::LessOrEqual(Value::Int(2)),
                }],
                mode: Default::default(),
                sort: Vec::new(),
            },
        };
        assert_eq!(export(table).await, Ok(2));
        let written = std::fs::read_to_string(&path).unwrap();
        assert_eq!(written, "id,name\r\n1,\r\n2,\r\n");

        for sql in ["DELETE FROM t", "DELETE FROM t RETURNING id", "BEGIN"] {
            let refused = export(query(sql)).await;
            assert!(matches!(refused, Err(Error::InvalidInput { .. })), "{sql}");
        }
        let failing = "SELECT CASE WHEN id < 100 THEN id ELSE abs(-9223372036854775808) END FROM t";
        assert!(export(query(failing)).await.is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), written);
        std::fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    async fn imports_all_rows_or_none() {
        use dbee_core::CsvImport;

        let driver =
            driver("CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT NOT NULL, raw BLOB)");
        let context = ExecutionContext::default();
        let page = PageRequest::default();
        let path = std::env::temp_dir().join(format!("dbee-import-{}.csv", std::process::id()));
        let import = CsvImport {
            table: table("t"),
            columns: vec![Some("name".into()), None, Some("raw".into())],
            header: true,
        };
        let load = async |text: &str| {
            std::fs::write(&path, text).unwrap();
            driver.import_csv(&import, &path, &context).await
        };

        let good = "n,skipped,r\n\"a\nb\",x,\\x00ff\n\n\"\",x,\n";
        assert_eq!(load(good).await, Ok(2));
        let stored = run(&driver, "SELECT name, raw FROM t ORDER BY id", page).await;
        assert_eq!(
            stored.rows,
            [
                [Value::Text("a\nb".into()), Value::Bytes(vec![0, 255])],
                [Value::Text(String::new()), Value::Null],
            ]
        );

        // The third line breaks a constraint, then has too few fields.
        for bad in ["n,s,r\nc,x,\n,x,\n", "n,s,r\nc,x,\nd\n"] {
            let outcome = load(bad).await;
            assert!(
                matches!(outcome, Err(Error::ImportRow { line: 3, .. })),
                "{outcome:?}"
            );
        }
        context.cancellation.cancel();
        assert!(load(good).await.is_err());
        let after = ExecutionContext::default();
        assert_eq!(
            driver.transaction_state(&after).await.unwrap(),
            TransactionState::Idle
        );
        let count = run(&driver, "SELECT count(*) FROM t", page).await;
        assert_eq!(count.rows[0], [Value::Int(2)]);
        std::fs::remove_file(path).unwrap();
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

    async fn run(driver: &SqliteDriver, sql: &str, page: PageRequest) -> dbee_core::ResultPage {
        driver
            .execute(sql, &[], page, &ExecutionContext::default())
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn named_parameters_are_bound_not_spliced() {
        use std::collections::BTreeMap;

        let driver = driver("");
        let context = ExecutionContext::default();
        let page = PageRequest::default();
        run(
            &driver,
            "CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT)",
            page,
        )
        .await;
        run(&driver, "INSERT INTO t VALUES (1, 'Ana'), (2, 'Bo')", page).await;
        let values = BTreeMap::from([
            ("id".to_owned(), "2".to_owned()),
            ("name".to_owned(), "x'); DROP TABLE t; --".to_owned()),
        ]);
        let bind = |sql| {
            dbee_core::SqlDialect::Sqlite
                .bind_parameters(sql, &values)
                .unwrap()
        };

        // Text is compared with the integer column, as typed in a filter.
        let (sql, params) = bind("SELECT name FROM t WHERE id = :id");
        let read = driver.execute(&sql, &params, page, &context).await.unwrap();
        assert_eq!(read.rows, [[Value::Text("Bo".into())]]);

        let (sql, params) = bind("UPDATE t SET name = :name WHERE id = :id");
        let wrote = driver.execute(&sql, &params, page, &context).await.unwrap();
        assert_eq!(wrote.rows_affected, Some(1));
        let names = run(&driver, "SELECT name FROM t ORDER BY id", page).await;
        assert_eq!(names.rows[1], [Value::Text("x'); DROP TABLE t; --".into())]);

        // A missing value never becomes NULL.
        let missing = driver.execute("SELECT ?1", &[], page, &context).await;
        assert!(missing.is_err());
        driver.close().await.unwrap();
    }

    #[tokio::test]
    async fn decodes_every_storage_class_and_pages_reads() {
        let driver = driver("");
        let result = run(
            &driver,
            "SELECT NULL, 9223372036854775807, 1.5, 'é', x'00ff', CAST(x'ff' AS TEXT)",
            PageRequest::default(),
        )
        .await;
        assert_eq!(
            result.rows[0],
            [
                Value::Null,
                Value::Int(i64::MAX),
                Value::Float(1.5),
                Value::Text("é".into()),
                Value::Bytes(vec![0, 255]),
                Value::Bytes(vec![255]),
            ]
        );
        assert_eq!(result.rows_affected, None);

        let three = "VALUES (1), (2), (3)";
        let first = run(&driver, three, PageRequest::new(0, 2)).await;
        assert_eq!((first.rows.len(), first.has_more), (2, true));
        let last = run(&driver, three, PageRequest::new(2, 2)).await;
        assert_eq!(
            (last.rows, last.has_more),
            (vec![vec![Value::Int(3)]], false)
        );
    }

    #[tokio::test]
    async fn writes_complete_once_and_report_changes() {
        let driver = driver("CREATE TABLE t (n INTEGER)");
        let page = PageRequest::new(0, 1);
        let inserted = run(
            &driver,
            "INSERT INTO t VALUES (1), (2), (3) RETURNING n",
            page,
        )
        .await;
        // Only one row is shown, but all are written and no second page is offered.
        assert_eq!(inserted.rows.len(), 1);
        assert_eq!(
            (inserted.has_more, inserted.rows_affected),
            (false, Some(3))
        );
        let count = run(&driver, "SELECT count(*) FROM t", page).await;
        assert_eq!(count.rows[0], [Value::Int(3)]);

        let ddl = run(&driver, "CREATE TABLE u (n)", page).await;
        assert_eq!(ddl.rows_affected, Some(0));
    }

    #[tokio::test]
    async fn a_write_is_kept_only_if_it_affects_the_expected_rows() {
        let driver = driver(
            "CREATE TABLE t (n INTEGER);
             CREATE TABLE log (n INTEGER);
             CREATE TRIGGER logged AFTER DELETE ON t BEGIN INSERT INTO log VALUES (old.n); END;
             INSERT INTO t VALUES (1), (2), (3);",
        );
        let context = ExecutionContext::default();
        let page = PageRequest::default();
        let delete = async |expected| {
            driver
                .execute_expecting(
                    "DELETE FROM t WHERE n > ?1",
                    &[Value::Int(1)],
                    page,
                    expected,
                    &context,
                )
                .await
                .unwrap()
                .rows_affected
        };
        let left = async || {
            let sql = "SELECT (SELECT count(*) FROM t), (SELECT count(*) FROM log)";
            run(&driver, sql, page).await.rows.remove(0)
        };
        let state = async || driver.transaction_state(&context).await.unwrap();

        for expected in [None, Some(1)] {
            assert_eq!(delete(expected).await, Some(2));
            assert_eq!(left().await, [Value::Int(3), Value::Int(0)]);
            assert_eq!(state().await, TransactionState::Idle);
        }

        // Only the statement is undone, not what the transaction had done.
        driver.begin(&context).await.unwrap();
        run(&driver, "INSERT INTO t VALUES (4)", page).await;
        assert_eq!(delete(None).await, Some(3));
        assert_eq!(left().await, [Value::Int(4), Value::Int(0)]);
        assert_eq!(state().await, TransactionState::Active);
        assert_eq!(delete(Some(3)).await, Some(3));
        assert_eq!(state().await, TransactionState::Active);
        driver.rollback(&context).await.unwrap();
        assert_eq!(left().await, [Value::Int(3), Value::Int(0)]);

        assert_eq!(delete(Some(2)).await, Some(2));
        assert_eq!(left().await, [Value::Int(1), Value::Int(2)]);
        assert_eq!(state().await, TransactionState::Idle);
    }

    #[tokio::test]
    async fn counting_that_fails_or_times_out_changes_nothing() {
        let driver = driver(
            "CREATE TABLE t (n INTEGER CHECK (n < 5));
             INSERT INTO t VALUES (1), (2);",
        );
        let context = ExecutionContext::default();
        let page = PageRequest::default();
        let count = async |sql, context: &ExecutionContext| {
            driver
                .execute_expecting(sql, &[], page, None, context)
                .await
        };
        // Takes far longer than the limit, but ends.
        let slow = "UPDATE t SET n = (
            WITH RECURSIVE c(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM c WHERE i < 1000000)
            SELECT count(*) FROM c) * 0";
        let brief = ExecutionContext::with_timeout(Some(std::time::Duration::from_millis(20)));

        assert_eq!(count(slow, &brief).await, Err(Error::Timeout));
        assert_eq!(
            driver.transaction_state(&context).await.unwrap(),
            TransactionState::Idle
        );

        // Interrupting it would make SQLite drop the row added before.
        driver.begin(&context).await.unwrap();
        run(&driver, "INSERT INTO t VALUES (3)", page).await;
        assert_eq!(count(slow, &brief).await, Err(Error::Timeout));
        let broken = count("UPDATE t SET n = n + 3", &context).await;
        assert!(matches!(broken, Err(Error::Query { .. })), "{broken:?}");
        assert_eq!(
            driver.transaction_state(&context).await.unwrap(),
            TransactionState::Active
        );
        driver.commit(&context).await.unwrap();
        let rows = run(&driver, "SELECT n FROM t ORDER BY n", page).await.rows;
        assert_eq!(rows, [[Value::Int(1)], [Value::Int(2)], [Value::Int(3)]]);
    }

    #[tokio::test]
    async fn rejects_several_statements_and_parameters() {
        let driver = driver("CREATE TABLE t (n); INSERT INTO t VALUES (1)");
        let context = ExecutionContext::default();
        let run_one = async |sql: &str| {
            driver
                .execute(sql, &[], PageRequest::default(), &context)
                .await
        };
        // The second of the last pair cannot compile until the first has run.
        for sql in [
            "SELECT 1; DELETE FROM t",
            "CREATE TABLE u (n); INSERT INTO u VALUES (1)",
        ] {
            assert_eq!(run_one(sql).await, Err(Error::MultipleStatements), "{sql}");
        }
        let unbound = run_one("DELETE FROM t WHERE n = ?").await;
        assert!(matches!(unbound, Err(Error::Query { .. })));
        // Refused, so it can still be created; what trails it is not another one.
        assert!(run_one("CREATE TABLE u (n); -- done\n;").await.is_ok());
        let count = run(&driver, "SELECT count(*) FROM t", PageRequest::default()).await;
        assert_eq!(count.rows[0], [Value::Int(1)]);
    }

    #[tokio::test]
    async fn a_script_runs_in_order_until_one_fails() {
        let driver = driver("");
        let context = ExecutionContext::default();
        let none = std::collections::BTreeMap::new();
        let mut ran = Vec::new();
        let script = "CREATE TABLE t (n); INSERT INTO t VALUES (1), (2);
            CREATE TRIGGER g AFTER INSERT ON t BEGIN DELETE FROM t WHERE n = 1; END;
            INSERT INTO t VALUES (3); SELECT n FROM t ORDER BY n; UPDATE t SET n = n + 1";
        let bound = driver.dialect().bind_script(script, &none).unwrap();
        let outcome = run_script(&driver, &bound, 10, &context, |run| {
            ran.push((run.index, run.rows_affected.unwrap_or_default()));
        })
        .await;
        assert_eq!(outcome.failure, None);
        assert_eq!(ran.len(), 6);
        assert_eq!((ran[1], ran[5]), ((1, 2), (5, 2)));
        let (index, result) = outcome.result.unwrap();
        assert_eq!(index, 4);
        assert_eq!(result.rows, [[Value::Int(2)], [Value::Int(3)]]);

        // What ran before is kept, and the transaction waits for the user.
        let script = "INSERT INTO t VALUES (9); SELECT 7; BEGIN; DELETE FROM t;
            SELECT nothing; COMMIT; DROP TABLE t";
        let bound = driver.dialect().bind_script(script, &none).unwrap();
        let outcome = run_script(&driver, &bound, 10, &context, |_| {}).await;
        assert!(matches!(outcome.failure, Some((4, Error::Query { .. }))));
        assert_eq!(outcome.result.unwrap().1.rows, [[Value::Int(7)]]);
        assert_eq!(
            driver.transaction_state(&context).await.unwrap(),
            TransactionState::Active
        );
        driver.rollback(&context).await.unwrap();
        let count = run(&driver, "SELECT count(*) FROM t", PageRequest::default()).await;
        assert_eq!(count.rows[0], [Value::Int(3)]);
    }

    #[tokio::test]
    async fn cancelling_a_script_stops_what_is_left() {
        let driver = driver("CREATE TABLE t (n)");
        let context = ExecutionContext::default();
        let none = std::collections::BTreeMap::new();
        let script = "INSERT INTO t VALUES (1); INSERT INTO t VALUES (2)";
        let bound = driver.dialect().bind_script(script, &none).unwrap();
        // Cancelled between the two.
        let token = context.cancellation.clone();
        let outcome = run_script(&driver, &bound, 10, &context, |_| token.cancel()).await;
        assert_eq!(outcome.failure, Some((1, Error::Cancelled)));
        let count = run(&driver, "SELECT count(*) FROM t", PageRequest::default()).await;
        assert_eq!(count.rows[0], [Value::Int(1)]);
    }

    #[tokio::test]
    async fn runs_without_a_time_limit() {
        let driver = driver("");
        let context = ExecutionContext::with_timeout(None);
        driver.ping(&context).await.unwrap();
    }

    #[tokio::test]
    async fn cancelling_stops_a_running_query() {
        let driver = driver("");
        let context = ExecutionContext::default();
        let token = context.cancellation.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(50));
            token.cancel();
        });
        let endless = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n)
                       SELECT count(*) FROM n";
        let outcome = driver
            .execute(endless, &[], PageRequest::default(), &context)
            .await;
        assert_eq!(outcome, Err(Error::Cancelled));
        driver.ping(&ExecutionContext::default()).await.unwrap();
    }

    #[tokio::test]
    async fn each_tab_has_its_own_transaction_and_closing_ends_it() {
        let path = std::env::temp_dir().join(format!("dbee-tx-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        Connection::open(&path)
            .unwrap()
            .execute_batch("CREATE TABLE t (n)")
            .unwrap();
        let first = SqliteDriver::open(&path, false).unwrap();
        let second = SqliteDriver::open(&path, false).unwrap();
        let context = ExecutionContext::default();
        let page = PageRequest::default();
        let count = "SELECT count(*) FROM t";

        assert!(first.commit(&context).await.is_err());
        first.rollback(&context).await.unwrap();
        first.begin(&context).await.unwrap();
        assert!(first.begin(&context).await.is_err());
        run(&first, "INSERT INTO t VALUES (1)", page).await;
        assert_eq!(
            second.transaction_state(&context).await.unwrap(),
            TransactionState::Idle
        );
        assert_eq!(run(&second, count, page).await.rows[0], [Value::Int(0)]);
        first.commit(&context).await.unwrap();
        assert_eq!(run(&second, count, page).await.rows[0], [Value::Int(1)]);

        // Typed by hand, then the tab is closed.
        run(&first, "BEGIN", page).await;
        run(&first, "DELETE FROM t", page).await;
        assert_eq!(
            first.transaction_state(&context).await.unwrap(),
            TransactionState::Active
        );
        first.close().await.unwrap();
        assert_eq!(run(&second, count, page).await.rows[0], [Value::Int(1)]);
        run(&second, "INSERT INTO t VALUES (2)", page).await;
        second.close().await.unwrap();
        std::fs::remove_file(path).unwrap();
    }

    fn int(column: &str, value: i64) -> Field {
        Field {
            column: column.into(),
            value: Value::Int(value),
        }
    }

    #[tokio::test]
    async fn changes_apply_together_or_not_at_all() {
        let driver = driver(
            "CREATE TABLE t (id INTEGER PRIMARY KEY, n INTEGER NOT NULL);
             INSERT INTO t VALUES (1, 10), (2, 20)",
        );
        let context = ExecutionContext::default();
        let page = PageRequest::default();
        let total = "SELECT sum(n) FROM t";
        let set = |changes| ChangeSet {
            table: table("t"),
            changes,
        };
        let update_from = |id, old, n| RowChange::Update {
            key: vec![int("id", id)],
            original: vec![int("n", old)],
            values: vec![int("n", n)],
        };

        let good = set(vec![
            update_from(1, 10, 11),
            RowChange::Delete {
                key: vec![int("id", 2)],
                original: vec![int("n", 20)],
            },
            RowChange::Insert {
                values: vec![int("n", 5)],
            },
        ]);
        assert_eq!(driver.plan_changes(&good, &context).await.unwrap().len(), 3);
        assert_eq!(run(&driver, total, page).await.rows[0], [Value::Int(30)]);
        assert_eq!(driver.apply_changes(&good, &context).await.unwrap(), 3);
        assert_eq!(run(&driver, total, page).await.rows[0], [Value::Int(16)]);

        let gone = set(vec![update_from(1, 11, 99), update_from(404, 0, 1)]);
        assert_eq!(
            driver.apply_changes(&gone, &context).await,
            Err(Error::RowMismatch)
        );
        // Someone else changed the row since it was loaded.
        let stale = set(vec![update_from(1, 10, 99)]);
        assert_eq!(
            driver.apply_changes(&stale, &context).await,
            Err(Error::RowMismatch)
        );
        let broken = set(vec![
            update_from(1, 11, 99),
            RowChange::Insert { values: vec![] },
        ]);
        assert!(driver.apply_changes(&broken, &context).await.is_err());
        assert_eq!(run(&driver, total, page).await.rows[0], [Value::Int(16)]);
        assert_eq!(
            driver.transaction_state(&context).await.unwrap(),
            TransactionState::Idle
        );

        // Inside a transaction the user still decides.
        driver.begin(&context).await.unwrap();
        driver
            .apply_changes(&set(vec![update_from(1, 11, 100)]), &context)
            .await
            .unwrap();
        driver.rollback(&context).await.unwrap();
        assert_eq!(run(&driver, total, page).await.rows[0], [Value::Int(16)]);
    }

    #[tokio::test]
    async fn counts_the_rows_that_match() {
        use dbee_core::{Condition, Filter, MatchMode, TableQuery};

        let driver = driver(
            "CREATE TABLE t (id INTEGER PRIMARY KEY, n INTEGER);
             INSERT INTO t VALUES (1, 5), (2, 10), (3, 10), (4, NULL)",
        );
        let context = ExecutionContext::default();
        let count = async |filters: Vec<Filter>| {
            let query = TableQuery {
                table: table("t"),
                filters,
                mode: MatchMode::All,
                sort: Vec::new(),
            };
            driver.count_table(&query, &context).await
        };
        assert_eq!(count(vec![]).await.unwrap(), 4);
        let ten = Filter {
            column: "n".into(),
            condition: Condition::Equals(Value::Text("10".into())),
        };
        assert_eq!(count(vec![ten]).await.unwrap(), 2);
        let unknown = Filter {
            column: "nope".into(),
            condition: Condition::IsNull,
        };
        assert!(count(vec![unknown]).await.is_err());
    }

    #[tokio::test]
    async fn filters_and_sorts_a_table() {
        use dbee_core::{Condition, Filter, MatchMode, Sort, TableQuery};

        let driver = driver(
            "CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT, n INTEGER);
             INSERT INTO t VALUES (1, 'Ana', 5), (2, 'a%b', 10), (3, NULL, 10), (4, 'bob', NULL)",
        );
        let context = ExecutionContext::default();
        let ids = async |filters: Vec<(&str, Condition)>, page| {
            let query = TableQuery {
                table: table("t"),
                filters: filters
                    .into_iter()
                    .map(|(column, condition)| Filter {
                        column: column.into(),
                        condition,
                    })
                    .collect(),
                mode: MatchMode::All,
                sort: vec![Sort {
                    column: "n".into(),
                    descending: true,
                }],
            };
            let result = driver.query_table(&query, page, &context).await.unwrap();
            let ids: Vec<_> = result.rows.iter().map(|row| row[0].clone()).collect();
            (ids, result.has_more)
        };
        let ints = |ids: &[i64]| ids.iter().copied().map(Value::Int).collect::<Vec<_>>();
        let all = PageRequest::default();
        let ten = Value::Text("10".into());

        assert_eq!(
            ids(vec![], PageRequest::new(0, 2)).await,
            (ints(&[2, 3]), true)
        );
        assert_eq!(
            ids(vec![], PageRequest::new(2, 2)).await,
            (ints(&[1, 4]), false)
        );
        let equal = vec![("n", Condition::Equals(ten.clone()))];
        assert_eq!(ids(equal, all).await.0, ints(&[2, 3]));
        let different = vec![("n", Condition::NotEquals(ten))];
        assert_eq!(ids(different, all).await.0, ints(&[1, 4]));
        let literal = vec![("name", Condition::Contains("%".into()))];
        assert_eq!(ids(literal, all).await.0, ints(&[2]));
        let both = vec![
            ("name", Condition::StartsWith("a".into())),
            ("n", Condition::LessThan(Value::Int(10))),
        ];
        assert_eq!(ids(both, all).await.0, ints(&[1]));
        let listed = vec![("id", Condition::In(ints(&[1, 4])))];
        assert_eq!(ids(listed, all).await.0, ints(&[1, 4]));
        assert_eq!(
            ids(vec![("name", Condition::IsNull)], all).await.0,
            ints(&[3])
        );
    }

    #[tokio::test]
    async fn search_ignores_case_beyond_ascii_and_can_match_any() {
        use dbee_core::{Condition, Filter, MatchMode, TableQuery};

        let driver = driver(
            "CREATE TABLE t (name TEXT, n INTEGER);
             INSERT INTO t VALUES ('JOSÉ', 1), ('Ñandú', 2), ('ana', 305), (NULL, 4)",
        );
        let filter = |column: &str, text: &str| Filter {
            column: column.into(),
            condition: Condition::Contains(text.into()),
        };
        let query = TableQuery {
            table: table("t"),
            filters: vec![
                filter("name", "josé"),
                filter("name", "ÑAND"),
                filter("n", "30"),
            ],
            mode: MatchMode::Any,
            sort: Vec::new(),
        };
        let result = driver
            .query_table(&query, PageRequest::default(), &ExecutionContext::default())
            .await
            .unwrap();
        assert_eq!(result.rows.len(), 3);
    }
}
