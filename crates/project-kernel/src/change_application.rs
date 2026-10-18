//! Applying a change: the one writing operation on an existing project.
//!
//! A change becomes a new project state in memory, built like a loaded project, and is
//! validated there. Only a state without Validation Error is written, all of its records or
//! none; a blocked change leaves every file unchanged. An already invalid project therefore
//! accepts no change until its errors are fixed. Validation Warnings never block.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::id_counters::{ID_COUNTERS_RECORD, IdAssignment};
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::writing::{format_project_record, write_changed_records};
use crate::{
    ProjectKernelError, ProjectSnapshot, Storey, ValidationReport, load_project, validate_project,
};

/// A change to a project, one variant per kind of change.
#[derive(Debug, Clone, PartialEq)]
pub enum ProjectChange {
    /// „Wand anlegen“: a new straight wall standing on a Storey.
    CreateWall(NewWall),
}

/// Input of „Wand anlegen“, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct NewWall {
    /// ID of the Base Storey. Its elevation is the z coordinate of both axis points.
    pub base_storey: String,
    /// Start point of the axis in plan, `[x, y]`.
    pub start: [f64; 2],
    /// End point of the axis in plan, `[x, y]`.
    pub end: [f64; 2],
    pub thickness: f64,
    pub height: f64,
}

/// Whether a change reached the project folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeStatus {
    /// The new state has no Validation Error and was written.
    Accepted,
    /// The new state has a Validation Error; no file was changed.
    Blocked,
}

/// A Project Record that a change creates, replaces or deletes, with its text before and
/// after the change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedRecord {
    path: PathBuf,
    before: Option<String>,
    after: Option<String>,
}

impl ChangedRecord {
    /// Path relative to the project folder, joined with `/`.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Text before the change; `None` for a new record.
    pub fn before(&self) -> Option<&str> {
        self.before.as_deref()
    }

    /// Text after the change; `None` for a deleted record.
    pub fn after(&self) -> Option<&str> {
        self.after.as_deref()
    }
}

/// Result of [`apply_change`].
#[derive(Debug, Clone, PartialEq)]
pub struct ChangeOutcome {
    status: ChangeStatus,
    report: ValidationReport,
    changed_records: Vec<ChangedRecord>,
    new_entity_ids: Vec<String>,
}

impl ChangeOutcome {
    pub fn status(&self) -> ChangeStatus {
        self.status
    }

    /// Validation of the project state with the change, whether accepted or blocked.
    pub fn report(&self) -> &ValidationReport {
        &self.report
    }

    /// Every Project Record the change created, replaced or deleted, with its text before
    /// and after; for „Wand anlegen“ the object record, then `id-counters.json`. Empty when
    /// blocked.
    pub fn changed_records(&self) -> &[ChangedRecord] {
        &self.changed_records
    }

    /// IDs assigned to new Project Entities. Empty when blocked, because nothing was created.
    pub fn new_entity_ids(&self) -> &[String] {
        &self.new_entity_ids
    }
}

/// Applies `change` to the project in the folder `project`, as it is on disk now.
///
/// The returned report always describes the project state with the change. An `Err` means the
/// project could not be read or the change could not be written, not that it was blocked.
pub fn apply_change(
    project: impl AsRef<Path>,
    change: &ProjectChange,
) -> Result<ChangeOutcome, ProjectKernelError> {
    let snapshot = load_project(project)?;
    let (new_entity_ids, texts) = match change {
        ProjectChange::CreateWall(wall) => create_wall(&snapshot, wall),
    };
    let changed_records = texts
        .into_iter()
        .map(|(path, after)| ChangedRecord {
            before: snapshot
                .record(&path)
                .map(|record| record.text().to_string()),
            path,
            after,
        })
        .collect::<Vec<_>>();

    let report = validate_project(&snapshot.with_changes(&changed_records));
    if !report.is_success() {
        return Ok(ChangeOutcome {
            status: ChangeStatus::Blocked,
            report,
            changed_records: Vec::new(),
            new_entity_ids: Vec::new(),
        });
    }

    write_changed_records(snapshot.root(), &changed_records)?;
    Ok(ChangeOutcome {
        status: ChangeStatus::Accepted,
        report,
        changed_records,
        new_entity_ids,
    })
}

/// Texts of the Project Records a change leaves, by path relative to the project folder;
/// `None` for a record it deletes.
type RecordTexts = Vec<(PathBuf, Option<String>)>;

/// „Wand anlegen“: the ID of the new wall, its object record and `id-counters.json` with
/// the counter of the ID. An unknown Base Storey gives z = 0.0; validation then blocks the
/// wall for its missing Storey. Numbers that are not finite are written as `null`, which
/// validation blocks as well.
fn create_wall(snapshot: &ProjectSnapshot, wall: &NewWall) -> (Vec<String>, RecordTexts) {
    let mut ids = IdAssignment::new(snapshot);
    let id = ids.next_id("wall");
    let z = snapshot
        .first_storey(&wall.base_storey)
        .map_or(0.0, Storey::elevation);
    let [start_x, start_y] = wall.start;
    let [end_x, end_y] = wall.end;

    let text = format_project_record(&WallRecordJson {
        id: &id,
        record_schema_version: RECORD_SCHEMA_VERSION,
        record_type: "wall",
        role: "block",
        name: "Wand",
        references: WallReferencesJson {
            base_storey: &wall.base_storey,
        },
        placement: WallPlacementJson {
            coordinate_frame: "project",
            axis: [[start_x, start_y, z], [end_x, end_y, z]],
        },
        parameters: WallParametersJson {
            height: wall.height,
            thickness: wall.thickness,
        },
    });
    let mut texts = vec![(
        PathBuf::from(format!("objects/{id}/object.json")),
        Some(text),
    )];
    texts.extend(
        ids.record_text()
            .map(|text| (PathBuf::from(ID_COUNTERS_RECORD), Some(text))),
    );
    (vec![id], texts)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WallRecordJson<'a> {
    id: &'a str,
    record_schema_version: i64,
    #[serde(rename = "type")]
    record_type: &'static str,
    role: &'static str,
    name: &'static str,
    references: WallReferencesJson<'a>,
    placement: WallPlacementJson,
    parameters: WallParametersJson,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WallReferencesJson<'a> {
    base_storey: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WallPlacementJson {
    coordinate_frame: &'static str,
    axis: [[f64; 3]; 2],
}

#[derive(Serialize)]
struct WallParametersJson {
    height: f64,
    thickness: f64,
}
