//! Validation of the CAD Attributes under `cad/` and of the references of 3D Objects to
//! them: the format of every entry, resolved references between entries and from 3D
//! Objects, pen numbers from 1 to 255 and Pen Sets that have each of them, at least one Pen
//! Set in `cad/pen-sets.json` (#184). Duplicate IDs are checked with all
//! other Project Entities in `validation.rs`. A criterion of a Criteria Set that does not
//! fit is an error; one naming a Layer, Assembly, Building Material or Storey that does not
//! exist is only a warning, it hits nothing for it (#161). So is a Layer Combination naming
//! a Layer that does not exist, which applying it passes over (#176), and an Override-Regel
//! without a Criteria Set that exists, which hits nothing (#590).
//!
//! Each file is checked entry by entry in file order, the files in the order of
//! [`CadAttributeKind::ALL`]; for an entry first its format, then its references, then its
//! pen numbers; for a Pen Set first each pen, then the pens it lacks.
//!
//! The bounds of a number, e.g. the opacity of a Hatch Pattern from 0 to 100, are those of
//! its definition in the table of the kind (`cad_attribute_table.rs`), and so are the words
//! for them in a message; only the rules beyond a field stand here, e.g. that a Pen Set has
//! each pen once.

use std::collections::BTreeSet;

use serde::Deserialize;
use serde_json::Value;

use crate::appearance::{COLOR, FILL, PEN, VISIBILITIES, VISIBILITY};
use crate::cad_attribute_table::pen_number_definition;
use crate::component::component_module;
use crate::component::contour::CUT_CONTOUR_LINE_TYPE_REF;
use crate::component::opening::details::{material_references, type_material_references};
use crate::component::renovation::STATUSES as RENOVATION_STATUSES;
use crate::component::types::{all_types, types_of_attribute, value_errors};
use crate::component_kind::ComponentKind;
use crate::criteria::{CriterionReference, check_criterion};
use crate::hatch_orientation::{HATCH_ORIENTATION, is_hatch_orientation};
use crate::model_view_options::{
    ASSEMBLIES, ASSEMBLY_DISPLAYS, DISPLAY, HATCHES, kinds_with_plan_displays,
};
use crate::object_parameters::ParameterDefinition;
use crate::override_rules::{CRITERIA_SET, FIELDS as OVERRIDE_RULE_FIELDS};
use crate::parameter_schema::ParameterSchema;
use crate::renovation_filters::{LINE_TYPE, VISIBLE};
use crate::representation::{cad_entries, string_field};
use crate::side_surfaces::{ALL_SIDES, SIDE_SURFACES, sides_of};
use crate::validation::{ValidationDiagnostic, require_schema_version};
use crate::{
    BUILTIN_TEXTURES, CadAttributeKind, Criterion, LayerKind, ProjectRecord, ProjectSnapshot,
};

/// Checks every CAD Attribute file of `snapshot`.
pub(crate) fn validate_cad_records(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    for kind in CadAttributeKind::ALL {
        let Some(record) = snapshot.record(kind.record_path()) else {
            continue;
        };
        let Some(json) = record.json() else {
            continue;
        };
        require_schema_version(record, json, diagnostics);
        if json.get("entries").and_then(Value::as_array).is_none() {
            diagnostics.push(ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!("{} must contain an entries array", kind.record_path()),
            ));
            continue;
        }
        if matches!(
            kind,
            CadAttributeKind::PenSet
                | CadAttributeKind::RenovationFilter
                | CadAttributeKind::ModelViewOptions
        ) && cad_entries(record).is_empty()
        {
            diagnostics.push(ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!(
                    "{} must contain at least one {}",
                    kind.record_path(),
                    kind.label()
                ),
            ));
        }
        let schema = kind.table().schema();
        for entry in cad_entries(record) {
            let Some(id) = string_field(entry, "id") else {
                diagnostics.push(ValidationDiagnostic::error(
                    Some(record.relative_path().to_path_buf()),
                    format!(
                        "{} entries in {} must contain stable id fields",
                        kind.label(),
                        kind.record_path()
                    ),
                ));
                continue;
            };
            let mut check = EntryCheck {
                snapshot,
                record,
                schema: &schema,
                id,
                subject: format!("{} {id}", kind.label()),
                diagnostics,
            };
            check.string(entry, "name");
            check.fields_of(entry, kind);
        }
    }
}

/// The own values of `kind` that the Saved View `id` in `record` has in its field `field` (#594),
/// `entries`: by the rules of an entry of the kind, but only an Override-Regel has a name.
pub(crate) fn validate_own_values(
    snapshot: &ProjectSnapshot,
    record: &ProjectRecord,
    id: &str,
    kind: CadAttributeKind,
    field: &str,
    entries: &[&Value],
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let schema = kind.table().schema();
    let is_rule = kind == CadAttributeKind::OverrideRule;
    for (index, entry) in entries.iter().enumerate() {
        let mut check = EntryCheck {
            snapshot,
            record,
            schema: &schema,
            id,
            subject: if is_rule {
                format!("Saved View {id} {field} {}", index + 1)
            } else {
                format!("Saved View {id} {field}")
            },
            diagnostics,
        };
        if is_rule {
            check.string(entry, "name");
        }
        check.fields_of(entry, kind);
    }
}

/// Checks the references of the 3D Object in `record` to CAD Attributes: `layerRef`,
/// which every 3D Object has but for one that has it from its host, and
/// `parameters.materialRef`, `parameters.assemblyRef`,
/// `parameters.cutContourPen`, `parameters.boundaryPen` (#180), the Line Types
/// (`parameters.cutContourLineTypeRef`, #178, `parameters.boundaryLineTypeRef`, #180) and
/// `parameters.surface` (#196), `parameters.sideSurfaces` and the Building Materials of the
/// details of a window or door (#638) where they are given.
pub(crate) fn validate_object_cad_references(
    record: &ProjectRecord,
    json: &Value,
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let error = |message: String| {
        ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
    };
    // A kind that has its Layer from its host says itself that it must have none.
    let inherits = component_module(&ComponentKind::of_record(json))
        .is_some_and(|module| module.inherits_from_host());
    match json.get("layerRef") {
        _ if inherits => {}
        None => diagnostics.push(error(format!("3D Object {id} must declare layerRef"))),
        Some(layer) => match layer.as_str() {
            Some(layer) if resolves(snapshot, layer, CadAttributeKind::Layer) => {}
            Some(layer) => diagnostics.push(error(format!(
                "3D Object {id} layerRef references missing Layer {layer}"
            ))),
            None => diagnostics.push(error(format!(
                "3D Object {id} layerRef must be the ID of a Layer"
            ))),
        },
    }

    let object_type = string_field(json, "type").unwrap_or("3D Object");
    let Some(parameters) = json.get("parameters") else {
        return;
    };
    for (field, kind) in [
        ("materialRef", CadAttributeKind::BuildingMaterial),
        ("assemblyRef", CadAttributeKind::Assembly),
    ] {
        // An empty assemblyRef has its own error.
        let Some(target) = string_field(parameters, field).filter(|target| !target.is_empty())
        else {
            continue;
        };
        if !resolves(snapshot, target, kind) {
            diagnostics.push(error(format!(
                "{object_type} {id} parameters.{field} references missing {} {target}",
                kind.label()
            )));
        }
    }
    // The Building Materials of the frame, the leaf etc. of a window or door (#638).
    for (key, target) in material_references(json) {
        let kind = CadAttributeKind::BuildingMaterial;
        if !resolves(snapshot, target, kind) {
            diagnostics.push(error(format!(
                "{object_type} {id} parameters.{key} references missing {} {target}",
                kind.label()
            )));
        }
    }
    // The pens of the contour and, overriding the Assembly, of the boundaries (#180).
    for field in ["cutContourPen", "boundaryPen"] {
        if let Some(pen) = parameters.get(field)
            && pen_number(pen).is_none()
        {
            diagnostics.push(error(format!(
                "{object_type} {id} parameters.{field} must be a pen number"
            )));
        }
    }
    // The Line Types of the contour and, of a wall, of the boundaries; a missing one is solid
    // (#178, for the slab #471).
    for field in [CUT_CONTOUR_LINE_TYPE_REF, "boundaryLineTypeRef"] {
        let Some(target) = parameters.get(field) else {
            continue;
        };
        let kind = CadAttributeKind::LineType;
        match target.as_str() {
            Some(target) if resolves(snapshot, target, kind) => {}
            Some(target) => diagnostics.push(error(format!(
                "{object_type} {id} parameters.{field} references missing {} {target}",
                kind.label()
            ))),
            None => diagnostics.push(error(format!(
                "{object_type} {id} parameters.{field} must be the ID of a {}",
                kind.label()
            ))),
        }
    }
    // The Surface of all sides (#196).
    if let Some(target) = parameters.get(ALL_SIDES) {
        let kind = CadAttributeKind::Surface;
        match target.as_str() {
            Some(target) if resolves(snapshot, target, kind) => {}
            Some(target) => diagnostics.push(error(format!(
                "{object_type} {id} parameters.{ALL_SIDES} references missing {} {target}",
                kind.label()
            ))),
            None => diagnostics.push(error(format!(
                "{object_type} {id} parameters.{ALL_SIDES} must be the ID of a {}",
                kind.label()
            ))),
        }
    }
    if let Some(sides) = parameters.get(SIDE_SURFACES) {
        let subject = format!("{object_type} {id}");
        let names: Vec<&str> = sides_of(json).iter().map(|side| side.name).collect();
        for message in side_surface_errors(&subject, object_type, &names, sides, snapshot) {
            diagnostics.push(error(message));
        }
    }
    // The Assembly is one for the type of the component, e.g. `wall` (#181).
    if CadAttributeKind::Assembly.uses().contains(&object_type)
        && let Some(target) = string_field(parameters, "assemblyRef")
        && let Some(message) =
            not_used_with(snapshot, target, CadAttributeKind::Assembly, object_type)
    {
        diagnostics.push(error(format!(
            "{object_type} {id} parameters.assemblyRef {message}"
        )));
    }
}

/// The errors of `parameters.sideSurfaces` of `subject` (#187): an object whose every key is
/// one of `names`, the sides of the kind `object_type`, with the ID of a Surface, in the order
/// of the object.
fn side_surface_errors(
    subject: &str,
    object_type: &str,
    names: &[&str],
    sides: &Value,
    snapshot: &ProjectSnapshot,
) -> Vec<String> {
    let field = format!("{subject} parameters.{SIDE_SURFACES}");
    let Some(sides) = sides.as_object() else {
        return vec![format!("{field} must be an object with a Surface per side")];
    };
    // „: left, right or top“; nothing for a kind without sides.
    let known = names.split_last().map_or(String::new(), |(last, others)| {
        format!(": {} or {last}", others.join(", "))
    });
    sides
        .iter()
        .filter_map(|(side, surface)| {
            if !names.contains(&side.as_str()) {
                return Some(format!(
                    "{field}.{side} is no side of a {object_type}{known}"
                ));
            }
            match surface.as_str() {
                None => Some(format!("{field}.{side} must be the ID of a Surface")),
                Some(surface) if !resolves(snapshot, surface, CadAttributeKind::Surface) => Some(
                    format!("{field}.{side} references missing Surface {surface}"),
                ),
                Some(_) => None,
            }
        })
        .collect()
}

/// Whether `id` names a CAD Attribute entry of `kind`.
pub(crate) fn resolves(snapshot: &ProjectSnapshot, id: &str, kind: CadAttributeKind) -> bool {
    snapshot.cad_attribute_of(kind, id).is_some()
}

/// The end of the message, e.g. `hatch-004 is no Hatch Pattern used with cut`, if `id`
/// names an entry of `kind` that is not for the use `use_with` (#181); `None` if it is, or if
/// there is no such entry.
pub(crate) fn not_used_with(
    snapshot: &ProjectSnapshot,
    id: &str,
    kind: CadAttributeKind,
    use_with: &str,
) -> Option<String> {
    snapshot
        .cad_attribute_of(kind, id)
        .filter(|entry| !entry.is_used_with(use_with))
        .map(|_| format!("{id} is no {} used with {use_with}", kind.label()))
}

/// A pen number: an integer within the bounds of the pen numbers of a Pen Set, from 1 to
/// 255. Every Pen Set has each of them (#184), so a pen number names a pen whichever Pen
/// Set draws.
pub(crate) fn pen_number(value: &Value) -> Option<u64> {
    let definition = pen_number_definition();
    value
        .as_u64()
        .filter(|number| definition.allows(*number as f64))
}

/// `numbers` (ascending) as a list with runs as ranges, e.g. `42, 100-102`.
fn number_ranges(numbers: &[u64]) -> String {
    let mut ranges: Vec<(u64, u64)> = Vec::new();
    for &number in numbers {
        match ranges.last_mut() {
            Some((_, last)) if *last + 1 == number => *last = number,
            _ => ranges.push((number, number)),
        }
    }
    ranges
        .iter()
        .map(|&(first, last)| {
            if first == last {
                first.to_string()
            } else {
                format!("{first}-{last}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The checks of one entry, with its errors naming the entry as their Project Entity.
struct EntryCheck<'a> {
    snapshot: &'a ProjectSnapshot,
    record: &'a ProjectRecord,
    /// The fields of the kind of the entry, with the bounds of their numbers.
    schema: &'a ParameterSchema,
    id: &'a str,
    /// Kind and ID, e.g. `Layer layer-001`.
    subject: String,
    diagnostics: &'a mut Vec<ValidationDiagnostic>,
}

/// How the View Override `id` in `record` draws, its `parameters` (#591), by the rules of an
/// Override-Regel; `schema` has the fields.
pub(crate) fn validate_look(
    snapshot: &ProjectSnapshot,
    record: &ProjectRecord,
    schema: &ParameterSchema,
    id: &str,
    parameters: &Value,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    EntryCheck {
        snapshot,
        record,
        schema,
        id,
        subject: format!("View Override {id}"),
        diagnostics,
    }
    .look(parameters);
}

impl<'a> EntryCheck<'a> {
    /// Checks the fields of `entry` that an entry of `kind` has beside its ID and its name.
    fn fields_of(&mut self, entry: &Value, kind: CadAttributeKind) {
        match kind {
            CadAttributeKind::Layer => self.layer(entry),
            CadAttributeKind::PenSet => self.pen_set(entry),
            CadAttributeKind::HatchPattern => self.hatch_pattern(entry),
            CadAttributeKind::Surface => self.surface(entry),
            CadAttributeKind::BuildingMaterial => self.building_material(entry),
            CadAttributeKind::Assembly => self.assembly(entry),
            CadAttributeKind::LineType => self.line_type(entry),
            CadAttributeKind::CriteriaSet => self.criteria_set(entry),
            CadAttributeKind::LayerCombination => self.layer_combination(entry),
            CadAttributeKind::WindowType | CadAttributeKind::DoorType => {
                self.opening_type(entry, kind);
            }
            CadAttributeKind::RenovationFilter => self.renovation_filter(entry),
            CadAttributeKind::ModelViewOptions => self.model_view_options(entry),
            CadAttributeKind::OverrideRule => self.override_rule(entry),
        }
        self.use_with(entry, kind);
    }

    /// The definition of the field `key` of the entry, of a column of a table as
    /// `table.column`, e.g. `pens.width`: its bounds are the ones checked.
    fn definition(&self, key: &str) -> &'a ParameterDefinition {
        self.schema
            .definition(key)
            .expect("the table of the kind has the field")
    }

    /// The definition of the field `group.key`, or, for a key the table does not name, of
    /// the first field of `group`, e.g. of `physical.conductivity` for `physical.lambda`:
    /// every field of the group has the same bounds.
    fn group_definition(&self, group: &str, key: &str) -> &'a ParameterDefinition {
        self.schema
            .definition(&format!("{group}.{key}"))
            .or_else(|| {
                self.schema
                    .fields()
                    .iter()
                    .map(|field| &field.definition)
                    .find(|definition| definition.key.starts_with(&format!("{group}.")))
            })
            .expect("the table of the kind has the group")
    }

    fn error(&mut self, message: impl std::fmt::Display) {
        self.diagnostics.push(ValidationDiagnostic::entity_error(
            self.record,
            Some(self.id),
            format!("{} {message}", self.subject),
        ));
    }

    fn warning(&mut self, message: impl std::fmt::Display) {
        self.diagnostics.push(ValidationDiagnostic::entity_warning(
            self.record,
            self.id,
            format!("{} {message}", self.subject),
        ));
    }

    fn string(&mut self, entry: &Value, field: &str) {
        if string_field(entry, field).is_none() {
            self.error(format_args!("{field} must be a string"));
        }
    }

    fn boolean(&mut self, entry: &Value, field: &str) {
        if !entry.get(field).is_some_and(Value::is_boolean) {
            self.error(format_args!("{field} must be true or false"));
        }
    }

    /// Like [`Self::boolean`], but `field` may be missing: then it has its standard value.
    fn optional_boolean(&mut self, entry: &Value, field: &str) {
        if entry.get(field).is_some() {
            self.boolean(entry, field);
        }
    }

    /// `field` may be missing: then it has its standard value. Otherwise it is a whole number
    /// within its bounds, of at least 0.
    fn optional_whole_number(&mut self, entry: &Value, field: &str) {
        let definition = self.definition(field);
        if entry
            .get(field)
            .is_some_and(|value| !is_whole_number(value, definition))
        {
            self.error(format_args!(
                "{field} must be a whole number {}",
                definition.bounds_text()
            ));
        }
    }

    /// `field` is a number within its bounds, e.g. from 0 to 100.
    fn number_in(&mut self, entry: &Value, field: &str) {
        let definition = self.definition(field);
        if !is_number(entry.get(field), definition) {
            self.error(format_args!(
                "{field} must be a number {}",
                definition.bounds_text()
            ));
        }
    }

    fn color(&mut self, entry: &Value, field: &str, prefix: &str) {
        if !string_field(entry, field).is_some_and(is_color) {
            self.error(format_args!("{prefix}{field} must be #rrggbb"));
        }
    }

    /// A pen number in `field`, within its bounds, which may be `null` if `nullable`.
    fn pen(&mut self, entry: &Value, field: &str, nullable: bool) {
        let value = entry.get(field).unwrap_or(&Value::Null);
        if nullable && value.is_null() {
            return;
        }
        if !is_whole_number(value, self.definition(field)) {
            if nullable {
                self.error(format_args!("{field} must be a pen number or null"));
            } else {
                self.error(format_args!("{field} must be a pen number"));
            }
        }
    }

    /// `field` names an entry of `kind`.
    fn reference(&mut self, entry: &Value, field: &str, kind: CadAttributeKind, prefix: &str) {
        match string_field(entry, field) {
            None => self.error(format_args!(
                "{prefix}{field} must be the ID of a {}",
                kind.label()
            )),
            Some(target) if !resolves(self.snapshot, target, kind) => {
                self.error(format_args!(
                    "{prefix}{field} references missing {} {target}",
                    kind.label()
                ));
            }
            Some(_) => {}
        }
    }

    /// The entry of `kind` that `field` names, if it exists, is for the use `use_with`
    /// (#181); [`Self::reference`] reports a missing one.
    fn used_with(&mut self, entry: &Value, field: &str, kind: CadAttributeKind, use_with: &str) {
        if let Some(target) = string_field(entry, field)
            && let Some(message) = not_used_with(self.snapshot, target, kind, use_with)
        {
            self.error(format_args!("{field} {message}"));
        }
    }

    /// `field` may be missing: then it is `""`, the top. Otherwise it is a path of folders
    /// with „/“ and no empty part, like „Tragwerk/Wände“, or `""`.
    fn optional_path(&mut self, entry: &Value, field: &str) {
        let valid =
            |path: &str| path.is_empty() || path.split('/').all(|part| !part.trim().is_empty());
        if entry
            .get(field)
            .is_some_and(|value| !value.as_str().is_some_and(valid))
        {
            self.error(format_args!(
                r#"{field} must be a path like "Tragwerk/Wände""#
            ));
        }
    }

    /// Modellansichtsoptionen (#588): `hatches` a switch, `assemblies` one of its values, for
    /// each kind with stages an object whose `display` is one of them (#589); each may be
    /// missing.
    fn model_view_options(&mut self, entry: &Value) {
        self.optional_boolean(entry, HATCHES);
        let known = |value: &Value| {
            ASSEMBLY_DISPLAYS
                .iter()
                .any(|(known, _)| value.as_str() == Some(known))
        };
        if entry.get(ASSEMBLIES).is_some_and(|value| !known(value)) {
            let [(full, _), (core, _)] = ASSEMBLY_DISPLAYS;
            self.error(format_args!(r#"{ASSEMBLIES} must be "{full}" or "{core}""#));
        }
        for (kind, displays) in kinds_with_plan_displays() {
            let kind = kind.record_text();
            let Some(options) = entry.get(kind) else {
                continue;
            };
            if !options.is_object() {
                self.error(format_args!("{kind} must be an object"));
                continue;
            }
            let known = |value: &Value| {
                displays
                    .iter()
                    .any(|display| value.as_str() == Some(display.value()))
            };
            if options.get(DISPLAY).is_some_and(|value| !known(value)) {
                let values: Vec<String> = displays
                    .iter()
                    .map(|display| format!(r#""{}""#, display.value()))
                    .collect();
                self.error(format_args!(
                    "{kind}.{DISPLAY} must be {}",
                    values.join(" or ")
                ));
            }
        }
    }

    /// An Umbau-Filter (#586): for each Renovation Status an object if it has one, whose
    /// `visible` is a switch, `pen` a pen number, `color` a colour and `lineTypeRef` a Line
    /// Type, each if it has it (#587).
    fn renovation_filter(&mut self, entry: &Value) {
        for (status, _) in RENOVATION_STATUSES {
            let Some(shown) = entry.get(status) else {
                continue;
            };
            if !shown.is_object() {
                self.error(format_args!("{status} must be an object"));
                continue;
            }
            if shown
                .get(VISIBLE)
                .is_some_and(|visible| !visible.is_boolean())
            {
                self.error(format_args!("{status}.{VISIBLE} must be true or false"));
            }
            let prefix = format!("{status}.");
            if shown.get(PEN).is_some_and(|pen| {
                !is_whole_number(pen, self.definition(&format!("{prefix}{PEN}")))
            }) {
                self.error(format_args!("{prefix}{PEN} must be a pen number"));
            }
            if shown.get(COLOR).is_some() {
                self.color(shown, COLOR, &prefix);
            }
            if shown.get(LINE_TYPE).is_some() {
                self.reference(shown, LINE_TYPE, CadAttributeKind::LineType, &prefix);
            }
        }
    }

    /// An Override-Regel (#590): only the fields of a rule, so none of the geometry; its
    /// Criteria Set, whose lack is a warning; and how it draws ([`Self::look`]).
    fn override_rule(&mut self, entry: &Value) {
        let foreign = entry
            .as_object()
            .into_iter()
            .flatten()
            .map(|(field, _)| field.as_str())
            .filter(|field| !OVERRIDE_RULE_FIELDS.contains(field));
        for field in foreign {
            self.error(format_args!(
                "{field} is no field of a rule, which changes only how components are drawn"
            ));
        }
        let kind = CadAttributeKind::CriteriaSet;
        match entry.get(CRITERIA_SET).map(Value::as_str) {
            None => self.warning(format_args!(
                "has no {CRITERIA_SET}, so it hits no component"
            )),
            Some(None) => self.error(format_args!(
                "{CRITERIA_SET} must be the ID of a {}",
                kind.label()
            )),
            Some(Some(target)) if !resolves(self.snapshot, target, kind) => {
                self.warning(format_args!(
                    "{CRITERIA_SET} references missing {} {target}, so it hits no component",
                    kind.label()
                ));
            }
            Some(Some(_)) => {}
        }
        self.look(entry);
    }

    /// What an Override-Regel (#590) or a View Override (#591) says about the drawing:
    /// `visibility` one of its values, `pen` a pen number, `color` and `fill` colours and
    /// `lineTypeRef` a Line Type, each if `entry` has it.
    fn look(&mut self, entry: &Value) {
        let known = |value: &Value| {
            VISIBILITIES
                .iter()
                .any(|(known, _)| value.as_str() == Some(known))
        };
        if entry.get(VISIBILITY).is_some_and(|value| !known(value)) {
            let [(visible, _), (hidden, _)] = VISIBILITIES;
            self.error(format_args!(
                r#"{VISIBILITY} must be "{visible}" or "{hidden}""#
            ));
        }
        if entry.get(PEN).is_some() {
            self.pen(entry, PEN, false);
        }
        for field in [COLOR, FILL] {
            if entry.get(field).is_some() {
                self.color(entry, field, "");
            }
        }
        if entry.get(LINE_TYPE).is_some() {
            self.reference(entry, LINE_TYPE, CadAttributeKind::LineType, "");
        }
    }

    /// A Layer: `visible`, `wireframe` (standard `false`), `intersectionGroup` (#173, standard
    /// 1), `locked` (#171, standard `false`: open) and `folder` (#174, standard `""`: at the
    /// top).
    fn layer(&mut self, entry: &Value) {
        self.boolean(entry, "visible");
        self.optional_boolean(entry, "wireframe");
        self.optional_whole_number(entry, "intersectionGroup");
        self.optional_boolean(entry, "locked");
        self.optional_path(entry, "folder");
    }

    /// A Pen Set: its pens, each number within the bounds once, with a colour, a width within
    /// its bounds and maybe a description, and every number within the bounds, 1 to 255
    /// (#184).
    fn pen_set(&mut self, entry: &Value) {
        let Some(pens) = entry.get("pens").and_then(Value::as_array) else {
            self.error("pens must be an array");
            return;
        };
        let numbers = self.definition("pens.number");
        let width = self.definition("pens.width");
        let mut seen = BTreeSet::new();
        for pen in pens {
            let Some(number) = pen
                .get("number")
                .filter(|number| is_whole_number(number, numbers))
                .and_then(Value::as_u64)
            else {
                self.error(format_args!(
                    "pen number must be an integer {}",
                    numbers.bounds_text()
                ));
                continue;
            };
            if !seen.insert(number) {
                self.error(format_args!("pen number {number} is used twice"));
                continue;
            }
            self.color(pen, "color", &format!("pen {number} "));
            if !is_number(pen.get("width"), width) {
                self.error(format_args!(
                    "pen {number} width must be a number {}",
                    width.bounds_text()
                ));
            }
            if pen.get("description").is_some_and(|text| !text.is_string()) {
                self.error(format_args!("pen {number} description must be a string"));
            }
        }
        let (Some(first), Some(last)) = (numbers.min, numbers.max) else {
            return;
        };
        let (first, last) = (first.value as u64, last.value as u64);
        let missing: Vec<u64> = (first..=last)
            .filter(|number| !seen.contains(number))
            .collect();
        if !missing.is_empty() {
            self.error(format_args!(
                "lacks pen numbers {} (every Pen Set has the pens {first} to {last})",
                number_ranges(&missing)
            ));
        }
    }

    fn hatch_pattern(&mut self, entry: &Value) {
        match string_field(entry, "kind") {
            Some("solid") => {}
            Some("lines") => {
                let spacing = self.definition("lines.spacing");
                let valid = entry
                    .get("lines")
                    .and_then(Value::as_array)
                    .is_some_and(|lines| {
                        !lines.is_empty()
                            && lines.iter().all(|family| is_line_family(family, spacing))
                    });
                if !valid {
                    self.error(format_args!(
                        "lines must be a non-empty array of line families with angle, spacing {} and offset",
                        spacing.bounds_text()
                    ));
                }
            }
            _ => self.error("kind must be solid or lines"),
        }
        if !matches!(string_field(entry, "scale"), Some("paper" | "model")) {
            self.error("scale must be paper or model");
        }
        self.pen(entry, "foregroundPen", false);
        self.pen(entry, "backgroundPen", true);
        self.number_in(entry, "opacity");
    }

    fn surface(&mut self, entry: &Value) {
        self.color(entry, "color", "");
        match entry.get("texture") {
            Some(Value::Null) => {}
            Some(Value::String(texture))
                if texture
                    .strip_prefix("builtin:")
                    .is_some_and(|name| !name.is_empty()) =>
            {
                let name = &texture["builtin:".len()..];
                if !BUILTIN_TEXTURES.contains(&name) {
                    self.error(format_args!(
                        "texture {texture} is no supplied texture ({})",
                        BUILTIN_TEXTURES.join(", ")
                    ));
                }
            }
            _ => self.error("texture must be null or builtin:<name>"),
        }
        let size = [
            self.definition("textureSize.0"),
            self.definition("textureSize.1"),
        ];
        let size_valid = entry
            .get("textureSize")
            .and_then(Value::as_array)
            .is_some_and(|values| {
                values.len() == size.len()
                    && values
                        .iter()
                        .zip(size)
                        .all(|(value, definition)| is_number(Some(value), definition))
            });
        if !size_valid {
            self.error(format_args!(
                "textureSize must be two numbers {}",
                size[0].bounds_text()
            ));
        }
        for field in ["roughness", "metalness", "transparency"] {
            self.number_in(entry, field);
        }
        self.optional_boolean(entry, "textureAlpha");
        self.emission(entry);
    }

    /// The optional `emission` of a Surface: an object with `color` and a `strength` of at
    /// least 0 (#188).
    fn emission(&mut self, entry: &Value) {
        let Some(emission) = entry.get("emission") else {
            return;
        };
        if !emission.is_object() {
            self.error("emission must be an object with color and strength");
            return;
        }
        self.color(emission, "color", "emission.");
        let strength = self.definition("emission.strength");
        if !is_number(emission.get("strength"), strength) {
            self.error(format_args!(
                "emission.strength must be a number {}",
                strength.bounds_text()
            ));
        }
    }

    fn building_material(&mut self, entry: &Value) {
        let priority = self.definition("priority");
        if !entry
            .get("priority")
            .is_some_and(|value| is_whole_number(value, priority))
        {
            self.error(format_args!(
                "priority must be an integer {}",
                priority.bounds_text()
            ));
        }
        if let Some(physical) = entry.get("physical") {
            let valid = physical.as_object().is_some_and(|physical| {
                physical.iter().all(|(key, value)| {
                    is_number(Some(value), self.group_definition("physical", key))
                })
            });
            if !valid {
                self.error(format_args!(
                    "physical values must be numbers {}",
                    self.group_definition("physical", "").bounds_text()
                ));
            }
        }
        self.environmental(entry);
        self.reference(entry, "cutHatchRef", CadAttributeKind::HatchPattern, "");
        self.used_with(entry, "cutHatchRef", CadAttributeKind::HatchPattern, "cut");
        self.reference(entry, "surfaceRef", CadAttributeKind::Surface, "");
        self.pen(entry, "cutForegroundPen", false);
        self.pen(entry, "cutBackgroundPen", true);
    }

    /// The optional environmental values of a Building Material (#183), e.g.
    /// `environmental.embodiedCarbon`, each a number of at least 0 like the physical ones.
    fn environmental(&mut self, entry: &Value) {
        let Some(environmental) = entry.get("environmental") else {
            return;
        };
        let Some(values) = environmental.as_object() else {
            self.error(format_args!(
                "environmental must be an object of numbers {}",
                self.group_definition("environmental", "").bounds_text()
            ));
            return;
        };
        for (key, value) in values {
            let definition = self.group_definition("environmental", key);
            if !is_number(Some(value), definition) {
                self.error(format_args!(
                    "environmental.{key} must be a number {}",
                    definition.bounds_text()
                ));
            }
        }
    }

    fn assembly(&mut self, entry: &Value) {
        let Some(layers) = entry.get("layers").and_then(Value::as_array) else {
            self.error("layers must contain at least one layer");
            return;
        };
        if layers.is_empty() {
            self.error("layers must contain at least one layer");
        }
        let thickness = self.definition("layers.thickness");
        for (index, layer) in layers.iter().enumerate() {
            let prefix = format!("layer {} ", index + 1);
            if !is_number(layer.get("thickness"), thickness) {
                self.error(format_args!(
                    "{prefix}thickness must be a number {}",
                    thickness.bounds_text()
                ));
            }
            // `core` of M3 instead of `kind`: „CAD-Attribute ergänzen“ replaces it (#179).
            if string_field(layer, "kind")
                .and_then(LayerKind::from_value)
                .is_none()
            {
                if layer.get("kind").is_none() && layer.get("core").is_some() {
                    self.error(format_args!(
                        "{prefix}has core instead of kind (core, other or finish)"
                    ));
                } else {
                    self.error(format_args!("{prefix}kind must be core, other or finish"));
                }
            }
            self.reference(
                layer,
                "materialRef",
                CadAttributeKind::BuildingMaterial,
                &prefix,
            );
            self.layer_lines(layer, &prefix);
            // Missing is global, like at the wall (#195).
            if layer
                .get(HATCH_ORIENTATION)
                .is_some_and(|orientation| !is_hatch_orientation(orientation))
            {
                self.error(format_args!(
                    "{prefix}{HATCH_ORIENTATION} must be global or element"
                ));
            }
        }
    }

    /// The optional pens and Line Types of an Assembly layer's boundary to the next layer and
    /// of its end lines (#180): each a pen number or the ID of a Line Type.
    fn layer_lines(&mut self, layer: &Value, prefix: &str) {
        for field in [
            "boundaryPen",
            "boundaryLineTypeRef",
            "endPen",
            "endLineTypeRef",
        ] {
            let Some(value) = layer.get(field) else {
                continue;
            };
            if field.ends_with("Pen") {
                if !is_whole_number(value, self.definition(&format!("layers.{field}"))) {
                    self.error(format_args!("{prefix}{field} must be a pen number"));
                }
            } else {
                self.reference(layer, field, CadAttributeKind::LineType, prefix);
            }
        }
    }

    /// `useWith` of an entry of `kind` that has uses (see [`CadAttributeKind::uses`]) is
    /// missing, or a list of at least one of them (#181).
    fn use_with(&mut self, entry: &Value, kind: CadAttributeKind) {
        let uses = kind.uses();
        let Some(field) = entry.get("useWith").filter(|_| !uses.is_empty()) else {
            return;
        };
        let named = field.as_array().map(Vec::as_slice).unwrap_or_default();
        if named.is_empty() {
            self.error(format_args!(
                "useWith must name at least one of {}",
                uses.join(", ")
            ));
        }
        for value in named {
            if !value.as_str().is_some_and(|value| uses.contains(&value)) {
                let value = value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_string);
                self.error(format_args!(
                    "useWith {value} is none of {}",
                    uses.join(", ")
                ));
            }
        }
    }

    /// A Line Type (#178): `kind` `solid` or `dashed`, with `dashed` a non-empty list of
    /// `dashes` whose `dash` and `gap` are greater than zero, and `scale` `paper` or `model`,
    /// missing for `paper`. Dashes beside `solid` do nothing.
    fn line_type(&mut self, entry: &Value) {
        match string_field(entry, "kind") {
            Some("solid") => {}
            Some("dashed") => {
                let lengths = [
                    self.definition("dashes.dash"),
                    self.definition("dashes.gap"),
                ];
                let valid = entry
                    .get("dashes")
                    .and_then(Value::as_array)
                    .is_some_and(|dashes| {
                        !dashes.is_empty() && dashes.iter().all(|dash| is_dash(dash, lengths))
                    });
                if !valid {
                    self.error(format_args!(
                        "dashes must be a non-empty list of dashes with dash and gap {}",
                        lengths[0].bounds_text()
                    ));
                }
            }
            _ => self.error("kind must be solid or dashed"),
        }
        if entry.get("scale").is_some()
            && !matches!(string_field(entry, "scale"), Some("paper" | "model"))
        {
            self.error("scale must be paper or model");
        }
    }

    /// `criteria` is a list of criteria `{field, operator, value}` that each fit (see
    /// [`check_criterion`]); a reference to an entry or Storey that does not exist is a
    /// warning.
    fn criteria_set(&mut self, entry: &Value) {
        let Some(criteria) = entry.get("criteria").and_then(Value::as_array) else {
            self.error("criteria must be a list of criteria");
            return;
        };
        for (index, json) in criteria.iter().enumerate() {
            let position = index + 1;
            let criterion = json
                .get("value")
                .and_then(|_| Criterion::deserialize(json).ok());
            let Some(criterion) = criterion else {
                self.error(format_args!(
                    "criterion {position} must be an object with field, operator and value"
                ));
                continue;
            };
            match check_criterion(&criterion) {
                Err(reason) => self.error(format_args!("criterion {position}: {reason}")),
                Ok(Some(reference)) => {
                    if let Some(missing) = self.missing(&reference) {
                        self.warning(format_args!(
                            "criterion {position} references missing {missing}"
                        ));
                    }
                }
                Ok(None) => {}
            }
        }
    }

    /// Kind and ID of what `reference` names if the project lacks it, e.g. `Layer layer-009`.
    fn missing(&self, reference: &CriterionReference) -> Option<String> {
        match *reference {
            CriterionReference::CadAttribute(kind, id) => {
                (!resolves(self.snapshot, id, kind)).then(|| format!("{} {id}", kind.label()))
            }
            CriterionReference::Storey(id) => {
                let exists = self.snapshot.first_storey(id).is_some();
                (!exists).then(|| format!("Storey {id}"))
            }
            CriterionReference::OpeningType(id) => {
                let resolves = all_types().any(|types| resolves(self.snapshot, id, types.kind()));
                (!resolves).then(|| format!("Window or Door Type {id}"))
            }
        }
    }

    /// `layers` is a list of Layers `{layerRef, visible, locked, wireframe,
    /// intersectionGroup}`, each named once (#176). A Layer the project lacks is only a
    /// warning: applying the combination passes over it.
    /// A Window or Door Type (#344): its code, which no other type of its kind has, and its
    /// values, those of a window or door as its field table checks them (see
    /// [`value_errors`]).
    fn opening_type(&mut self, entry: &Value, kind: CadAttributeKind) {
        match string_field(entry, "code") {
            None => self.error("code must be a string"),
            Some(code) => {
                let first = self.snapshot.cad_attributes().iter().find(|other| {
                    other.kind() == kind && string_field(other.json(), "code") == Some(code)
                });
                if let Some(first) = first.filter(|first| first.id() != self.id) {
                    let first = first.id().to_string();
                    self.error(format_args!("code {code} is already used by {first}"));
                }
            }
        }
        let types = types_of_attribute(kind).expect("a component registers each kind of type");
        for message in value_errors(types, entry) {
            self.error(message);
        }
        for (key, target) in type_material_references(types, entry) {
            let kind = CadAttributeKind::BuildingMaterial;
            if !resolves(self.snapshot, target, kind) {
                self.error(format_args!(
                    "values.{key} references missing {} {target}",
                    kind.label()
                ));
            }
        }
    }

    fn layer_combination(&mut self, entry: &Value) {
        let Some(layers) = entry.get("layers").and_then(Value::as_array) else {
            self.error("layers must be a list of Layers");
            return;
        };
        let group = self.definition("layers.intersectionGroup");
        let mut named = BTreeSet::new();
        for (index, layer) in layers.iter().enumerate() {
            let prefix = format!("layer {} ", index + 1);
            match string_field(layer, "layerRef") {
                None => self.error(format_args!("{prefix}layerRef must be the ID of a Layer")),
                Some(target) if !named.insert(target) => self.error(format_args!(
                    "{prefix}layerRef names Layer {target} a second time"
                )),
                Some(target) if !resolves(self.snapshot, target, CadAttributeKind::Layer) => {
                    self.warning(format_args!(
                        "{prefix}layerRef references missing Layer {target}"
                    ));
                }
                Some(_) => {}
            }
            for field in ["visible", "locked", "wireframe"] {
                if !layer.get(field).is_some_and(Value::is_boolean) {
                    self.error(format_args!("{prefix}{field} must be true or false"));
                }
            }
            if !layer
                .get("intersectionGroup")
                .is_some_and(|value| is_whole_number(value, group))
            {
                self.error(format_args!(
                    "{prefix}intersectionGroup must be a whole number {}",
                    group.bounds_text()
                ));
            }
        }
    }
}

/// `#rrggbb` with hexadecimal digits.
fn is_color(color: &str) -> bool {
    color.len() == 7
        && color.starts_with('#')
        && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// A number within the bounds of `definition`.
fn is_number(value: Option<&Value>, definition: &ParameterDefinition) -> bool {
    value
        .and_then(Value::as_f64)
        .is_some_and(|number| definition.allows(number))
}

/// A whole number of at least 0 within the bounds of `definition`.
fn is_whole_number(value: &Value, definition: &ParameterDefinition) -> bool {
    value
        .as_u64()
        .is_some_and(|number| definition.allows(number as f64))
}

/// A dash of a Line Type: `dash` and `gap` numbers within the bounds of `lengths`, above
/// zero.
fn is_dash(dash: &Value, lengths: [&ParameterDefinition; 2]) -> bool {
    lengths
        .into_iter()
        .all(|length| is_number(dash.get(&length.key), length))
}

/// A line family of a Hatch Pattern: `angle` and `offset` numbers, `spacing` within the
/// bounds of `spacing`, above zero.
fn is_line_family(family: &Value, spacing: &ParameterDefinition) -> bool {
    let number = |field| {
        family
            .get(field)
            .and_then(Value::as_f64)
            .filter(|value| value.is_finite())
    };
    number("angle").is_some()
        && number("offset").is_some()
        && is_number(family.get(&spacing.key), spacing)
}
