//! Tauri shell of dbee: commands, state and wiring. Business logic lives in `crates/`.

/// Builds and runs the desktop application until it exits.
///
/// # Errors
///
/// Returns an error if Tauri cannot start the application.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default().run(tauri::generate_context!())
}
