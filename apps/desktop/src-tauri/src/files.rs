//! Files the user picks to fill a cell.

use std::{fs::File, io::Read, path::Path};

use dbee_core::{Error, Result};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::commands::blocking;

// Bytes reach the interface as a list of numbers, several times their size.
const MAX_BYTES: usize = 5 * 1024 * 1024;

// The file is picked here, so the interface cannot ask for any path.
#[tauri::command]
pub(crate) async fn pick_cell_file(app: AppHandle) -> Result<Option<Vec<u8>>> {
    blocking(move || {
        let mut dialog = app.dialog().file();
        if let Some(window) = app.get_webview_window("main") {
            dialog = dialog.set_parent(&window);
        }
        let Some(file) = dialog.blocking_pick_file() else {
            return Ok(None);
        };
        let path = file.into_path().map_err(|_| unreadable())?;
        read(&path).map(Some)
    })
    .await
}

fn read(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    // One byte past the limit tells a larger file apart without reading it all.
    File::open(path)
        .and_then(|file| file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| unreadable())?;
    if bytes.len() > MAX_BYTES {
        return Err(Error::InvalidInput {
            message: "the file is larger than 5 MB".into(),
        });
    }
    Ok(bytes)
}

fn unreadable() -> Error {
    Error::InvalidInput {
        message: "the file could not be read".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_BYTES, read};

    #[test]
    fn files_are_read_whole_or_not_at_all() {
        let path = std::env::temp_dir().join(format!("dbee-cell-{}", std::process::id()));
        std::fs::write(&path, vec![7; MAX_BYTES]).unwrap();
        assert_eq!(read(&path).unwrap().len(), MAX_BYTES);
        std::fs::write(&path, vec![7; MAX_BYTES + 1]).unwrap();
        assert!(read(&path).is_err());
        std::fs::remove_file(&path).unwrap();
        assert!(read(&path).is_err());
    }
}
