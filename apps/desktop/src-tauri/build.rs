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
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    Ok(())
}
