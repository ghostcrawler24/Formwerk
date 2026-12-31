//! „Attribute ändern“ (`ChangeCadAttributes`): creating, changing and deleting entries of
//! the CAD Attributes under `cad/`, any number of them and of any kind, in one change. Like
//! a tool, each kind is described as a parameter list, whose keys are the
//! fields of an entry; the attribute editor of the UI is built from it. It also says how
//! often each entry is used, so the editor can grey out deleting it.
//!
//! What the list does not allow (an unknown ID or key, a value of the wrong kind) is an
//! invalid change. A value it allows but the project may not have (an empty name, a Layer
//! that a component still uses being deleted) is written, and validation blocks it through
//! the reference that no longer resolves.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use crate::cad_attribute_table::USE_WITH;
use crate::cad_attributes::{CadAttributeKind, cad_record_text, lists_use};
use crate::component::component_module;
use crate::component::opening::details::edit_values;
use crate::component::renovation::STATUSES as RENOVATION_STATUSES;
use crate::component::types::{TYPE_REF, all_types, assign, next_code_among, types_of_attribute};
use crate::component_kind::ComponentKind;
use crate::connection::RecordEdits;
use crate::host_chain::attribute_holder;
use crate::id_counters::IdAssignment;
use crate::model_view_options;
use crate::object_parameters::{
    ParameterDefinition, ParameterKind, ParameterSetting, ParameterValue,
};
use crate::override_rules::CRITERIA_SET;
use crate::parameter_schema::ParameterSchema;
use crate::renovation_filters::{self, LINE_TYPE};
use crate::representation::string_field;
use crate::side_surfaces::side_surface_ids;
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::{CadAttribute, ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// One edit of „Attribute ändern“.
#[derive(Debug, Clone, PartialEq)]
pub enum CadAttributeEdit {
    /// A new entry of `kind` with the values of `settings`, at the end of its file, with the
    /// next ID of its kind.
    Create {
        kind: CadAttributeKind,
        settings: Vec<ParameterSetting>,
    },
    /// The entry `id` gets the values of `settings` and keeps every other field.
    Change {
        id: String,
        settings: Vec<ParameterSetting>,
    },
    /// The entry `id` leaves its file; its ID is never given out again.
    Delete { id: String },
}

/// The parameter list of the entries of `kind`, in the order of the editor: the definitions
/// of the fields of its table (see `cad_attribute_table.rs`). Pens, line families, the
/// layers of an Assembly and the dashes of a Line Type are tables, a row per pen, line
/// family, layer or dash, in their order.
///
/// The bounds are those of validation. A value outside them is still written if sent, and
/// validation blocks it.
pub fn cad_attribute_parameter_list(kind: CadAttributeKind) -> Vec<ParameterDefinition> {
    kind.table().schema().parameter_list()
}

/// Where the value of the parameter `key` of [`cad_attribute_parameter_list`] of `kind`
/// stands in an entry, with dots, e.g. `values.frame.depth` for `frame.depth` of a Window
/// Type; `None` for a key that is no parameter.
pub fn cad_attribute_record_path(kind: CadAttributeKind, key: &str) -> Option<String> {
    let schema = kind.table().schema();
    schema.field(key).map(|field| field.path.join("."))
}

/// The values of a new entry of `kind` in `snapshot`, for each parameter of its list: a
/// valid entry, e.g. „Neuer Layer“, shown, or „Neuer Baustoff“ with the first Hatch Pattern
/// for the cut and the first Surface of the project; a new Hatch Pattern or Assembly is for
/// every use.
pub fn new_cad_attribute_values(
    snapshot: &ProjectSnapshot,
    kind: CadAttributeKind,
) -> Vec<ParameterSetting> {
    kind.table().schema().initial_values(snapshot)
}

/// The values of `entry` for each parameter of the list of its kind, in its order; where the
/// entry has none, the standard value of the field (e.g. a Layer's `wireframe` or `locked`,
/// open, #171) or `None`.
pub fn cad_attribute_values(entry: &CadAttribute) -> Vec<ParameterSetting> {
    let table = entry.kind().table();
    let schema = table.schema();
    schema
        .fields()
        .iter()
        .map(|field| {
            let key = &field.definition.key;
            ParameterSetting {
                value: use_with_value(entry, key)
                    .or_else(|| table.read(&schema, entry.json(), key)),
                key: key.clone(),
            }
        })
        .collect()
}

/// The values of `entry`, one of the own entries of a Saved View of `kind` (#594, see
/// [`crate::SavedViewSettings::own_entries`]), like [`cad_attribute_values`]; without the name,
/// which only an Override-Regel has.
pub fn own_values(kind: CadAttributeKind, entry: &Value) -> Vec<ParameterSetting> {
    let table = kind.table();
    let schema = table.schema();
    schema
        .fields()
        .iter()
        .map(|field| field.definition.key.as_str())
        .filter(|key| kind == CadAttributeKind::OverrideRule || *key != "name")
        .map(|key| ParameterSetting {
            key: key.to_string(),
            value: table.read(&schema, entry, key),
        })
        .collect()
}

/// The value of the switch `key` of `entry` if it is one of „Verwenden mit“
/// (`useWith.<use>`): whether the entry is for that use, also without `useWith` (#181).
fn use_with_value(entry: &CadAttribute, key: &str) -> Option<ParameterValue> {
    let use_with = key.strip_prefix(USE_WITH)?.strip_prefix('.')?;
    Some(ParameterValue::Switch(entry.is_used_with(use_with)))
}

/// The values of a new entry of `kind` from each entry Formwerk supplies of that kind, for
/// each parameter of its list: the Pen Sets „Standard“, „Graustufen“ and „Entwurf“ (#184),
/// each with its name and all its pens; the 30 Surfaces of the Oberflächen-Katalog (#189);
/// none for the other kinds.
pub fn supplied_cad_attribute_values(kind: CadAttributeKind) -> Vec<Vec<ParameterSetting>> {
    let table = kind.table();
    let schema = table.schema();
    table
        .supplied()
        .iter()
        .map(|json| schema.copied_values(json))
        .collect()
}

/// How often each CAD Attribute entry of `snapshot` is used, by its ID: the number of 3D
/// Objects (`layerRef`, the type of a window or door `references.typeRef` (#344),
/// `parameters.materialRef`, the Building Materials the record names for the parts of a
/// window, door or stair (those of a promoted detail in its `part`), `parameters.assemblyRef`,
/// `parameters.cutContourLineTypeRef`, `parameters.boundaryLineTypeRef`, the Surfaces of
/// `parameters.sideSurfaces` and `parameters.surface`) and of other entries (a Building
/// Material's `cutHatchRef` and `surfaceRef`, the `materialRef`, `boundaryLineTypeRef` and
/// `endLineTypeRef` of an Assembly's layers, the Building Materials of the parts of a Window or
/// Door Type, the Line Types of an Umbau-Filter, the Criteria Set and the Line Type of an
/// Override-Regel), of Saved Views (the combination of each kind they name, e.g. the Pen Set, as
/// saved, #583, and what their own values name like such an entry, #594) and of View Overrides
/// (their Line Type, #591) that reference it, each counted once. An unused entry is missing.
pub fn cad_attribute_usages(snapshot: &ProjectSnapshot) -> BTreeMap<String, usize> {
    let mut usages = BTreeMap::new();
    let mut count = |references: BTreeSet<&str>| {
        for id in references {
            *usages.entry(id.to_string()).or_insert(0) += 1;
        }
    };
    // By Component Kind, so that the parameter list is made once per kind and not per component.
    let mut part_materials: BTreeMap<Option<&str>, Vec<String>> = BTreeMap::new();
    for record in snapshot.object_records() {
        let Some(json) = record.json() else {
            continue;
        };
        let part_materials = part_materials
            .entry(string_field(json, "type"))
            .or_insert_with(|| {
                component_module(&ComponentKind::of_record(json))
                    .map(|module| {
                        let list = module.parameter_list().unwrap_or_default();
                        material_pointers(list, |key| module.record_path(key))
                    })
                    .unwrap_or_default()
            });
        let parameters = json.get("parameters");
        let parameter = |key| parameters.and_then(|parameters| string_field(parameters, key));
        // The type of a window or door (#344).
        let type_ref = json
            .get("references")
            .and_then(|references| string_field(references, "typeRef"));
        count(
            [
                string_field(json, "layerRef"),
                type_ref,
                parameter("materialRef"),
                parameter("assemblyRef"),
                parameter("cutContourLineTypeRef"),
                parameter("boundaryLineTypeRef"),
                parameter("surface"),
            ]
            .into_iter()
            .flatten()
            .chain(
                side_surface_ids(json)
                    .into_iter()
                    .map(|(_, surface)| surface),
            )
            .chain(texts_at(json, part_materials))
            .collect(),
        );
    }
    for entry in snapshot.cad_attributes() {
        count(references_of(entry.kind(), entry.json()));
    }
    for saved_view in snapshot.saved_views() {
        let settings = saved_view.settings();
        let combinations = settings.combinations.iter().map(|(_, id)| id.as_str());
        let rules = settings.override_rules.iter().map(String::as_str);
        let own = settings.own.iter().flat_map(|(kind, _)| {
            let entries = settings.own_entries(*kind).unwrap_or_default();
            entries
                .into_iter()
                .flat_map(move |entry| references_of(*kind, entry))
        });
        count(combinations.chain(rules).chain(own).collect());
    }
    for view_override in snapshot.view_overrides() {
        count(
            view_override
                .appearance()
                .line_type
                .as_deref()
                .into_iter()
                .collect(),
        );
    }
    usages
}

/// The IDs of the other CAD Attributes that the entry `json` of `kind` names and that count as
/// used by it.
fn references_of(kind: CadAttributeKind, json: &Value) -> BTreeSet<&str> {
    match kind {
        CadAttributeKind::BuildingMaterial => [
            string_field(json, "cutHatchRef"),
            string_field(json, "surfaceRef"),
        ]
        .into_iter()
        .flatten()
        .collect(),
        CadAttributeKind::Assembly => json
            .get("layers")
            .and_then(Value::as_array)
            .map(|layers| {
                layers
                    .iter()
                    .flat_map(|layer| {
                        ["materialRef", "boundaryLineTypeRef", "endLineTypeRef"]
                            .map(|field| string_field(layer, field))
                    })
                    .flatten()
                    .collect()
            })
            .unwrap_or_default(),
        CadAttributeKind::RenovationFilter => RENOVATION_STATUSES
            .iter()
            .filter_map(|(status, _)| string_field(json.get(status)?, LINE_TYPE))
            .collect(),
        CadAttributeKind::OverrideRule => [
            string_field(json, CRITERIA_SET),
            string_field(json, LINE_TYPE),
        ]
        .into_iter()
        .flatten()
        .collect(),
        kind => {
            let list = cad_attribute_parameter_list(kind);
            let pointers = material_pointers(list, |key| cad_attribute_record_path(kind, key));
            texts_at(json, &pointers).collect()
        }
    }
}

/// The JSON pointers to the Building Materials among the parameters `list`, whose values stand
/// in the record at `record_path` of their key.
fn material_pointers(
    list: Vec<ParameterDefinition>,
    record_path: impl Fn(&str) -> Option<String>,
) -> Vec<String> {
    list.iter()
        .filter(|parameter| {
            parameter.kind == ParameterKind::CadAttribute(CadAttributeKind::BuildingMaterial)
        })
        .filter_map(|parameter| record_path(&parameter.key))
        .map(|path| format!("/{}", path.replace('.', "/")))
        .collect()
}

/// The texts that stand in `json` at `pointers`.
fn texts_at<'j>(json: &'j Value, pointers: &[String]) -> impl Iterator<Item = &'j str> {
    pointers
        .iter()
        .filter_map(|pointer| json.pointer(pointer).and_then(Value::as_str))
}

/// IDs of the 3D Objects of `snapshot` whose `layerRef` names a Layer that is hidden
/// (`visible` false). They are left out of every scene.
pub fn objects_on_hidden_layers(snapshot: &ProjectSnapshot) -> BTreeSet<String> {
    objects_on_layers_where(snapshot, "visible", false)
}

/// IDs of the 3D Objects of `snapshot`, another state of the project than the one a view
/// shows, e.g. the commit the Compare Mode compares with (#386), whose `layerRef` names a Layer
/// that `view` hides: what the view shows of that state goes by the Layers of the view. A
/// Layer `view` does not have goes by `snapshot`.
pub fn objects_on_layers_hidden_in(
    snapshot: &ProjectSnapshot,
    view: &ProjectSnapshot,
) -> BTreeSet<String> {
    let in_view: BTreeSet<&str> = layers(view).map(CadAttribute::id).collect();
    let hidden: BTreeSet<&str> = layers_where(view, "visible", false)
        .chain(layers_where(snapshot, "visible", false).filter(|id| !in_view.contains(id)))
        .collect();
    objects_on(snapshot, &hidden)
}

/// IDs of the 3D Objects of `snapshot` whose `layerRef` names a Layer shown as wireframe
/// (`wireframe` true; without it, false): the 3D view draws only their edges.
pub fn objects_on_wireframe_layers(snapshot: &ProjectSnapshot) -> BTreeSet<String> {
    objects_on_layers_where(snapshot, "wireframe", true)
}

/// IDs of the 3D Objects of `snapshot` whose `layerRef` names a locked Layer (`locked`
/// true; without it, open; #171). They stay in every scene, but nothing selects them.
pub fn objects_on_locked_layers(snapshot: &ProjectSnapshot) -> BTreeSet<String> {
    objects_on_layers_where(snapshot, "locked", true)
}

/// IDs of the 3D Objects of `snapshot` whose `layerRef` names a Layer with `field` equal to
/// `value`.
fn objects_on_layers_where(
    snapshot: &ProjectSnapshot,
    field: &str,
    value: bool,
) -> BTreeSet<String> {
    objects_on(snapshot, &layers_where(snapshot, field, value).collect())
}

/// The Layers of `snapshot`.
fn layers(snapshot: &ProjectSnapshot) -> impl Iterator<Item = &CadAttribute> {
    snapshot
        .cad_attributes()
        .iter()
        .filter(|entry| entry.kind() == CadAttributeKind::Layer)
}

/// IDs of the Layers of `snapshot` with `field` equal to `value`.
fn layers_where<'s>(
    snapshot: &'s ProjectSnapshot,
    field: &'s str,
    value: bool,
) -> impl Iterator<Item = &'s str> {
    layers(snapshot)
        .filter(move |layer| layer.json().get(field).and_then(Value::as_bool) == Some(value))
        .map(CadAttribute::id)
}

/// IDs of the 3D Objects of `snapshot` whose `layerRef`, for a promoted detail that of its host,
/// is one of `layers`.
fn objects_on(snapshot: &ProjectSnapshot, layers: &BTreeSet<&str>) -> BTreeSet<String> {
    snapshot
        .object_records()
        .filter_map(|record| record.json())
        .filter(|json| {
            attribute_holder(snapshot, json)
                .and_then(|holder| string_field(holder, "layerRef"))
                .is_some_and(|layer| layers.contains(layer))
        })
        .filter_map(|json| string_field(json, "id").map(str::to_string))
        .collect()
}

/// „Attribute ändern“: the IDs of the new entries and the changed files under `cad/`, in
/// the order of [`CadAttributeKind::ALL`], then `id-counters.json`. A file without a change
/// is not among them; a kind without a file gets one.
pub(crate) fn change_cad_attributes(
    snapshot: &ProjectSnapshot,
    edits: &[CadAttributeEdit],
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let mut ids = IdAssignment::new(snapshot);
    let mut files: BTreeMap<CadAttributeKind, Value> = BTreeMap::new();
    let mut new_ids = Vec::new();
    let mut components = RecordEdits::new(snapshot);
    let supplied = add_supplied(snapshot, &mut ids, &mut files, edits)?;
    let kind_of = |id: &str| match supplied.iter().find(|(supplied, _)| supplied == id) {
        Some((_, kind)) => Ok(*kind),
        None => kind_of(snapshot, id),
    };
    for edit in edits {
        match edit {
            CadAttributeEdit::Create { kind, settings } => {
                let schema = kind.table().schema();
                check_settings(&schema, settings)?;
                let id = ids.next_id(kind.id_prefix());
                let mut entry = serde_json::json!({ "id": id });
                let entries = entries_of(snapshot, &mut files, *kind)?;
                // A Window or Door Type without a code gets the next free one (#344).
                if !settings.iter().any(|setting| setting.key == "code")
                    && let Some(code) = next_code_among(*kind, &entries.iter().collect::<Vec<_>>())
                {
                    entry["code"] = Value::from(code);
                }
                write(&mut entry, *kind, &schema, settings);
                entries_of(snapshot, &mut files, *kind)?.push(entry);
                new_ids.push(id);
            }
            CadAttributeEdit::Change { id, settings } => {
                let kind = kind_of(id)?;
                let schema = kind.table().schema();
                check_settings(&schema, settings)?;
                let entry = entries_of(snapshot, &mut files, kind)?
                    .iter_mut()
                    .find(|entry| string_field(entry, "id") == Some(id))
                    .filter(|entry| entry.is_object())
                    .ok_or_else(|| no_cad_attribute(id))?;
                write(entry, kind, &schema, settings);
            }
            CadAttributeEdit::Delete { id } => {
                let kind = kind_of(id)?;
                let entries = entries_of(snapshot, &mut files, kind)?;
                let count = entries.len();
                entries.retain(|entry| string_field(entry, "id") != Some(id));
                if entries.len() == count {
                    return Err(no_cad_attribute(id));
                }
                ids.retire(id);
                give_type_values_to_components(snapshot, &mut components, kind, id);
            }
        }
    }

    let mut records = changed_files(snapshot, files);
    records.extend(components.into_changed_records());
    records.extend(ids.changed_record());
    Ok((new_ids, records))
}

/// „Als Kombination speichern…“ of a Saved View (#594): the IDs of the new entries of `kind` with
/// the fields of `entries`, at the end of its file, and the changed records. The fields go over
/// as they are, also one no parameter shows, e.g. `colorBy` of the Pen Set „Umbau“.
pub(crate) fn add_cad_attributes(
    snapshot: &ProjectSnapshot,
    kind: CadAttributeKind,
    entries: Vec<Map<String, Value>>,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let mut ids = IdAssignment::new(snapshot);
    let mut files = BTreeMap::new();
    let creates = [CadAttributeEdit::Create {
        kind,
        settings: Vec::new(),
    }];
    add_supplied(snapshot, &mut ids, &mut files, &creates)?;
    let mut new_ids = Vec::new();
    for fields in entries {
        let id = ids.next_id(kind.id_prefix());
        let mut entry = Map::new();
        entry.insert("id".to_string(), Value::from(id.as_str()));
        entry.extend(fields);
        entries_of(snapshot, &mut files, kind)?.push(Value::Object(entry));
        new_ids.push(id);
    }
    let mut records = changed_files(snapshot, files);
    records.extend(ids.changed_record());
    Ok((new_ids, records))
}

/// A project without the file of the Umbau-Filters or of the Modellansichtsoptionen gets the
/// supplied ones with the first change of that kind (#586, #588), so that they stay beside a new
/// one: puts them into `files` and gives their IDs with the kind.
fn add_supplied(
    snapshot: &ProjectSnapshot,
    ids: &mut IdAssignment<'_>,
    files: &mut BTreeMap<CadAttributeKind, Value>,
    edits: &[CadAttributeEdit],
) -> Result<Vec<(String, CadAttributeKind)>, ProjectKernelError> {
    let mut supplied = Vec::new();
    for (kind, entries) in supplied_without_file(snapshot, edits) {
        for entry in &entries {
            if let Some(id) = string_field(entry, "id") {
                ids.retire(id);
                supplied.push((id.to_string(), kind));
            }
        }
        entries_of(snapshot, files, kind)?.extend(entries);
    }
    Ok(supplied)
}

/// Those of `files` that differ from what `snapshot` has, as changed records.
fn changed_files(
    snapshot: &ProjectSnapshot,
    files: BTreeMap<CadAttributeKind, Value>,
) -> Vec<ChangedRecord> {
    files
        .into_iter()
        .map(|(kind, json)| {
            ChangedRecord::new(
                snapshot,
                kind.record_path(),
                Some(cad_record_text(kind, &json)),
            )
        })
        .filter(|record| record.before() != record.after())
        .collect()
}

/// The supplied entries that `snapshot` has without their file (#586, #588), for each kind of
/// those that `edits` change.
fn supplied_without_file(
    snapshot: &ProjectSnapshot,
    edits: &[CadAttributeEdit],
) -> Vec<(CadAttributeKind, Vec<Value>)> {
    [
        (
            CadAttributeKind::RenovationFilter,
            renovation_filters::entries_without_file as fn() -> Vec<Value>,
        ),
        (
            CadAttributeKind::ModelViewOptions,
            model_view_options::entries_without_file,
        ),
    ]
    .into_iter()
    .filter(|(kind, _)| snapshot.record(kind.record_path()).is_none())
    .filter_map(|(kind, entries_without_file)| {
        let entries = entries_without_file();
        let concerned = edits.iter().any(|edit| match edit {
            CadAttributeEdit::Create { kind: of, .. } => *of == kind,
            CadAttributeEdit::Change { id, .. } | CadAttributeEdit::Delete { id } => entries
                .iter()
                .any(|entry| string_field(entry, "id") == Some(id)),
        });
        concerned.then_some((kind, entries))
    })
    .collect()
}

/// „Attribute ändern“ of Window and Door Types only (`ChangeOpeningTypes`, #434), as the AI
/// proposes it: the same as [`change_cad_attributes`], but an edit of an entry of another
/// kind (a new one of that kind, or an existing one by its ID) is an invalid change that
/// names the kind.
pub(crate) fn change_opening_types(
    snapshot: &ProjectSnapshot,
    edits: &[CadAttributeEdit],
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    for edit in edits {
        let kind = match edit {
            CadAttributeEdit::Create { kind, .. } => *kind,
            CadAttributeEdit::Change { id, .. } | CadAttributeEdit::Delete { id } => {
                kind_of(snapshot, id)?
            }
        };
        if types_of_attribute(kind).is_none() {
            let entry = match edit {
                CadAttributeEdit::Create { .. } => "a new entry".to_string(),
                CadAttributeEdit::Change { id, .. } | CadAttributeEdit::Delete { id } => id.clone(),
            };
            let types: Vec<&str> = all_types().map(|types| types.kind().label()).collect();
            return Err(ProjectKernelError::invalid_change(format!(
                "{entry} is of the kind {}, not a {}",
                kind.label(),
                types.join(" or ")
            )));
        }
    }
    change_cad_attributes(snapshot, edits)
}

/// Deleting the type `type_id` (#346), e.g. a Window Type: each component that names it gets
/// the values it resolved to into its own record and loses `typeRef`, as „Kein Typ“ does
/// (`assign`), so that deleting a used type breaks nothing. Nothing for another kind.
fn give_type_values_to_components(
    snapshot: &ProjectSnapshot,
    components: &mut RecordEdits<'_>,
    kind: CadAttributeKind,
    type_id: &str,
) {
    let Some(types) = types_of_attribute(kind) else {
        return;
    };
    let users: Vec<String> = snapshot
        .objects()
        .iter()
        .filter(|object| *object.kind() == types.component)
        .filter(|object| {
            snapshot
                .record(object.record_path())
                .and_then(|record| record.json())
                .and_then(|json| json.get("references")?.get(TYPE_REF)?.as_str())
                == Some(type_id)
        })
        .map(|object| object.id().to_string())
        .collect();
    for id in users {
        edit_values(components, &id, |json| assign(snapshot, types, json, None));
    }
}

/// Whether each of `settings` names a parameter of the list of `schema` with a value of its
/// kind.
pub(crate) fn check_settings(
    schema: &ParameterSchema,
    settings: &[ParameterSetting],
) -> Result<(), ProjectKernelError> {
    settings
        .iter()
        .try_for_each(|setting| schema.check(setting))
}

/// The kind of the entry `id` of `snapshot`.
fn kind_of(snapshot: &ProjectSnapshot, id: &str) -> Result<CadAttributeKind, ProjectKernelError> {
    snapshot
        .cad_attribute(id)
        .map(CadAttribute::kind)
        .ok_or_else(|| no_cad_attribute(id))
}

fn no_cad_attribute(id: &str) -> ProjectKernelError {
    ProjectKernelError::invalid_change(format!("{id} is no CAD Attribute of the project"))
}

/// The `entries` of the file of `kind` as this change leaves it, read from `snapshot` the
/// first time; a new, empty file if the project has none.
fn entries_of<'f>(
    snapshot: &ProjectSnapshot,
    files: &'f mut BTreeMap<CadAttributeKind, Value>,
    kind: CadAttributeKind,
) -> Result<&'f mut Vec<Value>, ProjectKernelError> {
    let path = kind.record_path();
    let json = match files.entry(kind) {
        Entry::Occupied(entry) => entry.into_mut(),
        Entry::Vacant(entry) => entry.insert(match snapshot.record(path) {
            Some(record) => record.json().cloned().ok_or_else(|| unreadable(path))?,
            None => serde_json::json!({
                "recordSchemaVersion": RECORD_SCHEMA_VERSION,
                "entries": [],
            }),
        }),
    };
    json.get_mut("entries")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| unreadable(path))
}

fn unreadable(path: &str) -> ProjectKernelError {
    ProjectKernelError::invalid_change(format!("{path} has no readable entries"))
}

/// Writes `settings`, checked with [`check_settings`], into `entry`, an entry of `kind`, as
/// „Attribute ändern“ does.
pub(crate) fn write_settings(
    entry: &mut Value,
    kind: CadAttributeKind,
    settings: &[ParameterSetting],
) {
    write(entry, kind, &kind.table().schema(), settings);
}

/// Writes `settings` into `entry`, an entry of `kind` with the fields of `schema`, each at
/// its path (see [`ParameterSchema::write`]): no value removes the field, or makes it `null`
/// where the format wants that (no background pen, no texture); an object left empty goes
/// too. Besides, a Hatch Pattern that is `solid` has no line families, a Line Type that is
/// `solid` no dashes; a criterion of a Criteria Set without value has the value `null`. The
/// switches of „Verwenden mit“ go into the list `useWith` (see [`write_use_with`]).
fn write(
    entry: &mut Value,
    kind: CadAttributeKind,
    schema: &ParameterSchema,
    settings: &[ParameterSetting],
) {
    let Some(fields) = entry.as_object_mut() else {
        return;
    };
    write_use_with(fields, kind, settings);
    for setting in settings {
        if use_with_switch(setting).is_none() {
            kind.table().write(schema, entry, setting);
        }
    }
    let Some(entry) = entry.as_object_mut() else {
        return;
    };
    if kind == CadAttributeKind::HatchPattern
        && entry.get("kind").and_then(Value::as_str) == Some("solid")
    {
        entry.shift_remove("lines");
    }
    if kind == CadAttributeKind::LineType
        && entry.get("kind").and_then(Value::as_str) == Some("solid")
    {
        entry.shift_remove("dashes");
    }
    if kind == CadAttributeKind::CriteriaSet
        && let Some(criteria) = entry.get_mut("criteria").and_then(Value::as_array_mut)
    {
        for criterion in criteria.iter_mut().filter_map(Value::as_object_mut) {
            criterion.entry("value").or_insert(Value::Null);
        }
    }
}

/// Writes the switches `useWith.<use>` of `settings` into the list `useWith` of `entry`, an
/// entry of `kind`: the uses of the kind that are switched on, or that the entry has and
/// `settings` do not switch, in the order of [`CadAttributeKind::uses`]. An entry without
/// the list counts as having every use; one that gets no switch keeps its list or its lack
/// of one.
fn write_use_with(
    entry: &mut Map<String, Value>,
    kind: CadAttributeKind,
    settings: &[ParameterSetting],
) {
    let switches: Vec<(&str, bool)> = settings.iter().filter_map(use_with_switch).collect();
    if switches.is_empty() {
        return;
    }
    let had = |use_with: &str| lists_use(entry.get(USE_WITH), use_with);
    let uses: Vec<Value> = kind
        .uses()
        .iter()
        .filter(|use_with| {
            switches
                .iter()
                .rev()
                .find(|(switched, _)| switched == *use_with)
                .map_or_else(|| had(use_with), |(_, on)| *on)
        })
        .map(|use_with| Value::from(*use_with))
        .collect();
    entry.insert(USE_WITH.to_string(), Value::Array(uses));
}

/// The use and its state if `setting` is a switch of „Verwenden mit“ (`useWith.<use>`).
fn use_with_switch(setting: &ParameterSetting) -> Option<(&str, bool)> {
    let use_with = setting.key.strip_prefix(USE_WITH)?.strip_prefix('.')?;
    match setting.value {
        Some(ParameterValue::Switch(on)) => Some((use_with, on)),
        _ => None,
    }
}
