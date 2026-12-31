//! Files the user picks: to fill a cell, or to save an image in.

use std::{fs::File, io::Read, path::Path};

use dbee_core::{Error, Result};
use tauri::{
    AppHandle, Manager,
    ipc::{InvokeBody, Request},
};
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

// A diagram of the largest schema, the largest image, rendered at twice its size
// stays below it.
const MAX_IMAGE_BYTES: usize = 64 * 1024 * 1024;

// Bytes come as the raw body, not as a list of numbers, and the format and
// the suggested name in headers. The path is picked here, so the interface cannot write anywhere.
/// Saves an image where the user picks. False if dismissed.
#[tauri::command]
pub(crate) async fn save_image(app: AppHandle, request: Request<'_>) -> Result<bool> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(invalid_image());
    };
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(invalid_image());
    }
    let header = |name| {
        let value = request.headers().get(name)?;
        value.to_str().ok()
    };
    let extension = match header("x-format") {
        Some("svg") => "svg",
        Some("png") => "png",
        _ => return Err(invalid_image()),
    };
    let name = header("x-name")
        .filter(|name| is_plain(name))
        .ok_or_else(invalid_image)?
        .to_owned();
    let bytes = bytes.clone();
    blocking(move || {
        let mut dialog = app
            .dialog()
            .file()
            .set_file_name(format!("{name}.{extension}"))
            .add_filter(extension.to_uppercase(), &[extension]);
        if let Some(window) = app.get_webview_window("main") {
            dialog = dialog.set_parent(&window);
        }
        let Some(file) = dialog.blocking_save_file() else {
            return Ok(false);
        };
        let path = file.into_path().map_err(|_| unwritable())?;
        std::fs::write(path, bytes).map_err(|_| unwritable())?;
        Ok(true)
    })
    .await
}

// Whether a name cannot lead to another folder or hide its extension.
fn is_plain(name: &str) -> bool {
    (1..=80).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn invalid_image() -> Error {
    Error::InvalidInput {
        message: "the image is not valid".into(),
    }
}

fn unwritable() -> Error {
    Error::InvalidInput {
        message: "the file could not be written".into(),
    }
}

fn unreadable() -> Error {
    Error::InvalidInput {
        message: "the file could not be read".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_BYTES, is_plain, read};

    #[test]
    fn suggested_names_stay_in_their_folder() {
        assert!(is_plain("sales-2026"));
        for name in ["", "..", "a/b", "a\\b", "a.exe", "ñ", &"a".repeat(81)] {
            assert!(!is_plain(name), "{name}");
        }
    }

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
