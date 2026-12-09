//! Generates the Tauri build context and a permission for each command.

// Without a permission in `capabilities/`, a command cannot be called.
const COMMANDS: &[&str] = &[
    "list_connections",
    "save_connection",
    "delete_connection",
    "import_connection",
    "saved_secrets",
    "test_connection",
    "cancel_operation",
    "list_history",
    "clear_history",
    "list_saved_queries",
    "save_query",
    "delete_saved_query",
    "open_session",
    "close_session",
    "execute",
    "statement_parameters",
    "query_table",
    "count_table",
    "export_rows",
    "import_csv",
    "csv_sample",
    "plan_changes",
    "apply_changes",
    "list_databases",
    "list_schemas",
    "current_schema",
    "set_schema",
    "list_tables",
    "describe_table",
    "referencing_keys",
    "row_key",
    "pick_cell_file",
    "metadata",
    "transaction_state",
    "begin_transaction",
    "commit_transaction",
    "rollback_transaction",
    "scan_keys",
    "read_value",
    "edit_value",
    "check_update",
    "install_update",
    "create_key",
    "delete_key",
    "count_databases",
    "key_ttl",
    "set_ttl",
    "run_command",
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    Ok(())
}
