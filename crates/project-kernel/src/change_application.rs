//! Applying a change: the one writing operation on an existing project.
//!
//! A change becomes a new project state in memory, built like a loaded project, and is
//! validated there. Only a state without Validation Error is written; a blocked change
//! leaves every file unchanged. An already invalid project therefore accepts no change until
//! its errors are fixed. Validation Warnings never block.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::representation::ProjectRecord;
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::writing::{format_project_record, write_new_project_record};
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

/// Result of [`apply_change`].
#[derive(Debug, Clone, PartialEq)]
pub struct ChangeOutcome {
    status: ChangeStatus,
    report: ValidationReport,
    written_paths: Vec<PathBuf>,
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

    /// Project Records written, relative to the project folder and joined with `/`. Empty
    /// when blocked.
    pub fn written_paths(&self) -> &[PathBuf] {
        &self.written_paths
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
    let (entity_id, relative_path, text) = match change {
        ProjectChange::CreateWall(wall) => new_wall_record(&snapshot, wall),
    };

    let record = ProjectRecord::new(PathBuf::from(&relative_path), text);
    let report = validate_project(&snapshot.with_record(record.clone()));
    if !report.is_success() {
        return Ok(ChangeOutcome {
            status: ChangeStatus::Blocked,
            report,
            written_paths: Vec::new(),
            new_entity_ids: Vec::new(),
        });
    }

    write_new_project_record(snapshot.root(), &relative_path, record.text())?;
    Ok(ChangeOutcome {
        status: ChangeStatus::Accepted,
        report,
        written_paths: vec![PathBuf::from(relative_path)],
        new_entity_ids: vec![entity_id],
    })
}

/// ID, path and text of the object record for `wall`. An unknown Base Storey gives z = 0.0;
/// validation then blocks the wall for its missing Storey. Numbers that are not finite are
/// written as `null`, which validation blocks as well.
fn new_wall_record(snapshot: &ProjectSnapshot, wall: &NewWall) -> (String, String, String) {
    let id = next_wall_id(snapshot);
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
    let relative_path = format!("objects/{id}/object.json");
    (id, relative_path, text)
}

/// `wall-NNN` with at least three digits: one more than the highest number of any Project
/// Entity ID of the form `wall-<digits>`. Gaps are never filled, so the ID of a wall that
/// still exists is never given out again.
fn next_wall_id(snapshot: &ProjectSnapshot) -> String {
    let highest = snapshot
        .index()
        .entities()
        .filter_map(|entry| entry.id().strip_prefix("wall-"))
        .filter(|digits| !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
        .filter_map(|digits| digits.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    format!("wall-{:03}", highest.saturating_add(1))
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
