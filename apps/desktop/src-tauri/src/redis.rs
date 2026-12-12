//! Commands of the Redis sessions.

use std::time::Instant;

use dbee_core::{Error, ExecutionContext, Result, Value};
use dbee_redis::{Command, CommandReply, KeyPage, NewValue, Ttl, ValueEdit, ValuePage};
use tauri::State;

use crate::{session::record, state::AppState};

// Parses a console line, refusing a destructive command not yet confirmed.
fn confirmed_command(line: &str, confirmed: bool) -> Result<Command> {
    let command = Command::parse(line)?;
    match command.destructive() {
        Some(reason) if !confirmed => Err(Error::Unconfirmed { reason, rows: None }),
        _ => Ok(command),
    }
}

#[tauri::command]
pub(crate) async fn scan_keys(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    pattern: Option<String>,
    cursor: Option<String>,
    limit: u32,
) -> Result<KeyPage> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    let driver = session.database.redis()?;
    driver
        .scan_keys(
            pattern.as_deref(),
            cursor.as_deref(),
            limit,
            &running.context,
        )
        .await
}

#[tauri::command]
pub(crate) async fn read_value(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    key: Value,
    cursor: Option<String>,
    limit: u32,
) -> Result<Option<ValuePage>> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    let driver = session.database.redis()?;
    driver
        .read_value(&key, cursor.as_deref(), limit, &running.context)
        .await
}

#[tauri::command]
pub(crate) async fn edit_value(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    key: Value,
    edit: ValueEdit,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, session.settings.query_context());
    let driver = session.database.redis()?;
    driver.edit_value(&key, &edit, &running.context).await
}

#[tauri::command]
pub(crate) async fn create_key(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    key: Value,
    value: NewValue,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, session.settings.query_context());
    let driver = session.database.redis()?;
    driver.create_key(&key, &value, &running.context).await
}

#[tauri::command]
pub(crate) async fn delete_key(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    key: Value,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, session.settings.query_context());
    let driver = session.database.redis()?;
    driver.delete_key(&key, &running.context).await
}

#[tauri::command]
pub(crate) async fn count_databases(
    state: State<'_, AppState>,
    operation: String,
    session: String,
) -> Result<Option<u32>> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    session.database.redis()?.databases(&running.context).await
}

#[tauri::command]
pub(crate) async fn key_ttl(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    key: Value,
) -> Result<Option<Ttl>> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    session.database.redis()?.ttl(&key, &running.context).await
}

#[tauri::command]
pub(crate) async fn set_ttl(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    key: Value,
    seconds: Option<u32>,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, session.settings.query_context());
    let driver = session.database.redis()?;
    driver.set_ttl(&key, seconds, &running.context).await
}

#[tauri::command]
pub(crate) async fn run_command(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    line: String,
    confirmed: bool,
) -> Result<CommandReply> {
    let session = state.session(&session)?;
    let driver = session.database.redis()?;
    let command = confirmed_command(&line, confirmed)?;
    let running = state.begin(&operation, session.settings.query_context());
    let started = Instant::now();
    let outcome = driver.run_command(&command, &running.context).await;
    record(&state, &session, line, started, outcome.is_ok()).await;
    outcome
}

#[cfg(test)]
mod tests {
    use dbee_core::{Destructive, Error};

    use super::confirmed_command;

    #[test]
    fn destructive_commands_wait_for_confirmation() {
        assert_eq!(
            confirmed_command("FLUSHALL", false),
            Err(Error::Unconfirmed {
                reason: Destructive::Truncate,
                rows: None,
            })
        );
        assert!(confirmed_command("FLUSHALL", true).is_ok());
        assert!(confirmed_command("GET a", false).is_ok());
    }
}
