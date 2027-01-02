//! Project validation intentionally combines raw Project Record evidence, forgiving
//! representation projections, and Project Index lookups in one deep module.
//!
//! Rule execution order and path-first diagnostic attribution are part of the observable
//! behavior. Warning-only reports remain valid.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::branch_codes::BRANCH_CODES_RECORD;
use crate::cad_attributes::CadAttributeKind;
use crate::cad_validation::{validate_cad_records, validate_object_cad_references};
use crate::checked_objects::CheckedObjects;
use crate::comment_thread::validate_comment_threads;
use crate::component::component_module;
use crate::component_kind::{ComponentKind, ComponentRole};
use crate::floor_plan_view::{
    validate_storeys_have_views, validate_view_of_documentation, validate_view_type,
};
use crate::host_chain::HostChain;
use crate::id_counters::ID_COUNTERS_RECORD;
use crate::id_scheme::{has_id_prefix, is_branch_code, is_branch_id, marks_branch_id};
use crate::merge::{is_merge_log_path, merge_log_warnings};
use crate::note::validate_notes;
use crate::numerical_interpretation::round_coordinate;
use crate::project_settings::validate_project_settings;
use crate::provenance::provenance_warnings;
use crate::record_folder::RECORD_FOLDERS;
use crate::representation::{
    STOREYS_RECORD, block_folder_path, documentation_object_reference, object_host_reference,
    string_field,
};
use crate::saved_view::validate_saved_views;
use crate::view_override::validate_view_overrides;
use crate::{Object3d, ProjectRecord, ProjectSnapshot, format_project_record_path};

pub(crate) const RECORD_SCHEMA_VERSION: i64 = 1;
/// How far a Storey height may be from the distance to the next Storey, in metres.
const STOREY_HEIGHT_TOLERANCE: f64 = 1e-9;

/// Project Records every Formwerk project has, in the order their absence is reported.
pub(crate) const REQUIRED_PROJECT_RECORDS: [&str; 2] = ["project.json", "storeys.json"];
const OBJECT_ROLES: &[&str] = &[
    ComponentRole::Block.record_text(),
    ComponentRole::Subblock.record_text(),
];
/// The code of the Validation Error „Schleife in der Host-Kette“ (ADR 0022): a 3D Object sits
/// in itself through `references.hostRef`, so that no Block carries it.
const HOST_CYCLE: &str = "hostCycle";
/// The code of the Validation Error „Datei im falschen Ordner“ (ADR 0022): the record of a
/// Subblock lies outside the folder of its topmost Block.
const SUBBLOCK_OUTSIDE_BLOCK_FOLDER: &str = "subblockOutsideBlockFolder";
/// The code of the Validation Error „Block mit Host“ (ADR 0022, #642): a 3D Object with the
/// role Block names a host, though only a Subblock sits in one.
const BLOCK_WITH_HOST: &str = "blockWithHost";
/// How far apart in plan two connected wall ends may lie (metres): the tolerance of plan
/// math.
pub(crate) const CONNECTION_TOLERANCE: f64 = crate::plane::TOLERANCE;

/// How often an operation of the kernel validated a state ([`validate_project`]) and how long
/// that took together, for the profile of an action (#491).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ValidationRuns {
    pub count: u32,
    pub duration: Duration,
}

impl ValidationRuns {
    /// The validation of `snapshot` as one more run: [`ValidationReport::after`] the report
    /// `known` of another state of the project, or without one [`validate_project`].
    pub(crate) fn validate(
        &mut self,
        snapshot: &ProjectSnapshot,
        known: Option<&ValidationReport>,
    ) -> ValidationReport {
        let start = Instant::now();
        let report = match known {
            Some(known) => known.after(snapshot),
            None => validate_project(snapshot),
        };
        self.count += 1;
        self.duration += start.elapsed();
        report
    }
}

/// Checks every rule on all of `snapshot`. Where another state of the project is validated
/// already, [`ValidationReport::after`] gives the same report with fewer checks.
pub fn validate_project(snapshot: &ProjectSnapshot) -> ValidationReport {
    report_of(snapshot, CheckedObjects::of(snapshot))
}

/// The report of `snapshot`, whose 3D Objects have the checks `objects`: these and the rules of
/// everything else, which always run on the whole project. They look at whole lists or at the
/// few records that are no 3D Object.
fn report_of(snapshot: &ProjectSnapshot, objects: CheckedObjects) -> ValidationReport {
    let mut diagnostics = Vec::new();

    for relative_path in REQUIRED_PROJECT_RECORDS {
        require_record(snapshot, relative_path, &mut diagnostics);
    }
    validate_json_records(snapshot, &mut diagnostics);
    validate_project_record(snapshot, &mut diagnostics);
    validate_storey_record(snapshot, &mut diagnostics);
    validate_id_counters_record(snapshot, &mut diagnostics);
    validate_branch_codes_record(snapshot, &mut diagnostics);
    validate_cad_records(snapshot, &mut diagnostics);
    validate_asset_records(snapshot, &mut diagnostics);
    diagnostics.extend(objects.diagnostics().cloned());
    validate_entity_id_forms(snapshot, &mut diagnostics);
    validate_view_records(snapshot, &mut diagnostics);
    validate_annotation_object_records(snapshot, &mut diagnostics);
    validate_view_override_records(snapshot, &mut diagnostics);
    validate_view_overrides(snapshot, &mut diagnostics);
    validate_comment_threads(snapshot, &mut diagnostics);
    validate_notes(snapshot, &mut diagnostics);
    validate_saved_views(snapshot, &mut diagnostics);
    validate_documentation_warnings(snapshot, &mut diagnostics);
    validate_duplicate_entity_ids(snapshot, &mut diagnostics);
    validate_duplicate_branch_ids(snapshot, &mut diagnostics);
    provenance_warnings(snapshot, &mut diagnostics);
    merge_log_warnings(snapshot, &mut diagnostics);

    let diagnostics = diagnostics
        .into_iter()
        .map(|diagnostic| diagnostic.with_project_context(snapshot))
        .collect();

    ValidationReport {
        diagnostics,
        objects: Arc::new(objects),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationStatus {
    Valid,
    Invalid,
}

/// The diagnostics of a state of the project. Two reports are equal if these are.
#[derive(Debug, Clone)]
pub struct ValidationReport {
    diagnostics: Vec<ValidationDiagnostic>,
    /// The checks of the 3D Objects with the state they belong to, for [`Self::after`].
    objects: Arc<CheckedObjects>,
}

impl PartialEq for ValidationReport {
    fn eq(&self, other: &Self) -> bool {
        self.diagnostics == other.diagnostics
    }
}

impl Eq for ValidationReport {}

impl ValidationReport {
    /// The report of `after`, exactly as [`validate_project`] gives it, made from this one of
    /// another state of the project (#632): a 3D Object is checked again only if something its
    /// checks looked up is another now (`checked_objects.rs`). What changed the project from the
    /// one state to the other does not count; they may also be many changes apart or in the
    /// other order.
    pub fn after(&self, after: &ProjectSnapshot) -> Self {
        report_of(after, self.objects.after(after))
    }

    /// The paths of the records of the 3D Objects that were checked for this report, in their
    /// order; [`Self::after`] took over the checks of all others.
    pub fn checked_objects(&self) -> impl Iterator<Item = &Path> {
        self.objects
            .checked_again()
            .map(ProjectRecord::relative_path)
    }

    pub fn status(&self) -> ValidationStatus {
        if self
            .diagnostics_of(ValidationSeverity::Error)
            .next()
            .is_some()
        {
            ValidationStatus::Invalid
        } else {
            ValidationStatus::Valid
        }
    }

    pub fn is_success(&self) -> bool {
        self.status() == ValidationStatus::Valid
    }

    pub fn diagnostics(&self) -> &[ValidationDiagnostic] {
        &self.diagnostics
    }

    /// This report with `error` at the end, e.g. the error of a 3D Object on a locked
    /// Layer (#171), which blocks a change although the project state itself is valid.
    pub(crate) fn with_error(mut self, error: ValidationDiagnostic) -> Self {
        self.diagnostics.push(error);
        self
    }

    /// The diagnostics of level `severity`, in the order of [`Self::diagnostics`].
    pub fn diagnostics_of(
        &self,
        severity: ValidationSeverity,
    ) -> impl Iterator<Item = &ValidationDiagnostic> {
        self.diagnostics
            .iter()
            .filter(move |diagnostic| diagnostic.severity == severity)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationDiagnostic {
    severity: ValidationSeverity,
    path: Option<PathBuf>,
    project_entity_id: Option<String>,
    /// Whether the Project Entity is looked up from `path` once all rules have run.
    entity_from_path: bool,
    message: String,
    /// What kind of diagnostic it is, for the UI to tell it apart without its wording, e.g.
    /// `smallSlope`; most have none.
    code: Option<&'static str>,
}

impl ValidationDiagnostic {
    pub(crate) fn error(path: Option<PathBuf>, message: impl Into<String>) -> Self {
        Self {
            severity: ValidationSeverity::Error,
            path,
            project_entity_id: None,
            entity_from_path: true,
            message: message.into(),
            code: None,
        }
    }

    pub(crate) fn warning(path: Option<PathBuf>, message: impl Into<String>) -> Self {
        Self {
            severity: ValidationSeverity::Warning,
            path,
            project_entity_id: None,
            entity_from_path: true,
            message: message.into(),
            code: None,
        }
    }

    /// An error about one Storey in `record`. The record holds every Storey, so its path
    /// does not name the Storey; the error names `storey_id`, or none if it is unknown.
    fn storey_error(
        record: &ProjectRecord,
        storey_id: Option<&str>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            severity: ValidationSeverity::Error,
            path: Some(record.relative_path().to_path_buf()),
            project_entity_id: storey_id.map(str::to_string),
            entity_from_path: false,
            message: message.into(),
            code: None,
        }
    }

    /// An error about the Project Entity `entity_id` in `record`, which holds several, so
    /// its path does not name the entity, e.g. an entry of a CAD Attribute file.
    pub(crate) fn entity_error(
        record: &ProjectRecord,
        entity_id: Option<&str>,
        message: impl Into<String>,
    ) -> Self {
        Self::storey_error(record, entity_id, message)
    }

    /// A warning about the Project Entity `entity_id` in `record`, like
    /// [`Self::entity_error`].
    pub(crate) fn entity_warning(
        record: &ProjectRecord,
        entity_id: &str,
        message: impl Into<String>,
    ) -> Self {
        Self {
            severity: ValidationSeverity::Warning,
            ..Self::storey_error(record, Some(entity_id), message)
        }
    }

    /// [`Self::entity_error`] for the record at `path`.
    pub(crate) fn entity_error_at(
        path: &Path,
        entity_id: &str,
        message: impl Into<String>,
    ) -> Self {
        Self {
            severity: ValidationSeverity::Error,
            path: Some(path.to_path_buf()),
            project_entity_id: Some(entity_id.to_string()),
            entity_from_path: false,
            message: message.into(),
            code: None,
        }
    }

    fn with_project_context(mut self, snapshot: &ProjectSnapshot) -> Self {
        if self.entity_from_path {
            self.project_entity_id = self
                .path
                .as_deref()
                .and_then(|path| snapshot.project_entity_id_for_record_path(path));
        }
        self
    }

    pub fn severity(&self) -> ValidationSeverity {
        self.severity
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn project_entity_id(&self) -> Option<&str> {
        self.project_entity_id.as_deref()
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    /// What kind of diagnostic it is (see [`Self::with_code`]); `None` for most.
    pub fn code(&self) -> Option<&str> {
        self.code
    }

    /// The diagnostic with the code `code`, by which the UI tells its kind apart without its
    /// wording, e.g. the warning of a small slope (`smallSlope`, #314).
    pub(crate) fn with_code(mut self, code: &'static str) -> Self {
        self.code = Some(code);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationSeverity {
    Error,
    Warning,
}

fn require_record(
    snapshot: &ProjectSnapshot,
    relative_path: &'static str,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    if snapshot.record(relative_path).is_none() {
        diagnostics.push(ValidationDiagnostic::error(
            Some(PathBuf::from(relative_path)),
            format!("missing required Project Record {relative_path}"),
        ));
    }
}

fn validate_json_records(snapshot: &ProjectSnapshot, diagnostics: &mut Vec<ValidationDiagnostic>) {
    // A Provenance file of a merge that is no valid JSON is a warning at the log.
    for record in snapshot
        .json_records()
        .filter(|record| !is_merge_log_path(record.relative_path()))
    {
        if record.json().is_none() {
            diagnostics.push(ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                "Project Record must contain valid JSON",
            ));
        }
    }
}

fn validate_project_record(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let Some(record) = snapshot.record("project.json") else {
        return;
    };
    let Some(json) = record.json() else {
        return;
    };

    require_schema_version(record, json, diagnostics);
    require_string_field(record, json, "id", diagnostics);
    require_string_value(
        record,
        json,
        "type",
        "formwerkProject",
        "project.json must identify the project record as formwerkProject",
        diagnostics,
    );
    validate_project_settings(record, json, diagnostics);
}

fn validate_storey_record(snapshot: &ProjectSnapshot, diagnostics: &mut Vec<ValidationDiagnostic>) {
    let Some(record) = snapshot.record(STOREYS_RECORD) else {
        return;
    };
    let Some(json) = record.json() else {
        return;
    };

    require_schema_version(record, json, diagnostics);
    require_string_value(
        record,
        json,
        "type",
        "storeyCollection",
        "storeys.json must identify the record as storeyCollection",
        diagnostics,
    );

    let Some(storeys) = json.get("storeys").and_then(Value::as_array) else {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            "storeys.json must contain a storeys array",
        ));
        return;
    };
    if storeys.is_empty() {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            "storeys.json must contain at least one Storey",
        ));
    }

    // Elevations rise strictly in file order: each Storey is compared with the nearest
    // Storey before it that has a valid elevation.
    let mut preceding: Option<(&str, f64)> = None;
    for storey in storeys {
        let id = string_field(storey, "id");
        if id.is_none() {
            diagnostics.push(ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                "Storey records must contain stable id fields",
            ));
        }
        let label = id.unwrap_or("<unknown>");

        if string_field(storey, "name").is_none_or(|name| name.trim().is_empty()) {
            diagnostics.push(ValidationDiagnostic::storey_error(
                record,
                id,
                format!("Storey {label} must have a name that is not blank"),
            ));
        }

        let Some(elevation) = storey
            .get("elevation")
            .and_then(Value::as_f64)
            .filter(|elevation| elevation.is_finite())
        else {
            diagnostics.push(ValidationDiagnostic::storey_error(
                record,
                id,
                format!("Storey {label} elevation must be a finite number"),
            ));
            continue;
        };
        if let Some((preceding_label, preceding_elevation)) = preceding {
            if elevation <= preceding_elevation {
                diagnostics.push(ValidationDiagnostic::storey_error(
                    record,
                    id,
                    format!(
                        "Storey {label} elevation {elevation} must be greater than elevation {preceding_elevation} of the preceding Storey {preceding_label}"
                    ),
                ));
            }
        }
        preceding = Some((label, elevation));
    }

    validate_storey_heights(record, storeys, diagnostics);
}

/// The Storey height `height` of each Storey in `storeys`, where it has one: a finite number
/// greater than 0 and, but for the top Storey, the distance to the next Storey in the file
/// with a valid elevation above it, within 1e-9 m. Without `height` the kernel derives it,
/// so that is no error.
fn validate_storey_heights(
    record: &ProjectRecord,
    storeys: &[Value],
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let elevations = storeys
        .iter()
        .map(|storey| {
            storey
                .get("elevation")
                .and_then(Value::as_f64)
                .filter(|elevation| elevation.is_finite())
        })
        .collect::<Vec<_>>();
    for (index, storey) in storeys.iter().enumerate() {
        let Some(height) = storey.get("height") else {
            continue;
        };
        let id = string_field(storey, "id");
        let label = id.unwrap_or("<unknown>");
        let Some(height) = height
            .as_f64()
            .filter(|height| height.is_finite() && *height > 0.0)
        else {
            diagnostics.push(ValidationDiagnostic::storey_error(
                record,
                id,
                format!("Storey {label} height must be a finite number greater than 0"),
            ));
            continue;
        };
        let Some(elevation) = elevations[index] else {
            continue;
        };
        let next = (index + 1..storeys.len())
            .find_map(|next| Some((next, elevations[next]?)))
            .filter(|(_, next_elevation)| *next_elevation > elevation);
        if let Some((next, next_elevation)) = next {
            let distance = next_elevation - elevation;
            if (height - distance).abs() > STOREY_HEIGHT_TOLERANCE {
                let next_label = string_field(&storeys[next], "id").unwrap_or("<unknown>");
                diagnostics.push(ValidationDiagnostic::storey_error(
                    record,
                    id,
                    format!(
                        "Storey {label} height {height} must equal the distance {} to the next Storey {next_label}",
                        round_coordinate(distance)
                    ),
                ));
            }
        }
    }
}

fn validate_asset_records(snapshot: &ProjectSnapshot, diagnostics: &mut Vec<ValidationDiagnostic>) {
    for record in snapshot.asset_records() {
        let Some(json) = record.json() else {
            continue;
        };

        require_schema_version(record, json, diagnostics);
        validate_asset_id(record, json, diagnostics);
        require_string_value(
            record,
            json,
            "type",
            "importedAsset",
            "asset records must identify their type as importedAsset",
            diagnostics,
        );
        require_string_field(record, json, "id", diagnostics);
    }
}

fn validate_asset_id(
    record: &ProjectRecord,
    json: &Value,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let Some(id) = string_field(json, "id") else {
        return;
    };

    if let Some(folder_id) = record.relative_path().parent().and_then(Path::file_name) {
        if folder_id != id {
            diagnostics.push(ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!("Asset id {id} must match its stable asset folder"),
            ));
        }
    }
}

/// The checks of the 3D Object in `record`, in the order of their diagnostics; none for a record
/// without readable JSON. What they depend on beside the record they look up in `snapshot`
/// alone, which notes it (`checked_objects.rs`).
pub(crate) fn check_object(
    snapshot: &ProjectSnapshot,
    record: &ProjectRecord,
) -> Vec<ValidationDiagnostic> {
    let mut diagnostics = Vec::new();
    let Some(json) = record.json() else {
        return diagnostics;
    };

    require_schema_version(record, json, &mut diagnostics);
    validate_object_id(record, json, &mut diagnostics);
    validate_object_cad_references(record, json, snapshot, &mut diagnostics);
    validate_object_type(record, json, &mut diagnostics);
    validate_id_prefix(record, json, &mut diagnostics);
    validate_id_form(record, json, "3D Object", snapshot, &mut diagnostics);
    validate_object_role(record, json, &mut diagnostics);
    validate_role_compatibility(record, json, &mut diagnostics);
    validate_storey_references(record, json, snapshot, &mut diagnostics);
    validate_host_relationship(record, json, snapshot, &mut diagnostics);
    validate_host_chain(record, json, snapshot, &mut diagnostics);
    // The description, of every kind alike (#283).
    diagnostics.extend(crate::component::description::validate(record, json));
    // The Renovation Status, of every kind alike (#319).
    diagnostics.extend(crate::component::renovation::validate(record, json));
    // The checks of its kind, e.g. „Öffnung passt in die Wand“ (#261).
    if let Some(module) = component_module(&ComponentKind::of_record(json)) {
        diagnostics.extend(module.validate(snapshot, record, json));
    }
    diagnostics.extend(crate::ai_access::ai_access_error(record, json));
    diagnostics
}

fn validate_object_id(
    record: &ProjectRecord,
    json: &Value,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let Some(id) = string_field(json, "id") else {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            "3D Object records must contain stable id fields",
        ));
        return;
    };

    if record.is_main_object_record() {
        if let Some(folder_id) = record.relative_path().parent().and_then(Path::file_name) {
            if folder_id != id {
                diagnostics.push(ValidationDiagnostic::error(
                    Some(record.relative_path().to_path_buf()),
                    format!("3D Object id {id} must match its stable object folder"),
                ));
            }
        }
    } else if let Some(file_stem) = record.relative_path().file_stem() {
        if file_stem != id {
            diagnostics.push(ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!("3D Object id {id} must match its stable object record filename"),
            ));
        }
    }
}

/// The form of the ID of an entity `json` of `record` and of its `branchId` (#457, ADR 0019),
/// `label` what the messages call it, e.g. „3D Object“. An ID without `~` needs only a prefix,
/// a hyphen and a rest, so IDs of older projects such as `wall-anbau-001` or `storey-ground`
/// stay valid; one with `~` must be a Branch ID. `branchId` must be a Branch ID and sits only
/// at a record with a Main ID. A Branch ID on `main` is an error only if the state is
/// explicitly *Main* (see `ProjectSnapshot::is_explicitly_main`).
pub(crate) fn validate_id_form(
    record: &ProjectRecord,
    json: &Value,
    label: &str,
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let path = || Some(record.relative_path().to_path_buf());
    let id = string_field(json, "id");
    if let Some(id) = id {
        let is_branch_form = is_branch_id(id);
        let well_formed = if marks_branch_id(id) {
            is_branch_form
        } else {
            id.split_once('-')
                .is_some_and(|(prefix, rest)| !prefix.is_empty() && !rest.is_empty())
        };
        if !well_formed {
            diagnostics.push(
                ValidationDiagnostic::error(
                    path(),
                    format!(
                        "{label} id {id} is neither a Main ID like wall-001 nor a Branch ID like wall~DV-7f3k9q"
                    ),
                )
                .with_code("idForm"),
            );
        } else if is_branch_form && snapshot.is_explicitly_main() {
            diagnostics.push(
                ValidationDiagnostic::error(
                    path(),
                    format!("{label} id {id} is a Branch ID, but this is main"),
                )
                .with_code("branchIdOnMain"),
            );
        }
    }
    if let Some(branch_id) = json.get("branchId") {
        let id = id.unwrap_or_default();
        let shown = branch_id.as_str().unwrap_or("(not a string)");
        let branch_form = branch_id.as_str().is_some_and(is_branch_id);
        let message = if !branch_form {
            Some(format!(
                "branchId {shown} of {label} {id} is not a Branch ID like wall~DV-7f3k9q"
            ))
        } else if marks_branch_id(id) {
            Some(format!(
                "{label} {id} has a Branch ID as its id and must not have a branchId"
            ))
        } else {
            None
        };
        if let Some(message) = message {
            diagnostics
                .push(ValidationDiagnostic::error(path(), message).with_code("branchIdField"));
        }
    }
}

/// The form of the IDs of the Project Entities that are no 3D Object (#453, ADR 0019 rule 8),
/// by the rules of [`validate_id_form`]: the Storeys of `storeys.json`, the entries of the CAD
/// Attribute files, the Comment Threads, the Notes and the Saved Views.
fn validate_entity_id_forms(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    // Almost all records are 3D Objects, and comparing the path of each with all of these was
    // half of a validation after a change (#632).
    let others = (snapshot.records().iter()).filter(|record| !record.is_object_record());
    for record in others {
        let path = record.relative_path();
        let Some(json) = record.json() else {
            continue;
        };
        let entries = |field: &str| json.get(field).and_then(Value::as_array).cloned();
        if path == Path::new(STOREYS_RECORD) {
            for storey in entries("storeys").into_iter().flatten() {
                validate_id_form(record, &storey, "Storey", snapshot, diagnostics);
            }
        } else if let Some(kind) = CadAttributeKind::ALL
            .into_iter()
            .find(|kind| path == Path::new(kind.record_path()))
        {
            for entry in entries("entries").into_iter().flatten() {
                validate_id_form(record, &entry, kind.label(), snapshot, diagnostics);
            }
        } else if let Some(folder) = RECORD_FOLDERS
            .iter()
            .find(|folder| path.parent() == Some(Path::new(folder.folder)))
        {
            validate_id_form(record, json, folder.label, snapshot, diagnostics);
        }
    }
}

/// The ID of an object begins with the prefix of its kind and a hyphen (#356), or is a Branch
/// ID with that prefix (ADR 0019); a kind without a module is reported by
/// [`validate_object_type`] already.
fn validate_id_prefix(
    record: &ProjectRecord,
    json: &Value,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let (Some(id), Some(module)) = (
        string_field(json, "id"),
        component_module(&ComponentKind::of_record(json)),
    ) else {
        return;
    };
    let prefix = module.id_prefix();
    if !has_id_prefix(id, prefix) {
        diagnostics.push(
            ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!(
                    "3D Object id {id} must begin with {prefix}- like every {}",
                    ComponentKind::of_record(json).record_text()
                ),
            )
            .with_code("idPrefixMismatch"),
        );
    }
}

fn validate_object_type(
    record: &ProjectRecord,
    json: &Value,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let Some(object_type) = string_field(json, "type") else {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            "3D Object records must contain a type field",
        ));
        return;
    };

    if !ComponentKind::from_record_text(object_type).is_known() {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("object type {object_type} is not part of the MVP object type set"),
        ));
    }
}

fn validate_object_role(
    record: &ProjectRecord,
    json: &Value,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let Some(role) = string_field(json, "role") else {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            "3D Object records must contain a role field",
        ));
        return;
    };

    if !OBJECT_ROLES.contains(&role) {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("object role {role} is not valid for 3D Object records"),
        ));
    }
}

fn validate_role_compatibility(
    record: &ProjectRecord,
    json: &Value,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let Some(object_type) = string_field(json, "type") else {
        return;
    };
    let Some(role) = string_field(json, "role") else {
        return;
    };

    // An unknown kind is reported by [`validate_object_type`] already.
    let Some(module) = component_module(&ComponentKind::from_record_text(object_type)) else {
        return;
    };
    if !OBJECT_ROLES.contains(&role) {
        return;
    }

    let roles = module.roles().iter().map(|role| role.record_text());
    if !roles.clone().any(|allowed| allowed == role) {
        let allowed = roles.collect::<Vec<_>>().join(" or ");
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("{object_type} objects must use role {allowed}"),
        ));
    }
}

fn validate_storey_references(
    record: &ProjectRecord,
    json: &Value,
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    if string_field(json, "role") != Some(ComponentRole::Block.record_text()) {
        return;
    }

    let Some(base_storey) = json
        .get("references")
        .and_then(|references| string_field(references, "baseStorey"))
    else {
        let id = string_field(json, "id").unwrap_or("<unknown>");
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("block object {id} must declare references.baseStorey"),
        ));
        return;
    };

    if snapshot.first_storey(base_storey).is_none() {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("baseStorey references missing Storey {base_storey}"),
        ));
    }

    if let Some(top_storey) = json
        .get("references")
        .and_then(|references| string_field(references, "topStorey"))
    {
        if snapshot.first_storey(top_storey).is_none() {
            diagnostics.push(ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!("topStorey references missing Storey {top_storey}"),
            ));
        }
    }
}

fn validate_host_relationship(
    record: &ProjectRecord,
    json: &Value,
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let role = string_field(json, "role");
    if role == Some(ComponentRole::Block.record_text())
        && let Some(host_ref) = object_host_reference(json)
    {
        diagnostics.push(
            ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!(
                    "block object {id} must not declare references.hostRef: what sits in \
                     {host_ref} is a subblock"
                ),
            )
            .with_code(BLOCK_WITH_HOST),
        );
    }
    if role != Some(ComponentRole::Subblock.record_text()) {
        return;
    }

    let Some(host_ref) = object_host_reference(json) else {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("subblock {id} must declare references.hostRef"),
        ));
        return;
    };

    if snapshot.last_object(host_ref).is_none() {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("subblock {id} references missing host Block {host_ref}"),
        ));
    }
}

/// The way from a 3D Object over its hosts to its topmost Block (ADR 0022): it must not lead
/// back to the object, whatever its role, and the record of a Subblock lies in the folder of
/// that Block, however deep it sits. A missing host is reported by
/// [`validate_host_relationship`] at the 3D Object that names it, and a circle at each of its
/// members, so what only hangs on one of them has no error of its own.
fn validate_host_chain(
    record: &ProjectRecord,
    json: &Value,
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let path = record.relative_path();
    let Some(object) = string_field(json, "id").and_then(|id| {
        snapshot
            .objects_with_id(id)
            .find(|object| object.record_path() == path)
    }) else {
        return;
    };
    let id = object.id();
    let chain = HostChain::of(snapshot, object);

    if chain.sits_in_itself() {
        let round = std::iter::once(object)
            .chain(chain.hosts().iter().copied())
            .map(|member| format!("{} -> ", member.id()))
            .collect::<String>();
        diagnostics.push(
            ValidationDiagnostic::error(
                Some(path.to_path_buf()),
                format!(
                    "{} {id} sits in itself through references.hostRef: {round}{id}",
                    object.role()
                ),
            )
            .with_code(HOST_CYCLE),
        );
    }

    if object.role() != ComponentRole::Subblock.record_text() || object.host_reference().is_none() {
        return;
    }
    let Some(block) = chain
        .top()
        .filter(|top| top.role() == ComponentRole::Block.record_text())
    else {
        return;
    };
    // Of a Block with a duplicate ID, an error of its own, the folder of either record.
    let in_its_folder = snapshot
        .objects_with_id(block.id())
        .any(|block| block.record_path().parent() == path.parent());
    if !in_its_folder {
        let expected = block_folder_path(block.id(), &format!("{id}.json"));
        diagnostics.push(
            ValidationDiagnostic::error(
                Some(path.to_path_buf()),
                format!(
                    "subblock {id} must lie in the folder of its topmost Block {}: {}, not {}",
                    block.id(),
                    format_project_record_path(&expected),
                    format_project_record_path(path)
                ),
            )
            .with_code(SUBBLOCK_OUTSIDE_BLOCK_FOLDER),
        );
    }
}

fn validate_view_records(snapshot: &ProjectSnapshot, diagnostics: &mut Vec<ValidationDiagnostic>) {
    for record in snapshot.view_records() {
        let Some(json) = record.json() else {
            continue;
        };

        require_schema_version(record, json, diagnostics);
        validate_view_id(record, json, diagnostics);
        require_string_value(
            record,
            json,
            "type",
            "view",
            "view records must identify their type as view",
            diagnostics,
        );
        require_string_field(record, json, "id", diagnostics);
        require_string_field(record, json, "viewType", diagnostics);
        validate_view_type(record, json, snapshot, diagnostics);
    }
    validate_storeys_have_views(snapshot, diagnostics);
}

fn validate_view_id(
    record: &ProjectRecord,
    json: &Value,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let Some(id) = string_field(json, "id") else {
        return;
    };

    if let Some(folder_id) = record.relative_path().parent().and_then(Path::file_name) {
        if folder_id != id {
            diagnostics.push(ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!("View id {id} must match its stable view folder"),
            ));
        }
    }
}

fn validate_annotation_object_records(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    for record in snapshot.annotation_object_records() {
        let Some(json) = record.json() else {
            continue;
        };

        require_schema_version(record, json, diagnostics);
        validate_view_documentation_id(record, json, "Annotation Object", diagnostics);
        validate_view_of_documentation(record, json, "Annotation Object", snapshot, diagnostics);
        require_string_value(
            record,
            json,
            "type",
            "annotationObject",
            "annotation records must identify their type as annotationObject",
            diagnostics,
        );
        require_string_field(record, json, "id", diagnostics);
        require_string_field(record, json, "annotationType", diagnostics);
    }
}

fn validate_view_override_records(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    for record in snapshot.view_override_records() {
        let Some(json) = record.json() else {
            continue;
        };

        require_schema_version(record, json, diagnostics);
        validate_view_documentation_id(record, json, "View Override", diagnostics);
        validate_view_of_documentation(record, json, "View Override", snapshot, diagnostics);
        require_string_value(
            record,
            json,
            "type",
            "viewOverride",
            "view override records must identify their type as viewOverride",
            diagnostics,
        );
        require_string_field(record, json, "id", diagnostics);
        require_string_field(record, json, "overrideType", diagnostics);
    }
}

fn validate_view_documentation_id(
    record: &ProjectRecord,
    json: &Value,
    entity_label: &'static str,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let Some(id) = string_field(json, "id") else {
        return;
    };

    if let Some(file_stem) = record.relative_path().file_stem() {
        if file_stem != id {
            diagnostics.push(ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!("{entity_label} id {id} must match its stable record filename"),
            ));
        }
    }
}

fn validate_documentation_warnings(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let object_ids = snapshot
        .objects()
        .iter()
        .map(Object3d::id)
        .collect::<BTreeSet<_>>();

    for record in snapshot.annotation_object_records() {
        let Some(json) = record.json() else {
            continue;
        };
        validate_documentation_status(record, json, "annotation", &object_ids, diagnostics);
    }

    for record in snapshot.view_override_records() {
        let Some(json) = record.json() else {
            continue;
        };
        validate_documentation_status(record, json, "view override", &object_ids, diagnostics);
    }
}

fn validate_documentation_status(
    record: &ProjectRecord,
    json: &Value,
    entity_label: &'static str,
    object_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let related_object_id =
        status_related_object_id(json).or_else(|| documentation_object_reference(json));

    match status_state(json) {
        Some("stale") => {
            let reason = status_reason(json)
                .map(str::to_string)
                .unwrap_or_else(|| "related documentation may be out of date".to_string());
            diagnostics.push(ValidationDiagnostic::warning(
                Some(record.relative_path().to_path_buf()),
                format!("{entity_label} {id} is stale: {reason}"),
            ));
        }
        Some("orphaned") => {
            let reason = status_reason(json)
                .map(str::to_string)
                .or_else(|| {
                    related_object_id.map(|related_object_id| {
                        format!("related 3D Object {related_object_id} is missing")
                    })
                })
                .unwrap_or_else(|| "related Project Entity is missing".to_string());
            diagnostics.push(ValidationDiagnostic::warning(
                Some(record.relative_path().to_path_buf()),
                format!("{entity_label} {id} is orphaned: {reason}"),
            ));
        }
        _ => {
            if let Some(related_object_id) = related_object_id {
                if !object_ids.contains(related_object_id) {
                    diagnostics.push(ValidationDiagnostic::warning(
                        Some(record.relative_path().to_path_buf()),
                        format!(
                            "{entity_label} {id} is orphaned: related 3D Object {related_object_id} is missing"
                        ),
                    ));
                }
            }
        }
    }
}

fn validate_duplicate_entity_ids(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let mut first_path_by_id = BTreeMap::<&str, &Path>::new();

    if let Some(project_metadata) = snapshot.project_metadata() {
        first_path_by_id.insert(project_metadata.id(), project_metadata.record_path());
    }

    for storey in snapshot.storeys() {
        if let Some(first_path) = first_path_by_id.insert(storey.id(), storey.record_path()) {
            diagnostics.push(ValidationDiagnostic::error(
                Some(storey.record_path().to_path_buf()),
                format!(
                    "Project Entity ID {} is already used by {}",
                    storey.id(),
                    first_path.display()
                ),
            ));
        }
    }

    for asset in snapshot.assets() {
        if let Some(first_path) = first_path_by_id.insert(asset.id(), asset.record_path()) {
            diagnostics.push(ValidationDiagnostic::error(
                Some(asset.record_path().to_path_buf()),
                format!(
                    "Project Entity ID {} is already used by {}",
                    asset.id(),
                    first_path.display()
                ),
            ));
        }
    }

    for object in snapshot.objects() {
        if let Some(first_path) = first_path_by_id.insert(object.id(), object.record_path()) {
            diagnostics.push(ValidationDiagnostic::error(
                Some(object.record_path().to_path_buf()),
                format!(
                    "Project Entity ID {} is already used by {}",
                    object.id(),
                    first_path.display()
                ),
            ));
        }
    }

    for cad_attribute in snapshot.cad_attributes() {
        if let Some(first_path) =
            first_path_by_id.insert(cad_attribute.id(), cad_attribute.record_path())
        {
            diagnostics.push(ValidationDiagnostic::entity_error_at(
                cad_attribute.record_path(),
                cad_attribute.id(),
                format!(
                    "Project Entity ID {} is already used by {}",
                    cad_attribute.id(),
                    first_path.display()
                ),
            ));
        }
    }

    for view in snapshot.views() {
        if let Some(first_path) = first_path_by_id.insert(view.id(), view.record_path()) {
            diagnostics.push(ValidationDiagnostic::error(
                Some(view.record_path().to_path_buf()),
                format!(
                    "Project Entity ID {} is already used by {}",
                    view.id(),
                    first_path.display()
                ),
            ));
        }
    }

    for annotation_object in snapshot.annotation_objects() {
        if let Some(first_path) =
            first_path_by_id.insert(annotation_object.id(), annotation_object.record_path())
        {
            diagnostics.push(ValidationDiagnostic::error(
                Some(annotation_object.record_path().to_path_buf()),
                format!(
                    "Project Entity ID {} is already used by {}",
                    annotation_object.id(),
                    first_path.display()
                ),
            ));
        }
    }

    for view_override in snapshot.view_overrides() {
        if let Some(first_path) =
            first_path_by_id.insert(view_override.id(), view_override.record_path())
        {
            diagnostics.push(ValidationDiagnostic::error(
                Some(view_override.record_path().to_path_buf()),
                format!(
                    "Project Entity ID {} is already used by {}",
                    view_override.id(),
                    first_path.display()
                ),
            ));
        }
    }

    for thread in snapshot.comment_threads() {
        if let Some(first_path) = first_path_by_id.insert(thread.id(), thread.record_path()) {
            diagnostics.push(ValidationDiagnostic::error(
                Some(thread.record_path().to_path_buf()),
                format!(
                    "Project Entity ID {} is already used by {}",
                    thread.id(),
                    first_path.display()
                ),
            ));
        }
    }
    for note in snapshot.notes() {
        if let Some(first_path) = first_path_by_id.insert(note.id(), note.record_path()) {
            diagnostics.push(ValidationDiagnostic::error(
                Some(note.record_path().to_path_buf()),
                format!(
                    "Project Entity ID {} is already used by {}",
                    note.id(),
                    first_path.display()
                ),
            ));
        }
    }
    for saved_view in snapshot.saved_views() {
        if let Some(first_path) = first_path_by_id.insert(saved_view.id(), saved_view.record_path())
        {
            diagnostics.push(ValidationDiagnostic::error(
                Some(saved_view.record_path().to_path_buf()),
                format!(
                    "Project Entity ID {} is already used by {}",
                    saved_view.id(),
                    first_path.display()
                ),
            ));
        }
    }
}

/// The `branchId` of a 3D Object (#457) is an ID like any other: no other record has it as
/// its `id` or `branchId`.
fn validate_duplicate_branch_ids(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let mut first_path_by_id = BTreeMap::<&str, &Path>::new();
    for object in snapshot.objects() {
        first_path_by_id.insert(object.id(), object.record_path());
    }
    for record in snapshot.object_records() {
        let Some(branch_id) = record
            .json()
            .and_then(|json| string_field(json, "branchId"))
        else {
            continue;
        };
        match first_path_by_id.insert(branch_id, record.relative_path()) {
            Some(first_path) if first_path != record.relative_path() => {
                diagnostics.push(
                    ValidationDiagnostic::error(
                        Some(record.relative_path().to_path_buf()),
                        format!(
                            "Project Entity ID {branch_id} is already used by {}",
                            first_path.display()
                        ),
                    )
                    .with_code("duplicateId"),
                );
            }
            _ => {}
        }
    }
}

/// `id-counters.json` is optional. If it is there, it has `recordSchemaVersion` 1, `type`
/// `idCounters` and a `counters` object whose counters are integers of at least 0. A counter
/// below an existing number is no error; the next ID follows the higher one.
fn validate_id_counters_record(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let Some(record) = snapshot.record(ID_COUNTERS_RECORD) else {
        return;
    };
    let Some(json) = record.json() else {
        return;
    };

    require_schema_version(record, json, diagnostics);
    require_string_value(
        record,
        json,
        "type",
        "idCounters",
        "id-counters.json must identify the record as idCounters",
        diagnostics,
    );

    let Some(counters) = json.get("counters").and_then(Value::as_object) else {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            "id-counters.json must contain a counters object",
        ));
        return;
    };
    for (prefix, counter) in counters {
        if !counter.is_u64() {
            diagnostics.push(ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!("id-counters.json counter {prefix} must be an integer of at least 0"),
            ));
        }
    }
}

/// `branch-codes.json` is optional. If it is there, it has `recordSchemaVersion` 1, `type`
/// `branchCodes` and a `codes` object whose values are Branch Codes of the right form (an
/// error). The same code for two branches is only a Warning: their Branch IDs differ in the
/// random part anyway (ADR 0019).
fn validate_branch_codes_record(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let Some(record) = snapshot.record(BRANCH_CODES_RECORD) else {
        return;
    };
    let Some(json) = record.json() else {
        return;
    };

    require_schema_version(record, json, diagnostics);
    require_string_value(
        record,
        json,
        "type",
        "branchCodes",
        "branch-codes.json must identify the record as branchCodes",
        diagnostics,
    );

    let Some(codes) = json.get("codes").and_then(Value::as_object) else {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            "branch-codes.json must contain a codes object",
        ));
        return;
    };
    let mut branches_by_code = std::collections::BTreeMap::<&str, Vec<&str>>::new();
    for (branch, code) in codes {
        match code.as_str() {
            None => diagnostics.push(ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!("branch-codes.json code of branch {branch} must be a string"),
            )),
            Some(code) if !is_branch_code(code) => {
                diagnostics.push(ValidationDiagnostic::error(
                    Some(record.relative_path().to_path_buf()),
                    format!(
                        "branch-codes.json code {code:?} of branch {branch} must be 1 to 4 characters of A-Z and 0-9, starting with a letter"
                    ),
                ));
            }
            Some(code) => branches_by_code.entry(code).or_default().push(branch),
        }
    }
    for (code, mut branches) in branches_by_code {
        if branches.len() > 1 {
            branches.sort_unstable();
            diagnostics.push(ValidationDiagnostic::warning(
                Some(record.relative_path().to_path_buf()),
                format!(
                    "branch-codes.json: Branch Code {code} is used by the branches {}",
                    branches.join(", ")
                ),
            ));
        }
    }
}

pub(crate) fn require_schema_version(
    record: &ProjectRecord,
    json: &Value,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    if json.get("recordSchemaVersion").and_then(Value::as_i64) != Some(RECORD_SCHEMA_VERSION) {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!(
                "{} recordSchemaVersion must be integer {}",
                record.relative_path().display(),
                RECORD_SCHEMA_VERSION
            ),
        ));
    }
}

fn require_string_field(
    record: &ProjectRecord,
    json: &Value,
    field_name: &'static str,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    if string_field(json, field_name).is_none() {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!(
                "{} must contain the {field_name} field",
                record.relative_path().display()
            ),
        ));
    }
}

fn require_string_value(
    record: &ProjectRecord,
    json: &Value,
    field_name: &'static str,
    expected_value: &'static str,
    message: &'static str,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    if string_field(json, field_name) != Some(expected_value) {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            message,
        ));
    }
}

fn status_state(json: &Value) -> Option<&str> {
    json.get("status")
        .and_then(|status| string_field(status, "state"))
}

fn status_reason(json: &Value) -> Option<&str> {
    json.get("status")
        .and_then(|status| string_field(status, "reason"))
}

fn status_related_object_id(json: &Value) -> Option<&str> {
    json.get("status")
        .and_then(|status| string_field(status, "relatedObjectId"))
}
