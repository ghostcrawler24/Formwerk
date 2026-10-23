//! „Attribute ändern“ (`ChangeCadAttributes`): creating, changing and deleting entries of
//! the CAD Attributes under `cad/`, any number of them and of any kind, in one change. Like
//! the Main Node of a tool, each kind is described as a parameter list, whose keys are the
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

use crate::cad_attributes::{
    BUILTIN_TEXTURES, CadAttributeKind, LayerKind, cad_record_text, lists_use, use_label,
};
use crate::criteria::{FIELDS as CRITERION_FIELDS, OPERATORS as CRITERION_OPERATORS};
use crate::hatch_orientation::{HATCH_ORIENTATION, HatchOrientation};
use crate::id_counters::IdAssignment;
use crate::intersection_group::DEFAULT_INTERSECTION_GROUP;
use crate::object_parameters::{
    ParameterBound, ParameterCondition, ParameterDefinition, ParameterGroup, ParameterKind,
    ParameterOption, ParameterSetting, ParameterValue, ROW, TableGrid, check_setting, json_rows,
    json_value,
};
use crate::pen_sets::supplied_pen_sets;
use crate::representation::string_field;
use crate::side_surfaces::side_surface_ids;
use crate::surface_catalog::surface_catalog;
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

/// Keys of fields that are `null` rather than missing when they have no value: no
/// background pen, no texture.
const NULLABLE: [&str; 3] = ["backgroundPen", "cutBackgroundPen", "texture"];

/// The parameter list of the entries of `kind`, in the order of the editor, with the fields
/// of `cad/` (see `Documentation/zeichenwerkzeuge/cad-attribute.md`). A key names the field
/// of the entry; a field inside an object or array has the path to it, with dots, e.g.
/// `physical.density` or `textureSize.0`. Pens, line families, the layers of an Assembly
/// and the dashes of a Line Type are tables, a row per pen, line family, layer or dash, in
/// their order.
///
/// The bounds are those of validation. A value outside them is still written if sent, and
/// validation blocks it.
pub fn cad_attribute_parameter_list(kind: CadAttributeKind) -> Vec<ParameterDefinition> {
    let parameter = |key: &str, label: &str, kind| ParameterDefinition {
        key: key.to_string(),
        label: label.to_string(),
        group: ParameterGroup::General,
        kind,
        optional: false,
        min: None,
        max: None,
        condition: None,
        use_with: None,
        grid: None,
        none_label: None,
    };
    let bound = |value, inclusive| Some(ParameterBound { value, inclusive });
    let within = |key: &str, label: &str, kind, low: f64, high: f64| ParameterDefinition {
        min: bound(low, true),
        max: bound(high, true),
        ..parameter(key, label, kind)
    };
    let positive = |key: &str, label: &str, kind| ParameterDefinition {
        min: bound(0.0, false),
        ..parameter(key, label, kind)
    };
    let pen = |key: &str, label: &str, optional| ParameterDefinition {
        optional,
        ..within(key, label, ParameterKind::Pen, 1.0, 255.0)
    };
    let mut list = vec![parameter("name", "Name", ParameterKind::Text)];
    match kind {
        CadAttributeKind::Layer => {
            list.push(parameter("visible", "Sichtbar", ParameterKind::Switch));
            list.push(parameter(
                "wireframe",
                "3D als Drahtmodell",
                ParameterKind::Switch,
            ));
            list.push(ParameterDefinition {
                min: bound(0.0, true),
                ..parameter(
                    "intersectionGroup",
                    "Verschneidungsgruppe",
                    ParameterKind::Integer,
                )
            });
            list.push(parameter("locked", "Gesperrt", ParameterKind::Switch));
            // Empty: at the top (#174).
            list.push(ParameterDefinition {
                optional: true,
                ..parameter("folder", "Ordner", ParameterKind::Text)
            });
        }
        CadAttributeKind::PenSet => list.push(ParameterDefinition {
            // The pens 1–255, each once (#184), as a grid of their colours (#185).
            grid: Some(TableGrid {
                label: "number".to_string(),
                color: "color".to_string(),
                title: "description".to_string(),
            }),
            ..parameter(
                "pens",
                "Stifte",
                ParameterKind::Table(vec![
                    within("number", "Nummer", ParameterKind::Integer, 1.0, 255.0),
                    parameter("color", "Farbe", ParameterKind::Color),
                    positive("width", "Dicke (mm)", ParameterKind::Number),
                    // Empty by default (#184).
                    ParameterDefinition {
                        optional: true,
                        ..parameter("description", "Beschreibung", ParameterKind::Text)
                    },
                ]),
            )
        }),
        CadAttributeKind::HatchPattern => list.extend([
            parameter(
                "kind",
                "Art",
                ParameterKind::Choice(vec![
                    ParameterOption::new("solid", "Vollfläche"),
                    ParameterOption::new("lines", "Linienscharen"),
                ]),
            ),
            ParameterDefinition {
                // Without line families while solid.
                optional: true,
                condition: Some(ParameterCondition {
                    key: "kind".to_string(),
                    values: vec![Some(ParameterValue::Text("lines".to_string()))],
                    negated: false,
                }),
                ..parameter(
                    "lines",
                    "Linienscharen",
                    ParameterKind::Table(vec![
                        parameter("angle", "Winkel", ParameterKind::Angle),
                        positive("spacing", "Abstand", ParameterKind::Number),
                        parameter("offset", "Versatz", ParameterKind::Number),
                    ]),
                )
            },
            parameter(
                "scale",
                "Gebunden an",
                ParameterKind::Choice(vec![
                    ParameterOption::new("paper", "Papier (mm)"),
                    ParameterOption::new("model", "Modell (m)"),
                ]),
            ),
            pen("foregroundPen", "Vordergrundstift", false),
            pen("backgroundPen", "Hintergrundstift", true),
            within(
                "opacity",
                "Deckkraft (%)",
                ParameterKind::Integer,
                0.0,
                100.0,
            ),
        ]),
        CadAttributeKind::Surface => list.extend([
            parameter("color", "Farbe", ParameterKind::Color),
            ParameterDefinition {
                optional: true,
                ..parameter(
                    "texture",
                    "Textur",
                    ParameterKind::Choice(
                        BUILTIN_TEXTURES
                            .iter()
                            .map(|name| {
                                ParameterOption::new(
                                    &format!("builtin:{name}"),
                                    texture_label(name),
                                )
                            })
                            .collect(),
                    ),
                )
            },
            positive("textureSize.0", "Texturbreite", ParameterKind::Length),
            positive("textureSize.1", "Texturhöhe", ParameterKind::Length),
            ParameterDefinition {
                // Off without the field; only with a texture, whose alpha it takes.
                optional: true,
                condition: Some(ParameterCondition {
                    key: "texture".to_string(),
                    values: vec![None],
                    negated: true,
                }),
                ..parameter(
                    "textureAlpha",
                    "Transparenz aus der Textur",
                    ParameterKind::Switch,
                )
            },
            within("roughness", "Rauheit", ParameterKind::Number, 0.0, 1.0),
            within("metalness", "Metall", ParameterKind::Number, 0.0, 1.0),
            within(
                "transparency",
                "Transparenz",
                ParameterKind::Number,
                0.0,
                1.0,
            ),
            // Without both the Surface does not glow (#188).
            ParameterDefinition {
                optional: true,
                ..parameter("emission.color", "Leuchtfarbe", ParameterKind::Color)
            },
            ParameterDefinition {
                optional: true,
                min: bound(0.0, true),
                ..parameter("emission.strength", "Leuchtstärke", ParameterKind::Number)
            },
        ]),
        CadAttributeKind::BuildingMaterial => {
            let physical = |key: &str, label: &str| ParameterDefinition {
                optional: true,
                min: bound(0.0, true),
                ..parameter(key, label, ParameterKind::Number)
            };
            list.extend([
                ParameterDefinition {
                    use_with: Some("cut".to_string()),
                    ..parameter(
                        "cutHatchRef",
                        "Schnittschraffur",
                        ParameterKind::CadAttribute(CadAttributeKind::HatchPattern),
                    )
                },
                pen("cutForegroundPen", "Vordergrundstift", false),
                pen("cutBackgroundPen", "Hintergrundstift", true),
                parameter(
                    "surfaceRef",
                    "Oberfläche",
                    ParameterKind::CadAttribute(CadAttributeKind::Surface),
                ),
                within(
                    "priority",
                    "Verschneidungspriorität",
                    ParameterKind::Integer,
                    0.0,
                    999.0,
                ),
                physical("physical.conductivity", "Wärmeleitfähigkeit (W/mK)"),
                physical("physical.density", "Rohdichte (kg/m³)"),
                physical("physical.heatCapacity", "Wärmekapazität (J/kgK)"),
                // The environmental values are optional numbers of at least 0 like the
                // physical ones (#183).
                physical("environmental.embodiedEnergy", "Graue Energie (MJ/kg)"),
                physical(
                    "environmental.embodiedCarbon",
                    "CO₂-Äquivalent (kg CO₂-eq/kg)",
                ),
            ]);
        }
        CadAttributeKind::Assembly => list.push(parameter(
            "layers",
            "Schichten",
            ParameterKind::Table(vec![
                parameter(
                    "materialRef",
                    "Baustoff",
                    ParameterKind::CadAttribute(CadAttributeKind::BuildingMaterial),
                ),
                positive("thickness", "Dicke", ParameterKind::Length),
                parameter(
                    "kind",
                    "Schichtart",
                    ParameterKind::Choice(
                        LayerKind::ALL
                            .into_iter()
                            .map(|kind| ParameterOption::new(kind.value(), layer_kind_label(kind)))
                            .collect(),
                    ),
                ),
                // The boundary to the next layer and the end lines at a free end (#180);
                // without a pen the wall's contour pen, without a Line Type solid.
                pen("boundaryPen", "Stift der Schichtlinie", true),
                ParameterDefinition {
                    optional: true,
                    ..parameter(
                        "boundaryLineTypeRef",
                        "Linientyp der Schichtlinie",
                        ParameterKind::CadAttribute(CadAttributeKind::LineType),
                    )
                },
                pen("endPen", "Stift der Endlinie", true),
                ParameterDefinition {
                    optional: true,
                    ..parameter(
                        "endLineTypeRef",
                        "Linientyp der Endlinie",
                        ParameterKind::CadAttribute(CadAttributeKind::LineType),
                    )
                },
                // The orientation of the layer's cut hatch (#195); empty is global.
                ParameterDefinition {
                    optional: true,
                    ..parameter(
                        HATCH_ORIENTATION,
                        "Ausrichtung der Schnittschraffur",
                        ParameterKind::Choice(
                            HatchOrientation::ALL
                                .map(|orientation| {
                                    ParameterOption::new(orientation.key(), orientation.label())
                                })
                                .to_vec(),
                        ),
                    )
                },
            ]),
        )),
        CadAttributeKind::LineType => list.extend([
            parameter(
                "kind",
                "Art",
                ParameterKind::Choice(vec![
                    ParameterOption::new("solid", "Durchgezogen"),
                    ParameterOption::new("dashed", "Gestrichelt"),
                ]),
            ),
            ParameterDefinition {
                // Without dashes while solid.
                optional: true,
                condition: Some(ParameterCondition {
                    key: "kind".to_string(),
                    values: vec![Some(ParameterValue::Text("dashed".to_string()))],
                    negated: false,
                }),
                ..parameter(
                    "dashes",
                    "Striche",
                    ParameterKind::Table(vec![
                        positive("dash", "Strich", ParameterKind::Number),
                        positive("gap", "Lücke", ParameterKind::Number),
                    ]),
                )
            },
            parameter(
                "scale",
                "Gebunden an",
                ParameterKind::Choice(vec![
                    ParameterOption::new("paper", "Papier (mm)"),
                    ParameterOption::new("model", "Modell (m)"),
                ]),
            ),
        ]),
        CadAttributeKind::CriteriaSet => {
            let field_labels: [&str; CRITERION_FIELDS.len()] = [
                "Typ", "Layer", "Aufbau", "Baustoff", "Geschoss", "Höhe", "Dicke", "Name",
            ];
            let operator_labels: [&str; CRITERION_OPERATORS.len()] =
                ["ist", "ist nicht", "kleiner als", "größer als", "enthält"];
            let choice = |values: &[&str], labels: &[&str]| {
                ParameterKind::Choice(
                    values
                        .iter()
                        .zip(labels)
                        .map(|(value, label)| ParameterOption::new(value, label))
                        .collect(),
                )
            };
            list.push(parameter(
                "criteria",
                "Kriterien",
                ParameterKind::Table(vec![
                    parameter("field", "Feld", choice(&CRITERION_FIELDS, &field_labels)),
                    parameter(
                        "operator",
                        "Vergleich",
                        choice(&CRITERION_OPERATORS, &operator_labels),
                    ),
                    // None for a reference to no entry, e.g. `assembly is null`.
                    ParameterDefinition {
                        optional: true,
                        ..parameter("value", "Wert", ParameterKind::CriterionValue)
                    },
                ]),
            ));
        }
        // A row per Layer with its four values, like the Layer itself (#176).
        CadAttributeKind::LayerCombination => list.push(parameter(
            "layers",
            "Layer",
            ParameterKind::Table(vec![
                parameter(
                    "layerRef",
                    "Layer",
                    ParameterKind::CadAttribute(CadAttributeKind::Layer),
                ),
                parameter("visible", "Sichtbar", ParameterKind::Switch),
                parameter("locked", "Gesperrt", ParameterKind::Switch),
                parameter("wireframe", "Drahtmodell", ParameterKind::Switch),
                ParameterDefinition {
                    min: bound(0.0, true),
                    ..parameter(
                        "intersectionGroup",
                        "Verschneidungsgruppe",
                        ParameterKind::Integer,
                    )
                },
            ]),
        )),
    }
    // „Verwenden mit“: a switch per use, which `write` turns into the list `useWith`.
    list.extend(kind.uses().iter().map(|use_with| {
        parameter(
            &format!("{USE_WITH}.{use_with}"),
            use_label(use_with),
            ParameterKind::Switch,
        )
    }));
    list
}

/// The field of the uses of a Hatch Pattern or Assembly (see [`CadAttributeKind::uses`]).
const USE_WITH: &str = "useWith";

/// The label of the supplied texture `name`, e.g. „Dämmung“ for `daemmung`.
fn texture_label(name: &str) -> &'static str {
    match name {
        "beton" => "Beton",
        "ziegel" => "Ziegel",
        "putz" => "Putz",
        "holz" => "Holz",
        "daemmung" => "Dämmung",
        "metall" => "Metall",
        "lochblech" => "Lochblech",
        "gitterrost" => "Gitterrost",
        _ => "Textur",
    }
}

/// The label of the Schichtart `kind` in the editor, e.g. „Endbearbeitung“ for `finish`.
fn layer_kind_label(kind: LayerKind) -> &'static str {
    match kind {
        LayerKind::Core => "Kern",
        LayerKind::Other => "andere Schicht",
        LayerKind::Finish => "Endbearbeitung",
    }
}

/// The values of a new entry of `kind` in `snapshot`, for each parameter of its list: a
/// valid entry, e.g. „Neuer Layer“, shown, or „Neuer Baustoff“ with the first Hatch Pattern
/// for the cut and the first Surface of the project; a new Hatch Pattern or Assembly is for
/// every use.
pub fn new_cad_attribute_values(
    snapshot: &ProjectSnapshot,
    kind: CadAttributeKind,
) -> Vec<ParameterSetting> {
    let first = |kind: CadAttributeKind| {
        snapshot
            .cad_attributes()
            .iter()
            .find(|entry| entry.kind() == kind)
            .map(|entry| ParameterValue::Text(entry.id().to_string()))
    };
    // The first entry the reference `parameter` offers, by its filter.
    let first_for = |parameter: &ParameterDefinition, kind: CadAttributeKind| {
        snapshot
            .cad_attributes()
            .iter()
            .filter(|entry| entry.kind() == kind)
            .find(|entry| {
                parameter
                    .use_with
                    .as_deref()
                    .is_none_or(|use_with| entry.is_used_with(use_with))
            })
            .map(|entry| ParameterValue::Text(entry.id().to_string()))
    };
    let text = |text: &str| Some(ParameterValue::Text(text.to_string()));
    let number = |number: f64| Some(ParameterValue::Number(number));
    let cell = |key: &str, value| ParameterSetting {
        key: key.to_string(),
        value,
    };
    let name = match kind {
        CadAttributeKind::Layer => "Neuer Layer",
        CadAttributeKind::PenSet => "Neues Stiftset",
        CadAttributeKind::HatchPattern => "Neues Muster",
        CadAttributeKind::Surface => "Neue Oberfläche",
        CadAttributeKind::BuildingMaterial => "Neuer Baustoff",
        CadAttributeKind::Assembly => "Neuer Aufbau",
        CadAttributeKind::LineType => "Neuer Linientyp",
        CadAttributeKind::CriteriaSet => "Neues Kriterien-Set",
        CadAttributeKind::LayerCombination => "Neue Layer-Kombination",
    };
    cad_attribute_parameter_list(kind)
        .into_iter()
        .map(|parameter| ParameterSetting {
            value: match parameter.key.as_str() {
                "name" => text(name),
                "visible" => Some(ParameterValue::Switch(true)),
                "wireframe" => Some(ParameterValue::Switch(false)),
                "intersectionGroup" => number(DEFAULT_INTERSECTION_GROUP as f64),
                "locked" => Some(ParameterValue::Switch(false)),
                // Every Pen Set has the pens 1–255: those of „Standard“.
                "pens" => supplied_pen_sets()
                    .first()
                    .and_then(|standard| new_value_of(standard.get("pens")?, &parameter.kind)),
                "kind" => text("solid"),
                "scale" => text("paper"),
                "foregroundPen" | "cutForegroundPen" => number(1.0),
                "opacity" => number(100.0),
                "color" => text("#cccccc"),
                "textureSize.0" | "textureSize.1" => number(1.0),
                "roughness" => number(0.5),
                "metalness" | "transparency" => number(0.0),
                "cutHatchRef" => first_for(&parameter, CadAttributeKind::HatchPattern),
                "surfaceRef" => first(CadAttributeKind::Surface),
                "priority" => number(500.0),
                "layers" if kind == CadAttributeKind::LayerCombination => {
                    Some(layer_states(snapshot))
                }
                "layers" => Some(ParameterValue::Rows(
                    first(CadAttributeKind::BuildingMaterial)
                        .map(|material| {
                            vec![
                                cell("materialRef", Some(material)),
                                cell("thickness", number(0.2)),
                                cell("kind", text(LayerKind::Core.value())),
                            ]
                        })
                        .into_iter()
                        .collect(),
                )),
                // No criteria: every component.
                "criteria" => Some(ParameterValue::Rows(Vec::new())),
                // For every use.
                key if key.starts_with("useWith.") => Some(ParameterValue::Switch(true)),
                _ => None,
            },
            key: parameter.key,
        })
        .collect()
}

/// The rows of a Layer Combination with the state of every Layer of `snapshot`, in the order
/// of its file (#176): its ID and its four values, the standard value where it names none.
fn layer_states(snapshot: &ProjectSnapshot) -> ParameterValue {
    ParameterValue::Rows(
        snapshot
            .cad_attributes()
            .iter()
            .filter(|entry| entry.kind() == CadAttributeKind::Layer)
            .map(|layer| {
                let values = cad_attribute_values(layer);
                let value = |key: &str| {
                    values
                        .iter()
                        .find(|setting| setting.key == key)
                        .and_then(|setting| setting.value.clone())
                };
                let id = ParameterSetting {
                    key: "layerRef".to_string(),
                    value: Some(ParameterValue::Text(layer.id().to_string())),
                };
                std::iter::once(id)
                    .chain(
                        ["visible", "locked", "wireframe", "intersectionGroup"].map(|key| {
                            ParameterSetting {
                                key: key.to_string(),
                                value: value(key),
                            }
                        }),
                    )
                    .collect()
            })
            .collect(),
    )
}

/// The values of `entry` for each parameter of the list of its kind, in its order; where the
/// entry has none, the standard value of the field (see [`standard_value`]) or `None`.
pub fn cad_attribute_values(entry: &CadAttribute) -> Vec<ParameterSetting> {
    cad_attribute_parameter_list(entry.kind())
        .into_iter()
        .map(|parameter| ParameterSetting {
            value: use_with_value(entry, &parameter.key).or_else(|| {
                field_at(entry.json(), parameter.key.split('.'))
                    .and_then(|value| value_of(value, &parameter.kind))
                    .or_else(|| standard_value(entry.kind(), &parameter.key))
            }),
            key: parameter.key,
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
    let supplied = match kind {
        CadAttributeKind::PenSet => supplied_pen_sets(),
        CadAttributeKind::Surface => surface_catalog(),
        _ => Vec::new(),
    };
    supplied
        .iter()
        .map(|json| {
            cad_attribute_parameter_list(kind)
                .into_iter()
                .map(|parameter| ParameterSetting {
                    value: field_at(json, parameter.key.split('.'))
                        .and_then(|value| new_value_of(value, &parameter.kind)),
                    key: parameter.key,
                })
                .collect()
        })
        .collect()
}

/// `value` of a field as the value of a parameter of `kind` for a new entry: each row of a
/// table without its position, so that it gets its columns only.
fn new_value_of(value: &Value, kind: &ParameterKind) -> Option<ParameterValue> {
    value_of(value, kind).map(|value| match value {
        ParameterValue::Rows(rows) => ParameterValue::Rows(
            rows.into_iter()
                .map(|row| row.into_iter().filter(|cell| cell.key != ROW).collect())
                .collect(),
        ),
        value => value,
    })
}

/// The value the field `key` of an entry of `kind` has while the entry does not name it,
/// e.g. a Layer's `wireframe` or `locked` (open, #171) or a Surface's `textureAlpha`,
/// `false`, or a Line Type's `scale`, `paper` (#178); `None` for a field without a standard
/// value.
fn standard_value(kind: CadAttributeKind, key: &str) -> Option<ParameterValue> {
    match (kind, key) {
        (CadAttributeKind::Layer, "wireframe") => Some(ParameterValue::Switch(false)),
        (CadAttributeKind::Layer, "intersectionGroup") => {
            Some(ParameterValue::Number(DEFAULT_INTERSECTION_GROUP as f64))
        }
        (CadAttributeKind::Layer, "locked") => Some(ParameterValue::Switch(false)),
        (CadAttributeKind::Surface, "textureAlpha") => Some(ParameterValue::Switch(false)),
        (CadAttributeKind::LineType, "scale") => Some(ParameterValue::Text("paper".to_string())),
        _ => None,
    }
}

/// The field at `path` (keys and array indices) below `json`.
fn field_at<'v, 'k>(json: &'v Value, path: impl IntoIterator<Item = &'k str>) -> Option<&'v Value> {
    path.into_iter().try_fold(json, |json, key| match json {
        Value::Array(items) => key.parse::<usize>().ok().and_then(|index| items.get(index)),
        _ => json.get(key),
    })
}

/// `value` of a field as the value of a parameter of `kind`; `None` for `null` or a value
/// of another kind. Each row of a table has a cell per column and then the cell [`ROW`]
/// with its position.
fn value_of(value: &Value, kind: &ParameterKind) -> Option<ParameterValue> {
    if let ParameterKind::Table(columns) = kind {
        return value.as_array().map(|rows| {
            ParameterValue::Rows(
                rows.iter()
                    .enumerate()
                    .map(|(position, row)| {
                        columns
                            .iter()
                            .map(|column| ParameterSetting {
                                key: column.key.clone(),
                                value: row
                                    .get(&column.key)
                                    .and_then(|value| value_of(value, &column.kind)),
                            })
                            .chain([ParameterSetting::number(ROW, position as f64)])
                            .collect()
                    })
                    .collect(),
            )
        });
    }
    match value {
        Value::Number(number) => number.as_f64().map(ParameterValue::Number),
        Value::String(text) => Some(ParameterValue::Text(text.clone())),
        Value::Bool(switch) => Some(ParameterValue::Switch(*switch)),
        _ => None,
    }
}

/// How often each CAD Attribute entry of `snapshot` is used, by its ID: the number of 3D
/// Objects (`layerRef`, `parameters.materialRef`, `parameters.assemblyRef`,
/// `parameters.cutContourLineTypeRef`, `parameters.boundaryLineTypeRef`, the Surfaces of
/// `parameters.sideSurfaces` and `parameters.surface`) and of other entries (a Building Material's `cutHatchRef` and
/// `surfaceRef`, the `materialRef`, `boundaryLineTypeRef` and `endLineTypeRef` of an
/// Assembly's layers) that reference it, each counted once. An unused entry is missing.
pub fn cad_attribute_usages(snapshot: &ProjectSnapshot) -> BTreeMap<String, usize> {
    let mut usages = BTreeMap::new();
    let mut count = |references: BTreeSet<&str>| {
        for id in references {
            *usages.entry(id.to_string()).or_insert(0) += 1;
        }
    };
    for record in snapshot.object_records() {
        let Some(json) = record.json() else {
            continue;
        };
        let parameters = json.get("parameters");
        let parameter = |key| parameters.and_then(|parameters| string_field(parameters, key));
        count(
            [
                string_field(json, "layerRef"),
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
            .collect(),
        );
    }
    for entry in snapshot.cad_attributes() {
        let json = entry.json();
        let references = match entry.kind() {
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
            _ => BTreeSet::new(),
        };
        count(references);
    }
    usages
}

/// IDs of the 3D Objects of `snapshot` whose `layerRef` names a Layer that is hidden
/// (`visible` false). They are left out of every scene.
pub fn objects_on_hidden_layers(snapshot: &ProjectSnapshot) -> BTreeSet<String> {
    objects_on_layers_where(snapshot, "visible", false)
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
    let layers: BTreeSet<&str> = snapshot
        .cad_attributes()
        .iter()
        .filter(|entry| entry.kind() == CadAttributeKind::Layer)
        .filter(|layer| layer.json().get(field).and_then(Value::as_bool) == Some(value))
        .map(CadAttribute::id)
        .collect();
    snapshot
        .object_records()
        .filter_map(|record| record.json())
        .filter(|json| string_field(json, "layerRef").is_some_and(|layer| layers.contains(layer)))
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
    for edit in edits {
        match edit {
            CadAttributeEdit::Create { kind, settings } => {
                check_settings(*kind, settings)?;
                let id = ids.next_id(kind.id_prefix());
                let mut entry = Map::new();
                entry.insert("id".to_string(), Value::from(id.as_str()));
                write(&mut entry, *kind, settings);
                entries_of(snapshot, &mut files, *kind)?.push(Value::Object(entry));
                new_ids.push(id);
            }
            CadAttributeEdit::Change { id, settings } => {
                let kind = kind_of(snapshot, id)?;
                check_settings(kind, settings)?;
                let entry = entries_of(snapshot, &mut files, kind)?
                    .iter_mut()
                    .find(|entry| string_field(entry, "id") == Some(id))
                    .and_then(Value::as_object_mut)
                    .ok_or_else(|| no_cad_attribute(id))?;
                write(entry, kind, settings);
            }
            CadAttributeEdit::Delete { id } => {
                let kind = kind_of(snapshot, id)?;
                let entries = entries_of(snapshot, &mut files, kind)?;
                let count = entries.len();
                entries.retain(|entry| string_field(entry, "id") != Some(id));
                if entries.len() == count {
                    return Err(no_cad_attribute(id));
                }
                ids.retire(id);
            }
        }
    }

    let mut records: Vec<ChangedRecord> = files
        .into_iter()
        .map(|(kind, json)| {
            ChangedRecord::new(
                snapshot,
                kind.record_path(),
                Some(cad_record_text(kind, &json)),
            )
        })
        .filter(|record| record.before() != record.after())
        .collect();
    records.extend(ids.changed_record());
    Ok((new_ids, records))
}

/// Whether each of `settings` names a parameter of the list of `kind` with a value of its
/// kind.
fn check_settings(
    kind: CadAttributeKind,
    settings: &[ParameterSetting],
) -> Result<(), ProjectKernelError> {
    let list = cad_attribute_parameter_list(kind);
    let owner = match kind {
        CadAttributeKind::Assembly => format!("an {}", kind.label()),
        _ => format!("a {}", kind.label()),
    };
    settings
        .iter()
        .try_for_each(|setting| check_setting(&list, setting, &owner))
}

/// The kind of the entry `id` of `snapshot`.
fn kind_of(snapshot: &ProjectSnapshot, id: &str) -> Result<CadAttributeKind, ProjectKernelError> {
    snapshot
        .cad_attributes()
        .iter()
        .find(|entry| entry.id() == id)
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

/// Writes `settings` into `entry`, an entry of `kind`: a value in its place or at the end,
/// `None` removes the field, or makes it `null` where the format wants that (see
/// [`NULLABLE`]); an object left empty goes too. A table replaces its rows, each with the
/// fields of the row it was read from (see [`json_rows`]). A Hatch Pattern that is `solid`
/// has no line families, a Line Type that is `solid` no dashes; a criterion of a Criteria Set
/// without value has the value `null`. The switches of „Verwenden mit“ go into the list
/// `useWith` (see [`write_use_with`]).
fn write(entry: &mut Map<String, Value>, kind: CadAttributeKind, settings: &[ParameterSetting]) {
    let list = cad_attribute_parameter_list(kind);
    write_use_with(entry, kind, settings);
    for setting in settings {
        if use_with_switch(setting).is_some() {
            continue;
        }
        let path: Vec<&str> = setting.key.split('.').collect();
        match &setting.value {
            None if NULLABLE.contains(&setting.key.as_str()) => put(entry, &path, Value::Null),
            None => remove(entry, &path),
            Some(value) => {
                let kind = list
                    .iter()
                    .find(|parameter| parameter.key == setting.key)
                    .map_or(&ParameterKind::Text, |parameter| &parameter.kind);
                let json = match (value, kind) {
                    (ParameterValue::Rows(rows), ParameterKind::Table(columns)) => {
                        let before = path.split_first().and_then(|(first, rest)| {
                            field_at(entry.get(*first)?, rest.iter().copied())
                        });
                        json_rows(rows, columns, before)
                    }
                    _ => json_value(value, kind),
                };
                put(entry, &path, json);
            }
        }
    }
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

/// Sets the field at `path` below `object` to `value`, in its place or at the end, and
/// creates the objects and arrays on the way (an array where the next key is an index,
/// filled up with zeros).
fn put(object: &mut Map<String, Value>, path: &[&str], value: Value) {
    let Some((first, rest)) = path.split_first() else {
        return;
    };
    if rest.is_empty() {
        object.insert(first.to_string(), value);
        return;
    }
    let child = object.entry(first.to_string()).or_insert(Value::Null);
    put_in(child, rest, value);
}

fn put_in(json: &mut Value, path: &[&str], value: Value) {
    let Some((first, rest)) = path.split_first() else {
        *json = value;
        return;
    };
    if let Ok(index) = first.parse::<usize>() {
        if !json.is_array() {
            *json = Value::Array(Vec::new());
        }
        let items = json.as_array_mut().expect("made an array just now");
        while items.len() <= index {
            items.push(Value::from(0));
        }
        put_in(&mut items[index], rest, value);
    } else {
        if !json.is_object() {
            *json = Value::Object(Map::new());
        }
        let object = json.as_object_mut().expect("made an object just now");
        put(object, path, value);
    }
}

/// Removes the field at `path` below `object`, and an object that it leaves empty.
fn remove(object: &mut Map<String, Value>, path: &[&str]) {
    match path {
        [] => {}
        [last] => {
            object.shift_remove(*last);
        }
        [first, rest @ ..] => {
            if let Some(Value::Object(child)) = object.get_mut(*first) {
                remove(child, rest);
                if child.is_empty() {
                    object.shift_remove(*first);
                }
            }
        }
    }
}
