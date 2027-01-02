//! The View Overrides (#591): how one component is drawn in one View, a Project Record each,
//! `views/<view-id>/overrides/<id>.json` beside the View:
//!
//! ```json
//! {"id":"override-001","recordSchemaVersion":1,"type":"viewOverride",
//!  "overrideType":"graphical",
//!  "references":{"viewRef":"view-001","targetObjectRef":"wall-001"},
//!  "parameters":{"visibility":"visible","pen":3,"color":"#ff0000","fill":"#ffeeee",
//!   "lineTypeRef":"line-type-002"}}
//! ```
//!
//! Each of `parameters` is there only if the override has it. It counts in every Saved View of
//! its View and in no other View, and after the Pen Set, the Umbau-Filter and the
//! Override-Regeln. It changes only the drawing, so that a plan always shows the real model:
//! another `overrideType` than `graphical` and any other field, e.g. `offset`, is a Validation
//! Error, and an invalid change already when it is set.
//!
//! A component has one override per View; „View Override setzen“ changes the one it has. After
//! a merge it may have two (each branch made one): both draw, the later by path before the
//! earlier, field by field, a warning names them, and the next setting makes them one. The
//! override goes with its component (`deletion.rs`, for a promoted detail also
//! `part_promotion.rs`) and with its View (`floor_plan_view.rs`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::appearance::{COLOR, PEN};
use crate::cad_attribute_table::drawing_fields;
use crate::cad_validation::validate_look;
use crate::floor_plan_view::is_floor_plan;
use crate::host_chain::HostChain;
use crate::id_counters::IdAssignment;
use crate::id_scheme::marks_branch_id;
use crate::parameter_schema::ParameterSchema;
use crate::representation::{View, documentation_object_reference, string_field};
use crate::validation::{RECORD_SCHEMA_VERSION, ValidationDiagnostic, validate_id_form};
use crate::writing::format_project_record;
use crate::{
    Appearance, ChangedRecord, ParameterDefinition, ParameterSetting, ProjectKernelError,
    ProjectSnapshot, ViewOverride,
};

/// The only `overrideType`: it changes the drawing and nothing else.
const GRAPHICAL: &str = "graphical";
/// The ID prefix of a View Override and its counter in `id-counters.json`.
const PREFIX: &str = "override";
/// The object with the fields that say how the component is drawn.
const PARAMETERS: &str = "parameters";
/// Every field of the record.
const FIELDS: [&str; 8] = [
    "id",
    "branchId",
    "recordSchemaVersion",
    "type",
    "overrideType",
    "references",
    "status",
    PARAMETERS,
];
/// Every field of its `references`; `relatedObjectRef` is what older projects call
/// `targetObjectRef`.
const REFERENCES: [&str; 3] = ["viewRef", "targetObjectRef", "relatedObjectRef"];

/// Input of „View Override setzen“.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewOverrideSetting {
    /// ID of the floor plan View, e.g. `view-001`.
    pub view_id: String,
    /// IDs of the components, at least one.
    pub entity_ids: Vec<String>,
    /// The fields that change, by the keys of [`view_override_parameter_list`]; without a value
    /// the field goes, and what is below it counts again. The other fields stay.
    pub settings: Vec<ParameterSetting>,
}

/// Input of „View Override zurücksetzen“.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewOverrideReset {
    /// ID of the View, e.g. `view-001`.
    pub view_id: String,
    /// What loses its overrides in the View, at least one: IDs of components, or of the View
    /// Overrides themselves, e.g. of one whose component is missing.
    pub ids: Vec<String>,
}

/// The fields of a View Override, in the order of its dialog: `visibility`, `pen`, `color`,
/// `fill` and `lineTypeRef`, each optional, as an Override-Regel has them.
pub fn view_override_parameter_list() -> Vec<ParameterDefinition> {
    schema().parameter_list()
}

/// The values of `view_override` in `snapshot` for each parameter of
/// [`view_override_parameter_list`], in its order; `None` for a field it does not have.
pub fn view_override_values(
    snapshot: &ProjectSnapshot,
    view_override: &ViewOverride,
) -> Vec<ParameterSetting> {
    let json = snapshot
        .record(view_override.record_path())
        .and_then(|record| record.json())
        .unwrap_or(&Value::Null);
    schema().copied_values(json)
}

/// Where the value of the parameter `key` of [`view_override_parameter_list`] stands in the
/// record, e.g. `parameters.color`.
pub fn view_override_record_path(key: &str) -> Option<String> {
    schema().field(key).map(|field| field.path.join("."))
}

/// How the View Overrides of `snapshot` draw the components in the floor plan of their Storey,
/// each with the ID of its component, by path: a later one of the same component goes before
/// an earlier one. One whose component is missing or on another Storey than its View draws
/// nothing.
pub fn view_override_appearances(snapshot: &ProjectSnapshot) -> Vec<(&str, &Appearance)> {
    snapshot
        .view_overrides()
        .iter()
        .filter_map(|view_override| {
            let entity_id = view_override.related_object_reference()?;
            let view = view_of_component(snapshot, entity_id)?;
            (view.id() == view_override.view_id())
                .then_some((entity_id, view_override.appearance()))
        })
        .collect()
}

/// The floor plan View of `snapshot` that draws the component `entity_id`, the one of its Storey:
/// only there a View Override changes how it is drawn.
pub fn view_of_component<'s>(snapshot: &'s ProjectSnapshot, entity_id: &str) -> Option<&'s View> {
    snapshot.floor_plan_view(storey_of(snapshot, entity_id)?)
}

/// „View Override setzen“: the IDs of the new overrides, the changed records of the components
/// of `setting` and `id-counters.json`. A component that keeps no field loses its override.
///
/// A View that is no floor plan View of the project, no component or an unknown one, one that
/// is not on the Storey of the View, and a field that is not of
/// [`view_override_parameter_list`] or a value of another kind are an invalid change.
pub(crate) fn set_view_override(
    snapshot: &ProjectSnapshot,
    setting: &ViewOverrideSetting,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let schema = schema();
    for field in &setting.settings {
        if schema.field(&field.key).is_none() {
            return Err(ProjectKernelError::invalid_change(only_drawing(&field.key)));
        }
        schema.check(field)?;
    }
    let view = existing_view(snapshot, &setting.view_id)?;
    let storey_id = view
        .storey_reference()
        .filter(|_| is_floor_plan(view))
        .ok_or_else(|| {
            ProjectKernelError::invalid_change(format!("{} is no floor plan View", view.id()))
        })?;
    if setting.entity_ids.is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "a View Override needs at least one component",
        ));
    }

    let mut existing: BTreeMap<&str, Vec<&ViewOverride>> = BTreeMap::new();
    for view_override in snapshot.view_overrides_of(view.id()) {
        if let Some(entity_id) = view_override.related_object_reference() {
            existing.entry(entity_id).or_default().push(view_override);
        }
    }
    let mut ids = IdAssignment::new(snapshot);
    let mut new_ids = Vec::new();
    let mut records = Vec::new();
    let mut seen = BTreeSet::new();
    for entity_id in &setting.entity_ids {
        if !seen.insert(entity_id.as_str()) {
            continue;
        }
        if snapshot.first_object(entity_id).is_none() {
            return Err(ProjectKernelError::invalid_change(format!(
                "{entity_id} is no 3D Object of the project"
            )));
        }
        if storey_of(snapshot, entity_id) != Some(storey_id) {
            return Err(ProjectKernelError::invalid_change(format!(
                "{entity_id} is not on Storey {storey_id}, which View {} shows",
                view.id()
            )));
        }
        let overrides = existing
            .get(entity_id.as_str())
            .map_or(&[][..], Vec::as_slice);
        let mut json = joined(snapshot, overrides).unwrap_or_else(|| {
            json!({
                "id": null,
                "recordSchemaVersion": RECORD_SCHEMA_VERSION,
                "type": "viewOverride",
                "overrideType": GRAPHICAL,
                "references": { "viewRef": view.id(), "targetObjectRef": entity_id },
            })
        });
        for field in schema.in_field_order(&setting.settings) {
            schema.write(&mut json, field);
        }
        let empty = json
            .get(PARAMETERS)
            .and_then(Value::as_object)
            .is_none_or(|fields| fields.is_empty());

        let (kept, gone) = match overrides.split_first() {
            _ if empty => (None, overrides),
            Some((first, others)) => (Some(first.record_path().to_path_buf()), others),
            None => {
                let id = ids.next_id(PREFIX);
                json["id"] = Value::from(id.as_str());
                let path = record_path(view.id(), &id);
                new_ids.push(id);
                (Some(path), overrides)
            }
        };
        if let Some(path) = kept {
            let unchanged = snapshot.record(&path).and_then(|record| record.json()) == Some(&json);
            if !unchanged {
                let text = format_project_record(&json);
                records.push(ChangedRecord::new(snapshot, path, Some(text)));
            }
        }
        records.extend(deleted(snapshot, &mut ids, gone.iter().copied()));
    }
    records.extend(ids.changed_record());
    Ok((new_ids, records))
}

/// „View Override zurücksetzen“: the overrides of `reset` as deleted records, whose IDs never
/// come back, and `id-counters.json`. A component without an override in the View stays as it
/// is. A View the project lacks, no ID and one that is neither a component nor a View Override
/// of the View are an invalid change.
pub(crate) fn reset_view_overrides(
    snapshot: &ProjectSnapshot,
    reset: &ViewOverrideReset,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let view = existing_view(snapshot, &reset.view_id)?;
    if reset.ids.is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "nothing to reset: no ID given",
        ));
    }
    let named: BTreeSet<&str> = reset.ids.iter().map(String::as_str).collect();
    let mut found = BTreeSet::new();
    let mut gone = Vec::new();
    for view_override in snapshot.view_overrides_of(view.id()) {
        let hits: Vec<&str> = std::iter::once(view_override.id())
            .chain(view_override.related_object_reference())
            .filter(|id| named.contains(id))
            .collect();
        if !hits.is_empty() {
            gone.push(view_override);
        }
        found.extend(hits);
    }
    if let Some(id) = named
        .iter()
        .find(|id| !found.contains(*id) && snapshot.first_object(id).is_none())
    {
        return Err(ProjectKernelError::invalid_change(format!(
            "{id} is neither a component nor a View Override of View {}",
            view.id()
        )));
    }
    let mut ids = IdAssignment::new(snapshot);
    let mut records = deleted(snapshot, &mut ids, gone);
    records.extend(ids.changed_record());
    Ok(records)
}

/// The View Overrides of the components `entity_ids`, in every View, as deleted records, whose
/// IDs `ids` keeps from coming back: they go with their component.
pub(crate) fn deleted_view_overrides_of(
    snapshot: &ProjectSnapshot,
    ids: &mut IdAssignment<'_>,
    entity_ids: &BTreeSet<&str>,
) -> Vec<ChangedRecord> {
    let overrides = snapshot.view_overrides().iter().filter(|view_override| {
        view_override
            .related_object_reference()
            .is_some_and(|id| entity_ids.contains(id))
    });
    deleted(snapshot, ids, overrides)
}

fn deleted<'s>(
    snapshot: &'s ProjectSnapshot,
    ids: &mut IdAssignment<'_>,
    overrides: impl IntoIterator<Item = &'s ViewOverride>,
) -> Vec<ChangedRecord> {
    overrides
        .into_iter()
        .map(|view_override| {
            ids.retire(view_override.id());
            ChangedRecord::new(snapshot, view_override.record_path(), None)
        })
        .collect()
}

/// The checks of the View Overrides beyond those of every record of a View: the form of the
/// ID, only the fields that change the drawing, a `viewRef` that names the View it lies under,
/// and values and a Line Type a drawing can have. One that draws nothing, because it names no
/// component or one on another Storey, and the second one of a component in a View are a
/// warning; one whose component is missing is warned with the Annotation Objects.
pub(crate) fn validate_view_overrides(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    if snapshot.view_overrides().is_empty() {
        return;
    }
    let schema = schema();
    let mut first_of: BTreeMap<(&str, &str), &str> = BTreeMap::new();
    for view_override in snapshot.view_overrides() {
        let Some(record) = snapshot.record(view_override.record_path()) else {
            continue;
        };
        let Some(json) = record.json() else {
            continue;
        };
        let id = view_override.id();
        // An older project may have an ID of any form; a Branch ID keeps to ADR 0019.
        if marks_branch_id(id) || json.get("branchId").is_some() {
            validate_id_form(record, json, "View Override", snapshot, diagnostics);
        }

        let error = |message: String| {
            ValidationDiagnostic::entity_error(
                record,
                Some(id),
                format!("View Override {id} {message}"),
            )
        };
        if let Some(other) = string_field(json, "overrideType").filter(|other| *other != GRAPHICAL)
        {
            diagnostics.push(
                error(format!(
                    "has the overrideType {other}: it must be {GRAPHICAL}, because a View \
                     Override changes only how a component is drawn, never its geometry"
                ))
                .with_code("viewOverrideType"),
            );
        }
        let parameters = json.get(PARAMETERS);
        let drawing: Vec<&str> = schema
            .fields()
            .iter()
            .map(|field| field.definition.key.as_str())
            .collect();
        for (object, known) in [
            (Some(json), &FIELDS[..]),
            (json.get("references"), &REFERENCES[..]),
            (parameters, &drawing[..]),
        ] {
            for field in object
                .and_then(Value::as_object)
                .into_iter()
                .flat_map(|fields| fields.keys())
                .filter(|field| !known.contains(&field.as_str()))
            {
                diagnostics.push(error(only_drawing(field)).with_code("viewOverrideField"));
            }
        }
        match parameters {
            Some(parameters) if parameters.is_object() => {
                validate_look(snapshot, record, &schema, id, parameters, diagnostics)
            }
            Some(_) => diagnostics.push(error(format!("{PARAMETERS} must be an object"))),
            None => {}
        }

        let view = snapshot
            .record(view_path(view_override.view_id()))
            .and_then(|record| record.json())
            .and_then(|json| string_field(json, "id"));
        if let (Some(named), Some(view)) = (view_override.view_reference(), view)
            && named != view
        {
            diagnostics.push(error(format!(
                "names View {named} in viewRef, but belongs to View {view}"
            )));
        }

        let warning = |message: String| {
            ValidationDiagnostic::entity_warning(
                record,
                id,
                format!("View Override {id} {message}"),
            )
        };
        let Some(entity_id) = view_override.related_object_reference() else {
            diagnostics.push(warning(
                "names no component in targetObjectRef, so it changes nothing".to_string(),
            ));
            continue;
        };
        if let Some(first) = first_of.get(&(view_override.view_id(), entity_id)) {
            diagnostics.push(
                warning(format!(
                    "is the second one of {entity_id} in View {} beside {first}; where both say \
                     something, it counts",
                    view_override.view_id()
                ))
                .with_code("secondViewOverride"),
            );
        } else {
            first_of.insert((view_override.view_id(), entity_id), id);
        }
        let shown = existing_view(snapshot, view_override.view_id())
            .ok()
            .filter(|view| is_floor_plan(view))
            .and_then(View::storey_reference);
        if let (Some(shown), Some(storey)) = (shown, storey_of(snapshot, entity_id))
            && shown != storey
        {
            diagnostics.push(
                warning(format!(
                    "changes nothing: {entity_id} is on Storey {storey}, but View {} shows \
                     Storey {shown}",
                    view_override.view_id()
                ))
                .with_code("viewOverrideStorey"),
            );
        }
    }
}

/// The schema of the fields under `parameters`.
fn schema() -> ParameterSchema {
    let fields = drawing_fields()
        .into_iter()
        .map(|field| {
            let path = format!("{PARAMETERS}.{}", field.definition.key);
            field.at(&path)
        })
        .collect();
    ParameterSchema::new("a View Override", fields)
}

/// Why `field` cannot be in a View Override.
fn only_drawing(field: &str) -> String {
    format!(
        "{field} is no field of a View Override, which changes only how a component is drawn, \
         never its geometry"
    )
}

/// The View `id` of `snapshot`; an ID that is no View is an invalid change.
fn existing_view<'s>(
    snapshot: &'s ProjectSnapshot,
    id: &str,
) -> Result<&'s View, ProjectKernelError> {
    snapshot
        .views()
        .iter()
        .find(|view| view.id() == id)
        .ok_or_else(|| ProjectKernelError::invalid_change(format!("{id} is no View")))
}

/// The Storey in whose floor plan the component `id` is drawn; for a Subblock at any depth that
/// of its topmost Block.
fn storey_of<'s>(snapshot: &'s ProjectSnapshot, id: &str) -> Option<&'s str> {
    HostChain::of(snapshot, snapshot.first_object(id)?).base_storey()
}

/// The JSON of the first of the `overrides` of a component in a View with what the later ones
/// say over it, as they are drawn, and without the `status`, which is done with once the
/// override is set anew; `None` without any.
fn joined(snapshot: &ProjectSnapshot, overrides: &[&ViewOverride]) -> Option<Value> {
    let json_of = |view_override: &ViewOverride| {
        snapshot
            .record(view_override.record_path())
            .and_then(|record| record.json())
    };
    let (first, others) = overrides.split_first()?;
    let mut json = json_of(first)?.clone();
    let record = json.as_object_mut()?;
    record.shift_remove("status");
    for other in others {
        let Some(upper) = json_of(other)
            .and_then(|json| json.get(PARAMETERS))
            .and_then(Value::as_object)
        else {
            continue;
        };
        let lower = record.entry(PARAMETERS).or_insert_with(|| json!({}));
        let Some(lower) = lower.as_object_mut() else {
            continue;
        };
        // A pen brings its own colour.
        if upper.contains_key(PEN) {
            lower.shift_remove(COLOR);
        }
        for (field, value) in upper {
            lower.insert(field.clone(), value.clone());
        }
    }
    Some(json)
}

/// `views/<view-id>/view.json`.
fn view_path(view_id: &str) -> PathBuf {
    Path::new("views").join(view_id).join("view.json")
}

/// `views/<view-id>/overrides/<id>.json`.
fn record_path(view_id: &str, id: &str) -> PathBuf {
    Path::new("views")
        .join(view_id)
        .join("overrides")
        .join(format!("{id}.json"))
}

/// The ID of the component the record `json` of a View Override draws.
pub(crate) fn target_of(json: &Value) -> Option<&str> {
    documentation_object_reference(json)
}
