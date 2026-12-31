//! Commands about the descriptions of tables and columns. PostgreSQL and MySQL
//! hold them as comments, and dbee stores those of SQLite.

use dbee_core::{
    Description, DescriptionChange, ExecutionContext, Result, SqlDriver, TableRef, TableStructure,
};
use dbee_storage::Store;
use tauri::State;

use crate::{commands::with_store, connect::Database, session::Session, state::AppState};

/// The descriptions that dbee stores for the database of `session`: none if it
/// can hold its own.
pub(crate) async fn stored(state: &AppState, session: &Session) -> Result<Vec<Description>> {
    if !matches!(session.database, Database::Sqlite(_)) {
        return Ok(Vec::new());
    }
    let connection = session.connection.clone();
    with_store(state, move |store| store.descriptions(&connection)).await
}

/// The structure of a table with its descriptions, wherever they are.
pub(crate) async fn describe(
    state: &AppState,
    session: &Session,
    table: &TableRef,
    context: &ExecutionContext,
) -> Result<TableStructure> {
    let driver = session.database.sql()?;
    let mut structure = driver.describe_table(table, context).await?;
    structure.add_descriptions(table, &stored(state, session).await?);
    Ok(structure)
}

/// The SQL that saves a description, for the user to approve. `None` if dbee
/// stores it, so that no SQL runs.
#[tauri::command]
pub(crate) async fn plan_description(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    change: DescriptionChange,
) -> Result<Option<String>> {
    let session = state.session(&session)?;
    if matches!(session.database, Database::Sqlite(_)) {
        return Ok(None);
    }
    let running = state.begin(&operation, ExecutionContext::default());
    let driver = session.database.sql()?;
    driver
        .plan_description(&change, &running.context)
        .await
        .map(Some)
}

/// Saves a description. `approved` is the SQL that the user saw.
#[tauri::command]
pub(crate) async fn save_description(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    change: DescriptionChange,
    approved: Option<String>,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, session.settings.query_context());
    save(&state, &session, change, approved, &running.context).await
}

async fn save(
    state: &AppState,
    session: &Session,
    change: DescriptionChange,
    approved: Option<String>,
    context: &ExecutionContext,
) -> Result<()> {
    if let Database::Sqlite(driver) = &session.database {
        change.check_column(&driver.describe_table(&change.table, context).await?)?;
        let connection = session.connection.clone();
        return with_store(state, move |store: &Store| {
            store.save_description(&connection, &change)
        })
        .await;
    }
    // Without approval nothing matches, so nothing runs.
    let approved = approved.unwrap_or_default();
    let driver = session.database.sql()?;
    driver.apply_description(&change, &approved, context).await
}

#[cfg(test)]
mod tests {
    use dbee_core::{ConnectionParams, DescriptionChange, ExecutionContext, MetadataCache};
    use dbee_storage::{ConnectionDraft, ConnectionId};

    use super::{describe, save, stored};
    use crate::{
        connect::{self, Secrets},
        session::{Reader, Session},
        state::AppState,
    };

    #[tokio::test]
    async fn descriptions_of_sqlite_never_reach_its_file() {
        let path = std::env::temp_dir().join(format!("dbee-describe-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let writer = dbee_sqlite::SqliteDriver::create(&path).unwrap();
            let sql = "CREATE TABLE Users (Id INTEGER PRIMARY KEY, name TEXT)";
            let (page, context) = Default::default();
            dbee_core::SqlDriver::execute(&writer, sql, &[], page, &context)
                .await
                .unwrap();
            dbee_core::Driver::close(&writer).await.unwrap();
        }
        let before = std::fs::read(&path).unwrap();
        let settings = ConnectionDraft {
            name: "file".into(),
            color: None,
            environment: None,
            // They are not written to the database, so this does not matter.
            read_only: true,
            params: ConnectionParams::Sqlite { path: path.clone() },
            ssh: None,
            query_timeout_seconds: None,
        };
        let state = AppState::for_tests().unwrap();
        let context = ExecutionContext::default();
        let database = connect::open(
            &settings,
            None,
            true,
            &Secrets::default(),
            &state.known_hosts,
            None,
            &context,
        )
        .await
        .unwrap();
        let session = Session {
            connection: ConnectionId("1".into()),
            settings,
            database,
            metadata: MetadataCache::default(),
            reader: Reader::default(),
        };
        let change = |table: &str, column: Option<&str>, text: &str| DescriptionChange {
            table: dbee_core::TableRef {
                schema: Some("main".into()),
                name: table.into(),
            },
            column: column.map(Into::into),
            description: Some(text.into()),
        };
        let write = |change| save(&state, &session, change, None, &context);
        write(change("Users", None, "Who buys")).await.unwrap();
        write(change("Users", Some("name"), "Full 'name'"))
            .await
            .unwrap();
        assert!(write(change("Users", Some("no"), "x")).await.is_err());
        assert!(write(change("missing", None, "x")).await.is_err());

        // The model writes names in its own way.
        for name in ["Users", "users"] {
            let table = change(name, None, "").table;
            let found = describe(&state, &session, &table, &context).await.unwrap();
            assert_eq!(found.comment.as_deref(), Some("Who buys"));
            let comments: Vec<_> = found.columns.into_iter().map(|c| c.comment).collect();
            assert_eq!(comments, [None, Some("Full 'name'".into())]);
        }
        write(change("Users", None, " ")).await.unwrap();
        assert_eq!(stored(&state, &session).await.unwrap().len(), 1);

        session.database.driver().close().await.unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), before);
        std::fs::remove_file(path).unwrap();
    }
}
