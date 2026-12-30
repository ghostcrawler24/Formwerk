//! Project creation: the kernel turns an empty folder into a new project of
//! `project.json`, `storeys.json`, `branch-codes.json` without codes, the standard set of CAD
//! Attributes under `cad/`, the floor plan View of its Storey under `views/` and
//! `id-counters.json` with the counters of their IDs. Git is not part of the kernel.

use std::collections::hash_map::RandomState;
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::path::Path;

use serde::Serialize;

use crate::cad_attributes::standard_set_records;
use crate::floor_plan_view::new_floor_plan_view;
use crate::id_counters::IdAssignment;
use crate::representation::{DEFAULT_STOREY_HEIGHT, require_directory};
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::writing::{format_project_record, write_new_project_record};
use crate::{ProjectKernelError, ProjectSnapshot, format_project_record_path, load_project};

/// ID and name of the one Storey of a new project.
const GROUND_STOREY: &str = "storey-ground";
const GROUND_NAME: &str = "Erdgeschoss";

/// Creates a new project in the empty folder `folder` and returns it as loaded
/// from there.
///
/// `project.json` takes the folder name as project name and derives the project
/// ID from it, with a random ending, so that another project in a folder of the same name
/// has another ID; `storeys.json` holds the one Storey `storey-ground` „Erdgeschoss“
/// at elevation 0.0 with the Storey height 3.0. The standard set of CAD Attributes goes to
/// `cad/` and the floor plan View of the Storey (#577) to `views/view-001/`, with IDs given
/// out through `id-counters.json`. A folder with any entry is
/// rejected before anything is written, so a project never mixes with foreign
/// files.
pub fn create_project(folder: impl AsRef<Path>) -> Result<ProjectSnapshot, ProjectKernelError> {
    let folder = folder.as_ref();
    let read_error = |source| ProjectKernelError::ReadPath {
        path: folder.to_path_buf(),
        source,
    };

    require_directory(folder)?;
    if let Some(entry) = fs::read_dir(folder).map_err(read_error)?.next() {
        entry.map_err(read_error)?;
        return Err(ProjectKernelError::DirectoryNotEmpty {
            path: folder.to_path_buf(),
        });
    }

    let name = folder_name(folder).map_err(read_error)?;
    let records = [
        (
            "project.json",
            format_project_record(&ProjectJson {
                id: project_id(&name),
                record_schema_version: RECORD_SCHEMA_VERSION,
                record_type: "formwerkProject",
                name: &name,
            }),
        ),
        (
            "storeys.json",
            format_project_record(&StoreyCollectionJson {
                record_schema_version: RECORD_SCHEMA_VERSION,
                record_type: "storeyCollection",
                storeys: [StoreyJson {
                    id: GROUND_STOREY,
                    name: GROUND_NAME,
                    elevation: 0.0,
                    height: DEFAULT_STOREY_HEIGHT,
                }],
            }),
        ),
        (
            "branch-codes.json",
            crate::branch_codes::new_record_text(&Default::default()),
        ),
    ];
    for (relative_path, text) in &records {
        write_new_project_record(folder, relative_path, text)?;
    }

    let snapshot = load_project(folder)?;
    let mut ids = IdAssignment::new(&snapshot);
    let mut new_records = standard_set_records(&snapshot, &mut ids, true);
    new_records.push(new_floor_plan_view(
        &snapshot,
        &mut ids,
        GROUND_STOREY,
        GROUND_NAME,
    ));
    for record in new_records.iter().chain(ids.changed_record().iter()) {
        let text = record.after().expect("a new project only creates records");
        write_new_project_record(folder, &format_project_record_path(record.path()), text)?;
    }

    load_project(folder)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectJson<'a> {
    id: String,
    record_schema_version: i64,
    #[serde(rename = "type")]
    record_type: &'static str,
    name: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StoreyCollectionJson {
    record_schema_version: i64,
    #[serde(rename = "type")]
    record_type: &'static str,
    storeys: [StoreyJson; 1],
}

#[derive(Serialize)]
struct StoreyJson {
    id: &'static str,
    name: &'static str,
    elevation: f64,
    height: f64,
}

/// Name of the folder as its last path component; `.` and `..` resolve to the
/// folder they stand for. A file system root has no name.
fn folder_name(folder: &Path) -> std::io::Result<String> {
    let name = match folder.file_name() {
        Some(name) => name.to_owned(),
        None => fs::canonicalize(folder)?
            .file_name()
            .map(ToOwned::to_owned)
            .unwrap_or_default(),
    };
    Ok(name.to_string_lossy().into_owned())
}

/// `project-` plus the folder name in lower case, with umlauts and ß transliterated
/// first (ä → ae, ö → oe, ü → ue, ß → ss) and every run of characters other than
/// a–z and 0–9 joined into one `-`, without `-` at either end of the name part; then `-` and
/// six random hex digits. A folder name without any of these characters has no name part.
fn project_id(folder_name: &str) -> String {
    let mut transliterated = String::new();
    for character in folder_name.to_lowercase().chars() {
        match character {
            'ä' => transliterated.push_str("ae"),
            'ö' => transliterated.push_str("oe"),
            'ü' => transliterated.push_str("ue"),
            'ß' => transliterated.push_str("ss"),
            // Combining diaeresis of a decomposed umlaut (a + ◌̈), as macOS may
            // store folder names.
            '\u{308}' if transliterated.ends_with(['a', 'o', 'u']) => transliterated.push('e'),
            _ => transliterated.push(character),
        }
    }
    let words = transliterated
        .split(|character: char| !matches!(character, 'a'..='z' | '0'..='9'))
        .filter(|word| !word.is_empty());
    // Every `RandomState` gets fresh keys, so the hash of nothing with them is a random number
    // (as in `IdRandom`).
    let random = RandomState::new().build_hasher().finish() & 0xff_ffff;
    std::iter::once("project")
        .chain(words)
        .chain([format!("{random:06x}").as_str()])
        .collect::<Vec<_>>()
        .join("-")
}
