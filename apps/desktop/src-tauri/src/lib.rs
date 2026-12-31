//! Tauri shell of dbee: commands, state and wiring. Business logic lives in `crates/`.

mod ai;
mod analysis;
mod commands;
mod connect;
mod conversations;
mod descriptions;
mod docker;
mod files;
mod local;
#[cfg(target_os = "macos")]
mod menu;
mod redis;
mod removal;
mod session;
mod sql;
mod sqlite;
mod state;
mod updater;

#[cfg(test)]
mod bindings;
mod changes;
#[cfg(test)]
mod permissions;

use tauri::Manager;

/// Builds and runs the desktop application until it exits.
///
/// # Errors
///
/// Returns an error if Tauri cannot start the application.
pub fn run() -> tauri::Result<()> {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.menu(menu::build).on_menu_event(menu::handle);
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updater::Found::default())
        .setup(|app| {
            let directory = app.path().app_data_dir()?;
            app.manage(state::AppState::open(&directory)?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_connections,
            commands::save_connection,
            commands::delete_connection,
            commands::import_connection,
            commands::saved_secrets,
            commands::test_connection,
            commands::cancel_operation,
            commands::list_history,
            commands::clear_history,
            commands::list_saved_queries,
            commands::save_query,
            commands::delete_saved_query,
            commands::diagram_positions,
            commands::save_diagram_positions,
            session::open_session,
            session::close_session,
            sql::execute,
            sql::execute_script,
            sql::read_query,
            sql::statement_parameters,
            sql::query_table,
            sql::count_table,
            sql::export_rows,
            sql::export_query,
            sql::import_csv,
            sql::csv_sample,
            sql::plan_changes,
            sql::apply_changes,
            descriptions::plan_description,
            descriptions::save_description,
            sql::list_databases,
            sql::list_schemas,
            sql::current_schema,
            sql::set_schema,
            sql::list_tables,
            sql::describe_table,
            sql::referencing_keys,
            sql::diagram,
            sql::row_key,
            files::pick_cell_file,
            files::save_image,
            sql::metadata,
            sql::transaction_state,
            sql::begin_transaction,
            sql::commit_transaction,
            sql::rollback_transaction,
            redis::scan_keys,
            redis::read_value,
            redis::edit_value,
            redis::create_key,
            redis::delete_key,
            redis::count_databases,
            redis::key_ttl,
            redis::set_ttl,
            redis::run_command,
            sqlite::create_sqlite_database,
            docker::detect_docker,
            docker::pick_docker_path,
            docker::clear_docker_path,
            docker::docker_image,
            docker::create_docker_database,
            local::list_local_databases,
            docker::start_docker_database,
            docker::stop_docker_database,
            removal::plan_database_removal,
            removal::remove_local_database,
            ai::ai_settings,
            ai::save_ai_key,
            ai::delete_ai_key,
            ai::list_ai_models,
            ai::choose_ai_model,
            ai::ask_ai,
            conversations::list_conversations,
            conversations::list_messages,
            conversations::rename_conversation,
            conversations::set_chart_theme,
            analysis::set_analysis,
            analysis::decide_rows,
            changes::count_change,
            changes::apply_change,
            changes::reject_change,
            conversations::delete_conversation,
            conversations::clear_conversations,
            updater::check_update,
            updater::install_update,
        ])
        .run(tauri::generate_context!())
}
