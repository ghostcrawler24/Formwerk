//! Reading the text files of the project for the AI (#285): which paths it may name and the
//! text of such a file as the snapshot of the open project holds it (not the disk, so it
//! fits the overview and the check). The check of the path ([`allowed_path`]) is separate
//! from the reading, so the AI Patch (#513) uses it with its own places
//! ([`PATCH_PLACES`]).

use std::path::{Path, PathBuf};

use project_kernel::ProjectSnapshot;

use crate::agent_guide::{GUIDE_FILE, SCHEMA_FOLDER};

/// The largest file the AI gets, in bytes: 256 KB.
pub(crate) const MAX_FILE_BYTES: usize = 256 * 1024;

/// The places of the project folder a path may lie in: single files, and folders with
/// every file below them.
pub(crate) struct Places {
    files: &'static [&'static str],
    folders: &'static [&'static str],
}

/// What `read_project_file` may read: the project and Storey files, the notes for the AI
/// (`AGENTS.md`, #288) and the objects, the CAD files, the Views with their View Overrides, the
/// Saved Views (#595) and the schema.
pub(crate) const READ_PLACES: Places = Places {
    files: &["project.json", "storeys.json", GUIDE_FILE],
    folders: &["objects", "cad", "views", "saved-views", SCHEMA_FOLDER],
};

/// What an AI Patch (#513) may change: the same places without `AGENTS.md`, `schema/` and the
/// Views, their View Overrides and Saved Views, which have commands of their own.
pub(crate) const PATCH_PLACES: Places = Places {
    files: &["project.json", "storeys.json"],
    folders: &["objects", "cad"],
};

impl Places {
    /// The places as a sentence for a message and the description of a tool: „project.json,
    /// storeys.json und Dateien unter objects/ und cad/“.
    pub(crate) fn describe(&self) -> String {
        let folders: Vec<String> = self
            .folders
            .iter()
            .map(|folder| format!("{folder}/"))
            .collect();
        format!(
            "{} und Dateien unter {}",
            self.files.join(", "),
            join_and(&folders)
        )
    }
}

/// `items` as „a, b und c“.
fn join_and(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [only] => only.clone(),
        [head @ .., last] => format!("{} und {last}", head.join(", ")),
    }
}

/// The path `path` of the AI, relative to the project folder, if it lies in `places`:
/// with `/` as separator, `.` and empty parts dropped. Everything else is refused with a
/// message that names the places: other files and folders (`.git/`, `provenance/` …), a
/// path with `..`, an absolute path, an empty one, and a folder itself.
pub(crate) fn allowed_path(path: &str, places: &Places) -> Result<PathBuf, String> {
    let refused = || {
        format!(
            "Pfad „{path}“ ist nicht erlaubt. Erlaubt sind {}; relativ zum Projektordner, \
             ohne „..“.",
            places.describe()
        )
    };
    let path = path.replace('\\', "/");
    let absolute = path.starts_with('/')
        || PathBuf::from(&path).is_absolute()
        || path
            .split('/')
            .next()
            .is_some_and(|first| first.contains(':'));
    if absolute {
        return Err(refused());
    }
    let parts: Vec<&str> = path
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    if parts.contains(&"..") {
        return Err(refused());
    }
    let allowed = match parts.as_slice() {
        [file] => places.files.contains(file),
        [folder, _, ..] => places.folders.contains(folder),
        [] => false,
    };
    if !allowed {
        return Err(refused());
    }
    Ok(parts.iter().collect())
}

/// `relative`, a path [`allowed_path`] gave, joined with `/`, as the AI names it.
pub(crate) fn shown(relative: &Path) -> String {
    relative
        .iter()
        .map(|part| part.to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// The path as the AI sees it from now on (see [`allowed_path`]) and the text of the file
/// `path` in `snapshot`, if `path` lies in [`READ_PLACES`], the file exists there and is at
/// most [`MAX_FILE_BYTES`] long; otherwise a message for the AI. The snapshot holds only
/// the Project Records, so `AGENTS.md` and `schema/` come as Formwerk makes them
/// ([`crate::agent_guide::generated_file`]), not from the disk.
pub(crate) fn read_file(
    snapshot: &ProjectSnapshot,
    path: &str,
) -> Result<(String, String), String> {
    let relative = allowed_path(path, &READ_PLACES)?;
    let shown = shown(&relative);
    let generated = crate::agent_guide::generated_file(&shown);
    let text = match (&generated, snapshot.record(&relative)) {
        (Some(text), _) => text.as_str(),
        (None, Some(record)) => record.text(),
        (None, None) => return Err(not_found(snapshot, &relative)),
    };
    if text.len() > MAX_FILE_BYTES {
        return Err(format!(
            "Datei „{shown}“ ist mit {} KB größer als die Grenze von {} KB und wird nicht \
             gelesen.",
            text.len().div_ceil(1024),
            MAX_FILE_BYTES / 1024
        ));
    }
    Ok((shown, text.to_string()))
}

/// The message for the file `relative` that `snapshot` does not have. If its name names a
/// component of the project, e.g. `objects/window-001/object.json` for a Subblock in the
/// folder of its host, the message says where its file lies.
pub(super) fn not_found(snapshot: &ProjectSnapshot, relative: &Path) -> String {
    let message = format!("Datei „{}“ nicht gefunden.", shown(relative));
    // `objects/<ID>/object.json` names its folder, `objects/<Host-ID>/<ID>.json` its file.
    let id = match relative.file_stem().and_then(|stem| stem.to_str()) {
        Some("object") => relative
            .parent()
            .and_then(Path::file_name)
            .and_then(|name| name.to_str()),
        stem => stem,
    };
    let Some(object) = id.and_then(|id| snapshot.first_object(id)) else {
        return message;
    };
    format!(
        "{message} Das Bauteil {} liegt in {}.",
        object.id(),
        shown(object.record_path())
    )
}
