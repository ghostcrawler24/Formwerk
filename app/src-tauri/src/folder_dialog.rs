//! The folder dialog of `BackendClient`: the native dialog of the operating system,
//! through Tauri's dialog plugin. It is the only place that asks the user for a folder,
//! so a test can replace it in one spot.

use std::path::PathBuf;

use tauri::Window;
use tauri_plugin_dialog::DialogExt;

/// Asks the user for a folder with the native dialog titled `title`, modal on `window`;
/// `None` if the user cancelled. The dialog blocks until the user answers, so it must not
/// run on the main thread.
pub fn pick_folder(window: &Window, title: &str) -> Option<PathBuf> {
    window
        .dialog()
        .file()
        .set_parent(window)
        .set_title(title)
        .blocking_pick_folder()
        .and_then(|folder| folder.into_path().ok())
}
