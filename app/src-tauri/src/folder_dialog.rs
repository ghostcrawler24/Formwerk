//! The folder dialog of `BackendClient`: the native dialog of the operating system,
//! through Tauri's dialog plugin. It is the only place that asks the user for a folder,
//! so a test can replace it in one spot: in a debug build, the end-to-end test sets the
//! folder every dialog answers with ([`TestOverrides`]).

use std::path::PathBuf;

use tauri::{Manager, Window};
use tauri_plugin_dialog::DialogExt;

use crate::TestOverrides;

/// Asks the user for a folder with the native dialog titled `title`, modal on `window`;
/// `None` if the user cancelled. The dialog blocks until the user answers, so it must not
/// run on the main thread. With [`TestOverrides::picked_folder`], that folder is the
/// answer and no dialog appears.
pub fn pick_folder(window: &Window, title: &str) -> Option<PathBuf> {
    if let Some(folder) = &window.state::<TestOverrides>().picked_folder {
        return Some(folder.clone());
    }
    window
        .dialog()
        .file()
        .set_parent(window)
        .set_title(title)
        .blocking_pick_folder()
        .and_then(|folder| folder.into_path().ok())
}
