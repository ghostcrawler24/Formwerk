//! Project validation intentionally combines raw Project Record evidence, forgiving
//! representation projections, and Project Index lookups in one deep module.
//!
//! Rule execution order and path-first diagnostic attribution are part of the observable
//! behavior. Warning-only reports remain valid.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::cad_validation::{validate_cad_records, validate_object_cad_references};
use crate::component_kind::ComponentKind;
use crate::connection::{WallEndRef, on_reference_line, wall_connections};
use crate::derivation::{WallLayer, wall_layers};
use crate::hatch_orientation::validate_wall_hatch_orientation;
use crate::id_counters::ID_COUNTERS_RECORD;
use crate::numerical_interpretation::{
    number_field, resolved_wall_height, round_coordinate, wall_arc_angle, wall_axis,
    wall_axis_length, wall_base_offset, wall_inclination, wall_top_storey,
};
use crate::project_settings::validate_project_settings;
use crate::provenance::provenance_warnings;
use crate::representation::{
    STOREYS_RECORD, documentation_object_reference, object_host_reference, string_field,
};
use crate::{Asset, Object3d, ProjectRecord, ProjectSnapshot, Storey};

pub(crate) const RECORD_SCHEMA_VERSION: i64 = 1;
/// How far a Storey height may be from the distance to the next Storey, in metres.
const STOREY_HEIGHT_TOLERANCE: f64 = 1e-9;

/// How far the z of a wall's axis may be from the elevation of its Base Storey plus its
/// `parameters.baseOffset`, in metres.
const WALL_BASE_TOLERANCE: f64 = 1e-9;
/// Project Records every Formwerk project has, in the order their absence is reported.
pub(crate) const REQUIRED_PROJECT_RECORDS: [&str; 2] = ["project.json", "storeys.json"];
const OBJECT_ROLES: &[&str] = &["block", "subblock"];
/// How far apart in plan two connected wall ends may lie (metres).
pub(crate) const CONNECTION_TOLERANCE: f64 = 1e-9;

pub fn validate_project(snapshot: &ProjectSnapshot) -> ValidationReport {
    let mut diagnostics = Vec::new();

    for relative_path in REQUIRED_PROJECT_RECORDS {
        require_record(snapshot, relative_path, &mut diagnostics);
    }
    validate_json_records(snapshot, &mut diagnostics);
    validate_project_record(snapshot, &mut diagnostics);
    validate_storey_record(snapshot, &mut diagnostics);
    validate_id_counters_record(snapshot, &mut diagnostics);
    validate_cad_records(snapshot, &mut diagnostics);
    validate_asset_records(snapshot, &mut diagnostics);
    validate_object_records(snapshot, &mut diagnostics);
    validate_view_records(snapshot, &mut diagnostics);
    validate_annotation_object_records(snapshot, &mut diagnostics);
    validate_view_override_records(snapshot, &mut diagnostics);
    validate_documentation_warnings(snapshot, &mut diagnostics);
    validate_duplicate_entity_ids(snapshot, &mut diagnostics);
    provenance_warnings(snapshot, &mut diagnostics);

    let diagnostics = diagnostics
        .into_iter()
        .map(|diagnostic| diagnostic.with_project_context(snapshot))
        .collect();

    ValidationReport { diagnostics }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationStatus {
    Valid,
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    diagnostics: Vec<ValidationDiagnostic>,
}

impl ValidationReport {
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
}

impl ValidationDiagnostic {
    pub(crate) fn error(path: Option<PathBuf>, message: impl Into<String>) -> Self {
        Self {
            severity: ValidationSeverity::Error,
            path,
            project_entity_id: None,
            entity_from_path: true,
            message: message.into(),
        }
    }

    pub(crate) fn warning(path: Option<PathBuf>, message: impl Into<String>) -> Self {
        Self {
            severity: ValidationSeverity::Warning,
            path,
            project_entity_id: None,
            entity_from_path: true,
            message: message.into(),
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
    for record in snapshot.json_records() {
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

fn validate_object_records(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let storey_ids = snapshot
        .storeys()
        .iter()
        .map(Storey::id)
        .collect::<BTreeSet<_>>();
    let asset_ids = snapshot
        .assets()
        .iter()
        .map(Asset::id)
        .collect::<BTreeSet<_>>();

    for record in snapshot.object_records() {
        let Some(json) = record.json() else {
            continue;
        };

        require_schema_version(record, json, diagnostics);
        validate_object_id(record, json, diagnostics);
        validate_object_cad_references(record, json, snapshot, diagnostics);
        validate_object_type(record, json, diagnostics);
        validate_object_role(record, json, diagnostics);
        validate_role_compatibility(record, json, diagnostics);
        validate_storey_references(record, json, &storey_ids, diagnostics);
        validate_host_relationship(record, json, snapshot, diagnostics);
        validate_hosted_opening_placement(record, json, snapshot, diagnostics);
        validate_generic_object_parameters(record, json, &asset_ids, diagnostics);
        validate_wall_slab_thickness(record, json, diagnostics);
        validate_wall_axis_and_height(record, json, snapshot, diagnostics);
        validate_wall_reference_side(record, json, snapshot, diagnostics);
        validate_wall_inclination(record, json, diagnostics);
        validate_wall_connections(record, json, snapshot, diagnostics);
        validate_wall_hatch_orientation(record, json, diagnostics);
        diagnostics.extend(crate::ai_access::ai_access_error(record, json));
    }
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

    let kind = ComponentKind::from_record_text(object_type);
    if !kind.is_known() || !OBJECT_ROLES.contains(&role) {
        return;
    }

    let expected_role = if kind.is_hosted_opening() {
        "subblock"
    } else {
        "block"
    };

    if role != expected_role {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("{object_type} objects must use role {expected_role}"),
        ));
    }
}

fn validate_storey_references(
    record: &ProjectRecord,
    json: &Value,
    storey_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    if string_field(json, "role") != Some("block") {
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

    if !storey_ids.contains(base_storey) {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("baseStorey references missing Storey {base_storey}"),
        ));
    }

    if let Some(top_storey) = json
        .get("references")
        .and_then(|references| string_field(references, "topStorey"))
    {
        if !storey_ids.contains(top_storey) {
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
    if string_field(json, "role") != Some("subblock") {
        return;
    }

    let id = string_field(json, "id").unwrap_or("<unknown>");
    let Some(host_ref) = object_host_reference(json) else {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("subblock {id} must declare references.hostRef"),
        ));
        return;
    };

    let Some(host) = snapshot.last_object(host_ref) else {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("subblock {id} references missing host Block {host_ref}"),
        ));
        return;
    };

    if host.role() != "block" {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("subblock {id} references host {host_ref}, but it is not a Block"),
        ));
    }
}

fn validate_hosted_opening_placement(
    record: &ProjectRecord,
    json: &Value,
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let Some(object_type) = string_field(json, "type") else {
        return;
    };
    let kind = ComponentKind::from_record_text(object_type);
    if !kind.is_hosted_opening() {
        return;
    }
    if string_field(json, "role") != Some("subblock") {
        return;
    }

    let id = string_field(json, "id").unwrap_or("<unknown>");
    let Some(host_ref) = object_host_reference(json) else {
        return;
    };
    let Some(host) = snapshot.last_object(host_ref) else {
        return;
    };
    if host.role() != "block" {
        return;
    }

    if host.kind() != &ComponentKind::Wall {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!(
                "{object_type} subblock {id} requires a wall host, got {} host {host_ref}",
                host.object_type()
            ),
        ));
        return;
    }

    if json
        .get("placement")
        .and_then(|placement| string_field(placement, "coordinateFrame"))
        != Some("host")
    {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("subblock {id} placement.coordinateFrame must be host"),
        ));
    }

    let Some(opening) = json
        .get("parameters")
        .and_then(|parameters| parameters.get("opening"))
    else {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("{object_type} subblock {id} must declare parameters.opening"),
        ));
        return;
    };
    let Some(center_distance) = number_field(opening, "centerDistanceAlongHost") else {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!(
                "{object_type} opening {id} must declare parameters.opening.centerDistanceAlongHost"
            ),
        ));
        return;
    };
    let Some(width) = number_field(opening, "width") else {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("{object_type} opening {id} must declare parameters.opening.width"),
        ));
        return;
    };
    let Some(height) = number_field(opening, "height") else {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("{object_type} opening {id} must declare parameters.opening.height"),
        ));
        return;
    };

    if width <= 0.0 {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("{object_type} opening {id} width must be greater than zero"),
        ));
    }
    if height <= 0.0 {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("{object_type} opening {id} height must be greater than zero"),
        ));
    }

    let host_json = snapshot
        .record(host.record_path())
        .and_then(ProjectRecord::json);
    if let Some(wall_length) = host_json.and_then(wall_axis_length) {
        let left_edge = center_distance - width / 2.0;
        let right_edge = center_distance + width / 2.0;
        if left_edge < 0.0 || right_edge > wall_length {
            diagnostics.push(ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!("{object_type} opening {id} extends beyond host wall length {wall_length}"),
            ));
        }
    }
    // Without a length, the host's axis or arc angle is unreadable, which is a Validation
    // Error of the host wall itself (`validate_wall_axis_and_height`), so the check is never
    // skipped silently.

    let Some(wall_height) = host_json.and_then(|host| resolved_wall_height(snapshot, host)) else {
        return;
    };
    let vertical_offset_field = match kind {
        ComponentKind::Window => "sillHeight",
        ComponentKind::Door => "thresholdHeight",
        _ => unreachable!("opening type was matched before validation"),
    };
    let Some(vertical_offset) = json
        .get("parameters")
        .and_then(|parameters| number_field(parameters, vertical_offset_field))
    else {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("{object_type} opening {id} must declare parameters.{vertical_offset_field}"),
        ));
        return;
    };

    if vertical_offset < 0.0 || vertical_offset + height > wall_height {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("{object_type} opening {id} extends beyond host wall height {wall_height}"),
        ));
    }
}

fn validate_generic_object_parameters(
    record: &ProjectRecord,
    json: &Value,
    asset_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    if ComponentKind::of_record(json) != ComponentKind::GenericObject {
        return;
    }

    let id = string_field(json, "id").unwrap_or("<unknown>");
    let Some(parameters) = json.get("parameters") else {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("genericObject {id} must declare parameters"),
        ));
        return;
    };

    match string_field(parameters, "kind") {
        Some("primitive") => {
            if string_field(parameters, "primitiveType").is_none() {
                diagnostics.push(ValidationDiagnostic::error(
                    Some(record.relative_path().to_path_buf()),
                    format!("genericObject {id} primitive parameters must declare primitiveType"),
                ));
            }
        }
        Some("assetReference") => {
            let Some(asset_ref) = string_field(parameters, "assetRef") else {
                diagnostics.push(ValidationDiagnostic::error(
                    Some(record.relative_path().to_path_buf()),
                    format!("genericObject {id} assetReference parameters must declare assetRef"),
                ));
                return;
            };

            if !asset_ids.contains(asset_ref) {
                diagnostics.push(ValidationDiagnostic::error(
                    Some(record.relative_path().to_path_buf()),
                    format!("genericObject {id} references missing Asset {asset_ref}"),
                ));
            }
        }
        Some(kind) => diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("genericObject {id} parameters.kind {kind} is not part of the MVP scope"),
        )),
        None => diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("genericObject {id} must declare parameters.kind"),
        )),
    }
}

fn validate_wall_slab_thickness(
    record: &ProjectRecord,
    json: &Value,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let Some(object_type) = string_field(json, "type") else {
        return;
    };
    if !matches!(
        ComponentKind::from_record_text(object_type),
        ComponentKind::Wall | ComponentKind::Slab
    ) {
        return;
    }
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let parameters = json.get("parameters");
    let thickness = parameters.and_then(|parameters| parameters.get("thickness"));
    let assembly_ref = parameters.and_then(|parameters| string_field(parameters, "assemblyRef"));
    let has_thickness = thickness.is_some();
    let has_assembly_ref = assembly_ref.is_some();

    if has_thickness == has_assembly_ref {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!(
                "{object_type} {id} must declare exactly one of parameters.thickness or parameters.assemblyRef"
            ),
        ));
        return;
    }

    if let Some(thickness) = thickness {
        if thickness.as_f64().is_none_or(|thickness| thickness <= 0.0) {
            diagnostics.push(ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!("{object_type} {id} parameters.thickness must be greater than zero"),
            ));
        }
    }

    if assembly_ref == Some("") {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("{object_type} {id} parameters.assemblyRef must be a non-empty string"),
        ));
    }
}

/// Requires the wall shape the Geometry Engine builds: a horizontal axis of two points with
/// a length in plan and an arc angle (`placement.arcAngle`, optional) with a magnitude less
/// than 360 degrees. Sloped axes are errors; minimum and maximum dimensions are checked by
/// the engine only. The axis lies at the elevation of the Base Storey plus
/// `parameters.baseOffset` (missing = 0) within 1e-9 m. The height is, with a Top Storey
/// Reference, one resolved from it (`parameters.topOffset`, missing = 0) and greater than
/// zero, without `parameters.height`; otherwise `parameters.height` greater than zero.
fn validate_wall_axis_and_height(
    record: &ProjectRecord,
    json: &Value,
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    if ComponentKind::of_record(json) != ComponentKind::Wall {
        return;
    }
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let error = |message: String| {
        ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
    };
    let storey_elevation = |storey_id: &str| {
        snapshot
            .storeys()
            .iter()
            .find(|storey| storey.id() == storey_id)
            .map(Storey::elevation)
    };
    let parameters = json.get("parameters");
    let finite_number = |key: &str| {
        parameters
            .and_then(|parameters| parameters.get(key))
            .is_none_or(|value| value.as_f64().is_some_and(f64::is_finite))
    };

    let axis = wall_axis(json).filter(|axis| axis.iter().flatten().all(|value| value.is_finite()));
    match axis {
        None => diagnostics.push(error(format!(
            "wall {id} placement.axis must contain exactly two points with three finite numbers each"
        ))),
        Some([[start_x, start_y, start_z], [end_x, end_y, end_z]]) => {
            if (end_x - start_x).hypot(end_y - start_y) <= 0.0 {
                diagnostics.push(error(format!(
                    "wall {id} placement.axis must have a length greater than zero in plan"
                )));
            }
            if start_z != end_z {
                diagnostics.push(error(format!(
                    "wall {id} placement.axis endpoints must have the same z coordinate"
                )));
            }
        }
    }

    if wall_arc_angle(json).is_none() {
        diagnostics.push(error(format!(
            "wall {id} placement.arcAngle must be a number of degrees greater than -360 and less than 360"
        )));
    }

    if !finite_number("baseOffset") {
        diagnostics.push(error(format!(
            "wall {id} parameters.baseOffset must be a finite number"
        )));
    } else if let (Some([[_, _, z], _]), Some(base_storey), Some(base_offset)) = (
        axis,
        json.get("references")
            .and_then(|references| string_field(references, "baseStorey")),
        wall_base_offset(json),
    ) {
        if let Some(elevation) = storey_elevation(base_storey) {
            let expected = round_coordinate(elevation + base_offset);
            if (z - expected).abs() > WALL_BASE_TOLERANCE {
                diagnostics.push(error(format!(
                    "wall {id} placement.axis must lie at z {expected}, the elevation {elevation} of its Base Storey {base_storey} plus parameters.baseOffset {base_offset}"
                )));
            }
        }
    }

    if let Some(top_storey) = wall_top_storey(json) {
        if parameters.is_some_and(|parameters| parameters.get("height").is_some()) {
            diagnostics.push(error(format!(
                "wall {id} must not declare parameters.height with references.topStorey"
            )));
        }
        if !finite_number("topOffset") {
            diagnostics.push(error(format!(
                "wall {id} parameters.topOffset must be a finite number"
            )));
        } else if storey_elevation(top_storey).is_some()
            && axis.is_some()
            && resolved_wall_height(snapshot, json).is_none_or(|height| height <= 0.0)
        {
            diagnostics.push(error(format!(
                "wall {id} height from its Top Storey {top_storey} must be greater than zero"
            )));
        }
        return;
    }

    match parameters.and_then(|parameters| parameters.get("height")) {
        None => diagnostics.push(error(format!("wall {id} must declare parameters.height"))),
        Some(height)
            if height
                .as_f64()
                .is_none_or(|height| !height.is_finite() || height <= 0.0) =>
        {
            diagnostics.push(error(format!(
                "wall {id} parameters.height must be greater than zero"
            )));
        }
        Some(_) => {}
    }
}

/// Requires a Reference Side `left`, `right`, `center`, `layer` or `free`, or none, which
/// means `center`; the old name `centered` is an error like every other value. `layer`
/// needs an Assembly and a `referenceLayerBoundary` from 1 to its number of layers − 1,
/// `free` a `referenceOffset` from 0 to the total thickness; each of the two fields only
/// with its Reference Side. A wall whose layers are unreadable has its own Validation Error,
/// so its boundary and offset are not checked against them.
fn validate_wall_reference_side(
    record: &ProjectRecord,
    json: &Value,
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    if ComponentKind::of_record(json) != ComponentKind::Wall {
        return;
    }
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let mut error = |message: String| {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            message,
        ));
    };
    let parameters = json.get("parameters");
    let field = |key: &str| parameters.and_then(|parameters| parameters.get(key));
    let side = match field("referenceSide") {
        None => "center",
        Some(Value::String(side))
            if ["left", "right", "center", "layer", "free"].contains(&side.as_str()) =>
        {
            side.as_str()
        }
        Some(_) => {
            error(format!(
                "wall {id} parameters.referenceSide must be left, right, center, layer or free"
            ));
            return;
        }
    };
    for (key, its_side) in [
        ("referenceLayerBoundary", "layer"),
        ("referenceOffset", "free"),
    ] {
        if field(key).is_some() && side != its_side {
            error(format!(
                "wall {id} parameters.{key} applies only with referenceSide {its_side}"
            ));
        }
    }
    let thicknesses = wall_layers(snapshot, json)
        .map(|layers| layers.iter().map(WallLayer::thickness).collect::<Vec<_>>());
    match side {
        "layer" => {
            if field("assemblyRef").is_none() {
                error(format!(
                    "wall {id} parameters.referenceSide layer needs an Assembly (parameters.assemblyRef)"
                ));
                return;
            }
            let Some(thicknesses) = thicknesses else {
                return;
            };
            let boundary = field("referenceLayerBoundary").and_then(Value::as_f64);
            let inside = boundary.is_some_and(|boundary| {
                boundary.fract() == 0.0
                    && boundary >= 1.0
                    && boundary <= (thicknesses.len() - 1) as f64
            });
            if !inside {
                error(format!(
                    "wall {id} parameters.referenceLayerBoundary must be a whole number from 1 to {}, a boundary between two layers of its Assembly",
                    thicknesses.len() - 1
                ));
            }
        }
        "free" => {
            let Some(thicknesses) = thicknesses else {
                return;
            };
            let thickness = round_coordinate(thicknesses.iter().sum());
            let offset = field("referenceOffset").and_then(Value::as_f64);
            if !offset.is_some_and(|offset| (0.0..=thickness).contains(&offset)) {
                error(format!(
                    "wall {id} parameters.referenceOffset must be a number from 0 to {thickness}, its total thickness"
                ));
            }
        }
        _ => {}
    }
}

/// Requires an inclination the geometry builds: missing, or a number of degrees whose
/// amount is less than 90, and a lean only on a straight axis (no `placement.arcAngle` other
/// than 0).
fn validate_wall_inclination(
    record: &ProjectRecord,
    json: &Value,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    if ComponentKind::of_record(json) != ComponentKind::Wall {
        return;
    }
    let Some(inclination) = json
        .get("parameters")
        .and_then(|parameters| parameters.get("inclination"))
    else {
        return;
    };
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let error = |message: String| {
        ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
    };
    if wall_inclination(json).is_none() {
        diagnostics.push(error(format!(
            "wall {id} parameters.inclination must be a number of degrees greater than -90 and less than 90"
        )));
        return;
    }
    let arc_angle = json
        .get("placement")
        .and_then(|placement| placement.get("arcAngle"))
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    if inclination.as_f64() != Some(0.0) && arc_angle != 0.0 {
        diagnostics.push(error(format!(
            "wall {id} parameters.inclination applies to a straight axis only"
        )));
    }
}

/// Requires every connection of a wall (Verknüpfung) to stand in both walls and the
/// connected ends to meet in plan, within 1e-9 m. A connection whose ends do not meet is
/// reported once, by the wall whose end comes first by ID and end; a partner without a
/// readable axis has its own Validation Error. At a T joint the end must lie on the
/// reference line of the through wall, strictly between its ends (1e-9 m), reported by the
/// butting wall.
fn validate_wall_connections(
    record: &ProjectRecord,
    json: &Value,
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    if ComponentKind::of_record(json) != ComponentKind::Wall {
        return;
    }
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let error = |message: String| {
        ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
    };
    let Ok(connections) = wall_connections(json) else {
        diagnostics.push(error(format!(
            "wall {id} references.connections must list, under start, end and body, wall ends with a wallRef and an end of start, end or body (body only under start and end)"
        )));
        return;
    };

    for (end, partner) in connections.iter() {
        let own = WallEndRef {
            wall_id: id.to_string(),
            end,
        };
        let (end, partner_end, partner_id) = (end.key(), partner.end.key(), &partner.wall_id);
        if *partner == own {
            diagnostics.push(error(format!(
                "wall {id} is connected at its {end} to itself"
            )));
            continue;
        }
        let Some(partner_json) = wall_json(snapshot, partner_id) else {
            diagnostics.push(error(format!(
                "wall {id} is connected at its {end} to missing wall {partner_id}"
            )));
            continue;
        };
        let connected_back =
            wall_connections(partner_json).is_ok_and(|back| back.at(partner.end).contains(&own));
        if !connected_back {
            diagnostics.push(error(format!(
                "wall {id} is connected at its {end} to the {partner_end} of wall {partner_id}, which is not connected back"
            )));
            continue;
        }
        if own > *partner {
            continue;
        }
        if let (Some(axis), Some(partner_axis)) = (wall_axis(json), wall_axis(partner_json)) {
            let [x, y, _] = axis[own.end.index()];
            let [partner_x, partner_y, _] = partner_axis[partner.end.index()];
            // Rounded like the coordinates themselves, so that 1e-9 m apart counts as meeting.
            if round_coordinate((partner_x - x).hypot(partner_y - y)) > CONNECTION_TOLERANCE {
                diagnostics.push(error(format!(
                    "wall {id} is connected at its {end} to the {partner_end} of wall {partner_id}, but they do not meet in plan"
                )));
            }
        }
    }

    for (end, through_id) in connections.on_bodies() {
        let own = WallEndRef {
            wall_id: id.to_string(),
            end,
        };
        let end = end.key();
        if through_id == id {
            diagnostics.push(error(format!(
                "wall {id} is connected at its {end} to its own body"
            )));
            continue;
        }
        let Some(through_json) = wall_json(snapshot, through_id) else {
            diagnostics.push(error(format!(
                "wall {id} is connected at its {end} to missing wall {through_id}"
            )));
            continue;
        };
        if !wall_connections(through_json).is_ok_and(|back| back.body.contains(&own)) {
            diagnostics.push(error(format!(
                "wall {id} is connected at its {end} to the body of wall {through_id}, which is not connected back"
            )));
            continue;
        }
        if let Some(axis) = wall_axis(json) {
            let [x, y, _] = axis[own.end.index()];
            if !on_reference_line([x, y], through_json) {
                diagnostics.push(error(format!(
                    "wall {id} is connected at its {end} to the body of wall {through_id}, but the end does not lie on its reference line between its ends"
                )));
            }
        }
    }

    for butting in &connections.body {
        let (end, butting_id) = (butting.end.key(), &butting.wall_id);
        let Some(butting_json) = wall_json(snapshot, butting_id) else {
            diagnostics.push(error(format!(
                "wall {id} is connected at its body to missing wall {butting_id}"
            )));
            continue;
        };
        let connected_back = wall_connections(butting_json).is_ok_and(|back| {
            back.on_body(butting.end)
                .iter()
                .any(|through| through == id)
        });
        if !connected_back {
            diagnostics.push(error(format!(
                "wall {id} is connected at its body to the {end} of wall {butting_id}, which is not connected back"
            )));
        }
    }
}

/// The record of the wall `wall_id`, `None` if there is no wall of this ID.
fn wall_json<'a>(snapshot: &'a ProjectSnapshot, wall_id: &str) -> Option<&'a Value> {
    snapshot
        .last_object(wall_id)
        .filter(|object| object.kind() == &ComponentKind::Wall)
        .and_then(|object| snapshot.record(object.record_path()))
        .and_then(ProjectRecord::json)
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
    }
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
