//! The floor plan View of a Storey (#577): every Storey has exactly one, the record
//! `views/<view-id>/view.json` with `viewType` `floorPlan`, a `name` and `storeyRef`. Its
//! Annotation Objects and View Overrides lie in `annotations/` and `overrides/` beside it.
//! How the View is shown is no part of it, but of its Saved Views (`saved_view.rs`).
//!
//! A new project and „Geschosse ändern“ write the View together with its Storey, so both come
//! and go in one Undo Step. Projects from before have no such Views, or Views in the old format
//! (`viewType` `plan`, the Storeys in `dependencies.storeyRefs`, `display`); both stay valid, and
//! opening migrates them (`view_migration.rs`, #579).

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::id_counters::IdAssignment;
use crate::id_scheme::has_id_prefix;
use crate::representation::{View, string_field};
use crate::validation::{RECORD_SCHEMA_VERSION, ValidationDiagnostic, validate_id_form};
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// `viewType` of a floor plan View.
pub(crate) const FLOOR_PLAN: &str = "floorPlan";
/// `viewType` of a View in the format from before.
pub(crate) const OLD_PLAN: &str = "plan";
/// The ID prefix of a View and its counter in `id-counters.json`.
pub(crate) const VIEW_PREFIX: &str = "view";

/// `view.json` of a new floor plan View.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FloorPlanViewJson<'a> {
    id: &'a str,
    record_schema_version: i64,
    #[serde(rename = "type")]
    record_type: &'static str,
    view_type: &'static str,
    name: &'a str,
    storey_ref: &'a str,
}

pub(crate) fn is_floor_plan(view: &View) -> bool {
    view.view_type() == FLOOR_PLAN
}

/// The record of the floor plan View of the new Storey `storey_id`, named after it (`name`),
/// with the next ID of `ids`.
pub(crate) fn new_floor_plan_view(
    snapshot: &ProjectSnapshot,
    ids: &mut IdAssignment,
    storey_id: &str,
    name: &str,
) -> ChangedRecord {
    floor_plan_view_record(snapshot, &ids.next_id(VIEW_PREFIX), storey_id, name)
}

/// „Grundriss-View anlegen“ (#595): the records of the floor plan View of the Storey `storey_id`,
/// which has none, e.g. after a merge that took the Storey alone. An ID that is no Storey and a
/// Storey that has its View are an invalid change.
pub(crate) fn create_floor_plan_view(
    snapshot: &ProjectSnapshot,
    storey_id: &str,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let storey = snapshot
        .first_storey(storey_id)
        .ok_or_else(|| ProjectKernelError::invalid_change(format!("{storey_id} is no Storey")))?;
    if let Some(view) = snapshot.floor_plan_view(storey_id) {
        return Err(ProjectKernelError::invalid_change(format!(
            "Storey {storey_id} already has the floor plan View {}",
            view.id()
        )));
    }
    let mut ids = IdAssignment::new(snapshot);
    let view = new_floor_plan_view(snapshot, &mut ids, storey_id, storey.name());
    Ok(std::iter::once(view).chain(ids.changed_record()).collect())
}

/// The record of the floor plan View `id` of the Storey `storey_id`, called `name`.
pub(crate) fn floor_plan_view_record(
    snapshot: &ProjectSnapshot,
    id: &str,
    storey_id: &str,
    name: &str,
) -> ChangedRecord {
    let text = format_project_record(&FloorPlanViewJson {
        id,
        record_schema_version: RECORD_SCHEMA_VERSION,
        record_type: "view",
        view_type: FLOOR_PLAN,
        name,
        storey_ref: storey_id,
    });
    ChangedRecord::new(snapshot, view_record_path(id), Some(text))
}

/// Path of the record of the View `id`, relative to the project folder.
pub(crate) fn view_record_path(id: &str) -> PathBuf {
    PathBuf::from(format!("views/{id}/view.json"))
}

/// The floor plan View of the Storey `storey_id` with the Storey's new name `to`; `None` if it
/// has none, or one that is not called like the Storey before (`from`), which keeps its name.
pub(crate) fn renamed_floor_plan_view(
    snapshot: &ProjectSnapshot,
    storey_id: &str,
    from: &str,
    to: &str,
) -> Option<ChangedRecord> {
    let view = snapshot.floor_plan_view(storey_id)?;
    if from == to || view.name() != Some(from) {
        return None;
    }
    let mut json = snapshot.record(view.record_path())?.json()?.clone();
    json.as_object_mut()?
        .insert("name".to_string(), Value::from(to));
    Some(ChangedRecord::new(
        snapshot,
        view.record_path(),
        Some(format_project_record(&json)),
    ))
}

/// The records of the floor plan View of the deleted Storey `storey_id` as deleted: the View
/// with its Annotation Objects, View Overrides and Saved Views, whose IDs `ids` keeps from
/// coming back.
pub(crate) fn deleted_floor_plan_view(
    snapshot: &ProjectSnapshot,
    ids: &mut IdAssignment,
    storey_id: &str,
) -> Vec<ChangedRecord> {
    let folders: Vec<&Path> = snapshot
        .floor_plan_views(storey_id)
        .filter_map(|view| view.record_path().parent())
        .collect();
    let saved_views: Vec<&Path> = snapshot
        .floor_plan_views(storey_id)
        .flat_map(|view| snapshot.saved_views_of(view.id()))
        .map(|saved_view| saved_view.record_path())
        .collect();
    snapshot
        .records()
        .iter()
        .filter(|record| {
            let path = record.relative_path();
            saved_views.contains(&path) || folders.iter().any(|folder| path.starts_with(folder))
        })
        .map(|record| {
            if let Some(id) = record.json().and_then(|json| string_field(json, "id")) {
                ids.retire(id);
            }
            ChangedRecord::new(snapshot, record.relative_path(), None)
        })
        .collect()
}

/// The rules of a View by its `viewType`: a floor plan View has an ID of the forms of ADR 0019
/// with the prefix `view` and is the only one of a Storey of the project; one in the old
/// format has no rules beyond those of every View; any other `viewType` is unknown.
pub(crate) fn validate_view_type(
    record: &ProjectRecord,
    json: &Value,
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let path = record.relative_path();
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let error = |message: String, code: &'static str| {
        ValidationDiagnostic::error(Some(path.to_path_buf()), message).with_code(code)
    };
    match string_field(json, "viewType") {
        Some(FLOOR_PLAN) => {}
        // A missing one is reported with the fields of every View.
        Some(OLD_PLAN) | None => return,
        Some(other) => {
            diagnostics.push(error(
                format!("View {id} has the unknown viewType {other}"),
                "unknownViewType",
            ));
            return;
        }
    }

    validate_id_form(record, json, "View", snapshot, diagnostics);
    if !has_id_prefix(id, VIEW_PREFIX) {
        diagnostics.push(error(
            format!("View id {id} must begin with {VIEW_PREFIX}-"),
            "idPrefixMismatch",
        ));
    }
    let Some(storey_id) = string_field(json, "storeyRef") else {
        diagnostics.push(error(
            format!("floor plan View {id} must name its Storey in storeyRef"),
            "viewStoreyMissing",
        ));
        return;
    };
    if snapshot.first_storey(storey_id).is_none() {
        diagnostics.push(error(
            format!("floor plan View {id} references missing Storey {storey_id}"),
            "viewStoreyMissing",
        ));
    } else if let Some(first) = snapshot
        .floor_plan_view(storey_id)
        .filter(|first| first.record_path() != path)
    {
        diagnostics.push(error(
            format!(
                "Storey {storey_id} already has the floor plan View {}",
                first.id()
            ),
            "secondFloorPlanView",
        ));
    }
}

/// A warning for each Storey without a floor plan View. A project without any such View, as
/// one from before, has none.
pub(crate) fn validate_storeys_have_views(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    if !snapshot.views().iter().any(is_floor_plan) {
        return;
    }
    let Some(record) = snapshot.record(crate::representation::STOREYS_RECORD) else {
        return;
    };
    for storey in snapshot.storeys() {
        if snapshot.floor_plan_view(storey.id()).is_none() {
            diagnostics.push(
                ValidationDiagnostic::entity_warning(
                    record,
                    storey.id(),
                    format!("Storey {} has no floor plan View", storey.id()),
                )
                .with_code("storeyWithoutFloorPlanView"),
            );
        }
    }
}

/// Whether the View an Annotation Object or View Override (`label`) lies under exists: it goes
/// with its folder `views/<view-id>/`.
pub(crate) fn validate_view_of_documentation(
    record: &ProjectRecord,
    json: &Value,
    label: &str,
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let path = record.relative_path();
    let Some(folder) = path.parent().and_then(Path::parent) else {
        return;
    };
    if snapshot.record(folder.join("view.json")).is_some() {
        return;
    }
    diagnostics.push(
        ValidationDiagnostic::error(
            Some(path.to_path_buf()),
            format!(
                "{label} {} belongs to View {}, which is missing",
                string_field(json, "id").unwrap_or("<unknown>"),
                folder.file_name().unwrap_or_default().to_string_lossy()
            ),
        )
        .with_code("viewMissing"),
    );
}
