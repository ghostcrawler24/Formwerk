//! The table of each kind of CAD Attribute (#262): the path of its file, the prefix of its
//! IDs, its name in messages, the name of a new entry, its fields as a [`ParameterSchema`]
//! (definitions with bounds, standard values and the values of a new entry) and the entries
//! Formwerk supplies. „Attribute ändern“, the editor and validation read the kind from here,
//! so a new field of an entry is one line in its table. A Window Type or Door Type (#344)
//! takes its fields from the field table of the window or the door instead, so a new field of
//! a window is a field of its type without a line here.

use serde_json::Value;

use crate::ProjectSnapshot;
use crate::appearance::{COLOR, FILL, PEN, VISIBILITIES, VISIBILITY};
use crate::cad_attributes::{BUILTIN_TEXTURES, CadAttributeKind, LayerKind, use_label};
use crate::component::renovation::STATUSES as RENOVATION_STATUSES;
use crate::component::types::{read_type_value, type_fields, types_of_attribute, write_type_value};
use crate::criteria::{FIELDS as CRITERION_FIELDS, OPERATORS as CRITERION_OPERATORS};
use crate::hatch_orientation::{HATCH_ORIENTATION, HatchOrientation};
use crate::intersection_group::DEFAULT_INTERSECTION_GROUP;
use crate::model_view_options::{
    ASSEMBLIES, ASSEMBLY_DISPLAYS, DISPLAY, HATCHES, PlanDisplay, kinds_with_plan_displays,
};
use crate::object_parameters::{
    ParameterBound, ParameterCondition, ParameterDefinition, ParameterGroup, ParameterKind,
    ParameterOption, ParameterSetting, ParameterValue, TableGrid,
};
use crate::override_rules::CRITERIA_SET;
use crate::parameter_schema::{InitialValue, ParameterSchema, SchemaField, copied_value};
use crate::pen_sets::supplied_pen_sets;
use crate::renovation_filters::{LINE_TYPE, VISIBLE};
use crate::surface_catalog::surface_catalog;

/// The table of one kind of CAD Attribute.
pub(crate) struct CadAttributeTable {
    pub kind: CadAttributeKind,
    /// Path of the file, relative to the project folder, e.g. `cad/layers.json`.
    pub record_path: &'static str,
    /// Prefix of the IDs the kernel gives out, e.g. `layer` for `layer-001`.
    pub id_prefix: &'static str,
    /// Name of the kind in messages, e.g. `Layer`.
    pub label: &'static str,
    /// The name of a new entry, e.g. „Neuer Layer“.
    pub new_name: &'static str,
    /// The fields after `name` and before the switches of „Verwenden mit“; none for the types
    /// of a component, which have those of its field table (`component/types.rs`).
    fields: fn() -> Vec<SchemaField>,
    /// The entries Formwerk supplies, a new entry may start from one of them.
    supplied: fn() -> Vec<Value>,
}

/// The table of every kind, in the order of [`CadAttributeKind::ALL`].
const TABLES: [CadAttributeTable; 14] = [
    CadAttributeTable {
        kind: CadAttributeKind::Layer,
        record_path: "cad/layers.json",
        id_prefix: "layer",
        label: "Layer",
        new_name: "Neuer Layer",
        fields: layer_fields,
        supplied: Vec::new,
    },
    CadAttributeTable {
        kind: CadAttributeKind::PenSet,
        record_path: "cad/pen-sets.json",
        id_prefix: "pen-set",
        label: "Pen Set",
        new_name: "Neues Stiftset",
        fields: pen_set_fields,
        // „Standard“, „Graustufen“ and „Entwurf“ (#184).
        supplied: supplied_pen_sets,
    },
    CadAttributeTable {
        kind: CadAttributeKind::HatchPattern,
        record_path: "cad/hatch-patterns.json",
        id_prefix: "hatch",
        label: "Hatch Pattern",
        new_name: "Neues Muster",
        fields: hatch_pattern_fields,
        supplied: Vec::new,
    },
    CadAttributeTable {
        kind: CadAttributeKind::Surface,
        record_path: "cad/surfaces.json",
        id_prefix: "surface",
        label: "Surface",
        new_name: "Neue Oberfläche",
        fields: surface_fields,
        // The 30 Surfaces of the Oberflächen-Katalog (#189).
        supplied: surface_catalog,
    },
    CadAttributeTable {
        kind: CadAttributeKind::BuildingMaterial,
        record_path: "cad/building-materials.json",
        id_prefix: "material",
        label: "Building Material",
        new_name: "Neuer Baustoff",
        fields: building_material_fields,
        supplied: Vec::new,
    },
    CadAttributeTable {
        kind: CadAttributeKind::Assembly,
        record_path: "cad/assemblies.json",
        id_prefix: "assembly",
        label: "Assembly",
        new_name: "Neuer Aufbau",
        fields: assembly_fields,
        supplied: Vec::new,
    },
    CadAttributeTable {
        kind: CadAttributeKind::LineType,
        record_path: "cad/line-types.json",
        id_prefix: "line-type",
        label: "Line Type",
        new_name: "Neuer Linientyp",
        fields: line_type_fields,
        supplied: Vec::new,
    },
    CadAttributeTable {
        kind: CadAttributeKind::CriteriaSet,
        record_path: "cad/criteria.json",
        id_prefix: "criteria",
        label: "Criteria Set",
        new_name: "Neues Kriterien-Set",
        fields: criteria_set_fields,
        supplied: Vec::new,
    },
    CadAttributeTable {
        kind: CadAttributeKind::LayerCombination,
        record_path: "cad/layer-combinations.json",
        id_prefix: "layer-combination",
        label: "Layer Combination",
        new_name: "Neue Layer-Kombination",
        fields: layer_combination_fields,
        supplied: Vec::new,
    },
    CadAttributeTable {
        kind: CadAttributeKind::WindowType,
        record_path: "cad/window-types.json",
        id_prefix: "window-type",
        label: "Window Type",
        new_name: "Neuer Fenstertyp",
        fields: Vec::new,
        supplied: Vec::new,
    },
    CadAttributeTable {
        kind: CadAttributeKind::DoorType,
        record_path: "cad/door-types.json",
        id_prefix: "door-type",
        label: "Door Type",
        new_name: "Neuer Türtyp",
        fields: Vec::new,
        supplied: Vec::new,
    },
    CadAttributeTable {
        kind: CadAttributeKind::RenovationFilter,
        record_path: "cad/renovation-filters.json",
        id_prefix: "renovation-filter",
        label: "Renovation Filter",
        new_name: "Neuer Umbau-Filter",
        fields: renovation_filter_fields,
        supplied: Vec::new,
    },
    CadAttributeTable {
        kind: CadAttributeKind::ModelViewOptions,
        record_path: "cad/model-view-options.json",
        id_prefix: "model-view-options",
        label: "Model View Options",
        new_name: "Neue Modellansichtsoptionen",
        fields: model_view_options_fields,
        supplied: Vec::new,
    },
    CadAttributeTable {
        kind: CadAttributeKind::OverrideRule,
        record_path: "cad/override-rules.json",
        id_prefix: "override-rule",
        label: "Override Rule",
        new_name: "Neue Override-Regel",
        fields: override_rule_fields,
        supplied: Vec::new,
    },
];

impl CadAttributeKind {
    /// The table of this kind.
    pub(crate) fn table(self) -> &'static CadAttributeTable {
        TABLES
            .iter()
            .find(|table| table.kind == self)
            .expect("every kind has a table")
    }
}

/// The field of the uses of a Hatch Pattern or Assembly (see [`CadAttributeKind::uses`]).
pub(crate) const USE_WITH: &str = "useWith";

/// The first and the last pen number: every Pen Set has the pens 1–255 (#184), so a pen
/// number names a pen whichever Pen Set draws.
const FIRST_PEN: f64 = 1.0;
const LAST_PEN: f64 = 255.0;

impl CadAttributeTable {
    /// The fields of an entry, in the order of the editor, with the fields of `cad/` (see
    /// `Documentation/zeichenwerkzeuge/cad-attribute.md`): `name`, the fields of the kind,
    /// then a switch per use of „Verwenden mit“, which „Attribute ändern“ turns into the list
    /// `useWith`. A field inside an object or array has the path to it as its key, with dots,
    /// e.g. `physical.density` or `textureSize.0`.
    pub fn schema(&self) -> ParameterSchema {
        // Before the name: the code of a Window or Door Type, the next free one (#344).
        let types = types_of_attribute(self.kind);
        let code = types.map(|types| {
            SchemaField::new(parameter("code", "Kürzel", ParameterKind::Text))
                .initial(InitialValue::NextCode(types.kind()))
        });
        let name = SchemaField::new(parameter("name", "Name", ParameterKind::Text))
            .initial(InitialValue::Value(text(self.new_name)));
        let uses = self.kind.uses().into_iter().map(|use_with| {
            // For every use.
            SchemaField::new(parameter(
                &format!("{USE_WITH}.{use_with}"),
                use_label(use_with),
                ParameterKind::Switch,
            ))
            .initial(InitialValue::Value(ParameterValue::Switch(true)))
        });
        let owner = match self.kind {
            CadAttributeKind::Assembly | CadAttributeKind::OverrideRule => {
                format!("an {}", self.label)
            }
            _ => format!("a {}", self.label),
        };
        let fields = code
            .into_iter()
            .chain([name])
            .chain((self.fields)())
            .chain(types.map(type_fields).unwrap_or_default())
            .chain(uses)
            .collect();
        ParameterSchema::new(&owner, fields)
    }

    /// The entries Formwerk supplies of this kind, each as JSON without ID.
    pub fn supplied(&self) -> Vec<Value> {
        (self.supplied)()
    }

    /// The value of the field `key` of `schema` (the schema of this kind) in `entry`: at its
    /// path, else its standard value; a value of a Window or Door Type as the field table of
    /// the window or door reads it (#344).
    pub fn read(
        &self,
        schema: &ParameterSchema,
        entry: &Value,
        key: &str,
    ) -> Option<ParameterValue> {
        match types_of_attribute(self.kind) {
            Some(types) if !matches!(key, "code" | "name") => read_type_value(types, entry, key),
            _ => schema.read(entry, key),
        }
    }

    /// Writes `setting` into `entry` at the path of its field of `schema` (see
    /// [`ParameterSchema::write`]); a value of a Window or Door Type below `values`, as the
    /// field table of the window or door writes it (#344).
    pub fn write(&self, schema: &ParameterSchema, entry: &mut Value, setting: &ParameterSetting) {
        match types_of_attribute(self.kind) {
            Some(types) if !matches!(setting.key.as_str(), "code" | "name") => {
                write_type_value(types, entry, setting);
            }
            _ => schema.write(entry, setting),
        }
    }
}

/// The definition of the pen numbers of a Pen Set, whose bounds every pen number has.
pub(crate) fn pen_number_definition() -> ParameterDefinition {
    within(
        "number",
        "Nummer",
        ParameterKind::Integer,
        FIRST_PEN,
        LAST_PEN,
    )
}

fn parameter(key: &str, label: &str, kind: ParameterKind) -> ParameterDefinition {
    ParameterDefinition::new(key, label, ParameterGroup::General, kind)
}

fn bound(value: f64, inclusive: bool) -> Option<ParameterBound> {
    Some(ParameterBound { value, inclusive })
}

fn within(key: &str, label: &str, kind: ParameterKind, low: f64, high: f64) -> ParameterDefinition {
    ParameterDefinition {
        min: bound(low, true),
        max: bound(high, true),
        ..parameter(key, label, kind)
    }
}

fn positive(key: &str, label: &str, kind: ParameterKind) -> ParameterDefinition {
    ParameterDefinition {
        min: bound(0.0, false),
        ..parameter(key, label, kind)
    }
}

fn at_least_zero(key: &str, label: &str, kind: ParameterKind) -> ParameterDefinition {
    ParameterDefinition {
        min: bound(0.0, true),
        ..parameter(key, label, kind)
    }
}

fn optional(definition: ParameterDefinition) -> ParameterDefinition {
    ParameterDefinition {
        optional: true,
        ..definition
    }
}

/// `definition` as a detail column of its table, shown below it for the chosen row (#275).
fn detail(definition: ParameterDefinition) -> ParameterDefinition {
    ParameterDefinition {
        detail: true,
        ..definition
    }
}

pub(crate) fn pen(key: &str, label: &str) -> ParameterDefinition {
    within(key, label, ParameterKind::Pen, FIRST_PEN, LAST_PEN)
}

fn text(text: &str) -> ParameterValue {
    ParameterValue::Text(text.to_string())
}

fn value(value: ParameterValue) -> InitialValue {
    InitialValue::Value(value)
}

fn number(number: f64) -> InitialValue {
    InitialValue::Value(ParameterValue::Number(number))
}

fn switch(switch: bool) -> ParameterValue {
    ParameterValue::Switch(switch)
}

/// While `key` has the text `value`.
fn while_text(key: &str, value: &str) -> Option<ParameterCondition> {
    Some(ParameterCondition {
        key: key.to_string(),
        values: vec![Some(text(value))],
        negated: false,
    })
}

/// „Gebunden an“ of a Hatch Pattern or Line Type.
fn scale() -> ParameterDefinition {
    parameter(
        "scale",
        "Gebunden an",
        ParameterKind::Choice(vec![
            ParameterOption::new("paper", "Papier (mm)"),
            ParameterOption::new("model", "Modell (m)"),
        ]),
    )
}

fn layer_fields() -> Vec<SchemaField> {
    let group = DEFAULT_INTERSECTION_GROUP as f64;
    vec![
        SchemaField::new(parameter("visible", "Sichtbar", ParameterKind::Switch))
            .initial(value(switch(true))),
        // Missing: not as wireframe, the standard group, open (#171).
        SchemaField::new(parameter(
            "wireframe",
            "3D als Drahtmodell",
            ParameterKind::Switch,
        ))
        .standard(switch(false))
        .initial(value(switch(false))),
        SchemaField::new(at_least_zero(
            "intersectionGroup",
            "Verschneidungsgruppe",
            ParameterKind::Integer,
        ))
        .standard(ParameterValue::Number(group))
        .initial(number(group)),
        SchemaField::new(parameter("locked", "Gesperrt", ParameterKind::Switch))
            .standard(switch(false))
            .initial(value(switch(false))),
        // Empty: at the top (#174).
        SchemaField::new(optional(parameter("folder", "Ordner", ParameterKind::Text))),
    ]
}

fn pen_set_fields() -> Vec<SchemaField> {
    vec![
        SchemaField::new(ParameterDefinition {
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
                    pen_number_definition(),
                    parameter("color", "Farbe", ParameterKind::Color),
                    positive("width", "Dicke (mm)", ParameterKind::Number),
                    // Empty by default (#184).
                    optional(parameter(
                        "description",
                        "Beschreibung",
                        ParameterKind::Text,
                    )),
                ]),
            )
        })
        // Every Pen Set has the pens 1–255: those of „Standard“.
        .initial(InitialValue::FromProject(|_, parameter| {
            copied_value(supplied_pen_sets().first()?.get("pens")?, &parameter.kind)
        })),
    ]
}

fn hatch_pattern_fields() -> Vec<SchemaField> {
    vec![
        SchemaField::new(parameter(
            "kind",
            "Art",
            ParameterKind::Choice(vec![
                ParameterOption::new("solid", "Vollfläche"),
                ParameterOption::new("lines", "Linienscharen"),
            ]),
        ))
        .initial(value(text("solid"))),
        // Without line families while solid.
        SchemaField::new(ParameterDefinition {
            condition: while_text("kind", "lines"),
            ..optional(parameter(
                "lines",
                "Linienscharen",
                ParameterKind::Table(vec![
                    parameter("angle", "Winkel", ParameterKind::Angle),
                    positive("spacing", "Abstand", ParameterKind::Number),
                    parameter("offset", "Versatz", ParameterKind::Number),
                ]),
            ))
        }),
        SchemaField::new(scale()).initial(value(text("paper"))),
        SchemaField::new(pen("foregroundPen", "Vordergrundstift")).initial(number(1.0)),
        // `null` without a pen.
        SchemaField::new(optional(pen("backgroundPen", "Hintergrundstift"))).nullable(),
        SchemaField::new(within(
            "opacity",
            "Deckkraft (%)",
            ParameterKind::Integer,
            0.0,
            100.0,
        ))
        .initial(number(100.0)),
    ]
}

fn surface_fields() -> Vec<SchemaField> {
    let share = |key: &str, label: &str, initial: f64| {
        SchemaField::new(within(key, label, ParameterKind::Number, 0.0, 1.0))
            .initial(number(initial))
    };
    vec![
        SchemaField::new(parameter("color", "Farbe", ParameterKind::Color))
            .initial(value(text("#cccccc"))),
        // `null` without a texture.
        SchemaField::new(optional(parameter(
            "texture",
            "Textur",
            ParameterKind::Choice(
                BUILTIN_TEXTURES
                    .iter()
                    .map(|name| {
                        ParameterOption::new(&format!("builtin:{name}"), texture_label(name))
                    })
                    .collect(),
            ),
        )))
        .nullable(),
        SchemaField::new(positive(
            "textureSize.0",
            "Texturbreite",
            ParameterKind::Length,
        ))
        .initial(number(1.0)),
        SchemaField::new(positive(
            "textureSize.1",
            "Texturhöhe",
            ParameterKind::Length,
        ))
        .initial(number(1.0)),
        // Off without the field; only with a texture, whose alpha it takes.
        SchemaField::new(ParameterDefinition {
            condition: Some(ParameterCondition {
                key: "texture".to_string(),
                values: vec![None],
                negated: true,
            }),
            ..optional(parameter(
                "textureAlpha",
                "Transparenz aus der Textur",
                ParameterKind::Switch,
            ))
        })
        .standard(switch(false)),
        share("roughness", "Rauheit", 0.5),
        share("metalness", "Metall", 0.0),
        share("transparency", "Transparenz", 0.0),
        // Without both the Surface does not glow (#188).
        SchemaField::new(optional(parameter(
            "emission.color",
            "Leuchtfarbe",
            ParameterKind::Color,
        ))),
        SchemaField::new(optional(at_least_zero(
            "emission.strength",
            "Leuchtstärke",
            ParameterKind::Number,
        ))),
    ]
}

fn building_material_fields() -> Vec<SchemaField> {
    let physical = |key: &str, label: &str| {
        SchemaField::new(optional(at_least_zero(key, label, ParameterKind::Number)))
    };
    vec![
        // The first Hatch Pattern for the cut.
        SchemaField::new(ParameterDefinition {
            use_with: Some("cut".to_string()),
            ..parameter(
                "cutHatchRef",
                "Schnittschraffur",
                ParameterKind::CadAttribute(CadAttributeKind::HatchPattern),
            )
        })
        .initial(InitialValue::FromProject(first_entry)),
        SchemaField::new(pen("cutForegroundPen", "Vordergrundstift")).initial(number(1.0)),
        SchemaField::new(optional(pen("cutBackgroundPen", "Hintergrundstift"))).nullable(),
        // The first Surface of the project.
        SchemaField::new(parameter(
            "surfaceRef",
            "Oberfläche",
            ParameterKind::CadAttribute(CadAttributeKind::Surface),
        ))
        .initial(InitialValue::FromProject(first_entry)),
        SchemaField::new(within(
            "priority",
            "Verschneidungspriorität",
            ParameterKind::Integer,
            0.0,
            999.0,
        ))
        .initial(number(500.0)),
        physical("physical.conductivity", "Wärmeleitfähigkeit (W/mK)"),
        physical("physical.density", "Rohdichte (kg/m³)"),
        physical("physical.heatCapacity", "Wärmekapazität (J/kgK)"),
        // The environmental values are optional numbers of at least 0 like the physical
        // ones (#183).
        physical("environmental.embodiedEnergy", "Graue Energie (MJ/kg)"),
        physical(
            "environmental.embodiedCarbon",
            "CO₂-Äquivalent (kg CO₂-eq/kg)",
        ),
    ]
}

fn assembly_fields() -> Vec<SchemaField> {
    vec![
        SchemaField::new(ParameterDefinition {
            // Each row is a „Schicht“; its lines and hatch stand below the table (#275).
            row_label: Some("Schicht".to_string()),
            ..parameter(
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
                                .map(|kind| {
                                    ParameterOption::new(kind.value(), layer_kind_label(kind))
                                })
                                .collect(),
                        ),
                    ),
                    // The boundary to the next layer and the end lines at a free end (#180);
                    // without a pen the wall's contour pen, without a Line Type solid.
                    detail(optional(pen("boundaryPen", "Stift der Schichtlinie"))),
                    detail(optional(parameter(
                        "boundaryLineTypeRef",
                        "Linientyp der Schichtlinie",
                        ParameterKind::CadAttribute(CadAttributeKind::LineType),
                    ))),
                    detail(optional(pen("endPen", "Stift der Endlinie"))),
                    detail(optional(parameter(
                        "endLineTypeRef",
                        "Linientyp der Endlinie",
                        ParameterKind::CadAttribute(CadAttributeKind::LineType),
                    ))),
                    // The orientation of the layer's cut hatch (#195); empty is global.
                    detail(optional(parameter(
                        HATCH_ORIENTATION,
                        "Ausrichtung der Schnittschraffur",
                        ParameterKind::Choice(
                            HatchOrientation::ALL
                                .map(|orientation| {
                                    ParameterOption::new(orientation.key(), orientation.label())
                                })
                                .to_vec(),
                        ),
                    ))),
                ]),
            )
        })
        // One core layer of 0.20 m of the first Building Material, none without one.
        .initial(InitialValue::FromProject(|snapshot, _| {
            let cell = |key: &str, value| ParameterSetting {
                key: key.to_string(),
                value: Some(value),
            };
            Some(ParameterValue::Rows(
                first_of(snapshot, CadAttributeKind::BuildingMaterial, None)
                    .map(|material| {
                        vec![
                            cell("materialRef", material),
                            cell("thickness", ParameterValue::Number(0.2)),
                            cell("kind", text(LayerKind::Core.value())),
                        ]
                    })
                    .into_iter()
                    .collect(),
            ))
        })),
    ]
}

fn line_type_fields() -> Vec<SchemaField> {
    vec![
        SchemaField::new(parameter(
            "kind",
            "Art",
            ParameterKind::Choice(vec![
                ParameterOption::new("solid", "Durchgezogen"),
                ParameterOption::new("dashed", "Gestrichelt"),
            ]),
        ))
        .initial(value(text("solid"))),
        // Without dashes while solid.
        SchemaField::new(ParameterDefinition {
            condition: while_text("kind", "dashed"),
            ..optional(parameter(
                "dashes",
                "Striche",
                ParameterKind::Table(vec![
                    positive("dash", "Strich", ParameterKind::Number),
                    positive("gap", "Lücke", ParameterKind::Number),
                ]),
            ))
        }),
        // Missing: paper (#178).
        SchemaField::new(scale())
            .standard(text("paper"))
            .initial(value(text("paper"))),
    ]
}

fn criteria_set_fields() -> Vec<SchemaField> {
    let field_labels: [&str; CRITERION_FIELDS.len()] = [
        "Typ",
        "Layer",
        "Aufbau",
        "Baustoff",
        "Geschoss",
        "Höhe",
        "Dicke",
        "Name",
        "Umbau-Status",
        "Funktion",
        "Fenstertyp",
        "Türtyp",
        "Fenster-/Türtyp",
        "Host",
        "Block",
        "ID",
        "Detail",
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
    vec![
        SchemaField::new(parameter(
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
                optional(parameter("value", "Wert", ParameterKind::CriterionValue)),
            ]),
        ))
        // No criteria: every component.
        .initial(value(ParameterValue::Rows(Vec::new()))),
    ]
}

/// A row per Layer with its four values, like the Layer itself (#176).
fn layer_combination_fields() -> Vec<SchemaField> {
    vec![
        SchemaField::new(parameter(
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
                at_least_zero(
                    "intersectionGroup",
                    "Verschneidungsgruppe",
                    ParameterKind::Integer,
                ),
            ]),
        ))
        .initial(InitialValue::FromProject(|snapshot, _| {
            Some(layer_states(snapshot))
        })),
    ]
}

/// The fields of each Renovation Status of an Umbau-Filter, below the object of the status
/// (`existing.visible`): whether its components are shown, and the pen, colour and Line Type
/// they are drawn with, each optional (#587).
fn renovation_filter_fields() -> Vec<SchemaField> {
    RENOVATION_STATUSES
        .iter()
        .flat_map(|(status, label)| {
            let field = |name: &str| format!("{status}.{name}");
            [
                SchemaField::new(parameter(
                    &field(VISIBLE),
                    &format!("{label} sichtbar"),
                    ParameterKind::Switch,
                ))
                // Missing: shown.
                .standard(switch(true))
                .initial(value(switch(true))),
                SchemaField::new(optional(pen(&field(PEN), &format!("{label} Stift")))),
                SchemaField::new(optional(parameter(
                    &field(COLOR),
                    &format!("{label} Farbe"),
                    ParameterKind::Color,
                ))),
                SchemaField::new(optional(parameter(
                    &field(LINE_TYPE),
                    &format!("{label} Linientyp"),
                    ParameterKind::CadAttribute(CadAttributeKind::LineType),
                ))),
            ]
        })
        .collect()
}

/// The fields of Modellansichtsoptionen: `hatches` and `assemblies`, then for each kind whose
/// Component Module names stages how its components are drawn (#589), e.g. `window.display`.
fn model_view_options_fields() -> Vec<SchemaField> {
    let [(full, _), _] = ASSEMBLY_DISPLAYS;
    let mut fields = vec![
        SchemaField::new(parameter(HATCHES, "Schraffuren", ParameterKind::Switch))
            // Missing: hatched.
            .standard(switch(true))
            .initial(value(switch(true))),
        SchemaField::new(parameter(
            ASSEMBLIES,
            "Aufbauten",
            ParameterKind::Choice(
                ASSEMBLY_DISPLAYS
                    .iter()
                    .map(|(value, label)| ParameterOption::new(value, label))
                    .collect(),
            ),
        ))
        .standard(text(full))
        .initial(value(text(full))),
    ];
    fields.extend(kinds_with_plan_displays().map(|(kind, displays)| {
        // Missing: detailed.
        let standard = text(PlanDisplay::default().value());
        SchemaField::new(parameter(
            &format!("{}.{DISPLAY}", kind.record_text()),
            kind.display_name_plural(),
            ParameterKind::Choice(
                displays
                    .iter()
                    .map(|display| ParameterOption::new(display.value(), display.label()))
                    .collect(),
            ),
        ))
        .standard(standard.clone())
        .initial(value(standard))
    }));
    fields
}

/// The fields of an Override-Regel (#590): its Criteria Set, and how what the set hits is
/// drawn, each optional: an empty one leaves what the Pen Set, the Umbau-Filter and the rules
/// before it say.
fn override_rule_fields() -> Vec<SchemaField> {
    // Empty in a project without Criteria Sets: the rule hits nothing, with a warning.
    let criteria_set = SchemaField::new(optional(parameter(
        CRITERIA_SET,
        "Kriterien-Set",
        ParameterKind::CadAttribute(CadAttributeKind::CriteriaSet),
    )))
    .initial(InitialValue::FromProject(first_entry));
    std::iter::once(criteria_set)
        .chain(drawing_fields())
        .collect()
}

/// How an Override-Regel (#590) or a View Override (#591) draws a component, each optional.
pub(crate) fn drawing_fields() -> Vec<SchemaField> {
    vec![
        SchemaField::new(optional(parameter(
            VISIBILITY,
            "Sichtbarkeit",
            ParameterKind::Choice(
                VISIBILITIES
                    .iter()
                    .map(|(value, label)| ParameterOption::new(value, label))
                    .collect(),
            ),
        ))),
        SchemaField::new(optional(pen(PEN, "Stift"))),
        SchemaField::new(optional(parameter(COLOR, "Farbe", ParameterKind::Color))),
        SchemaField::new(optional(parameter(FILL, "Füllung", ParameterKind::Color))),
        SchemaField::new(optional(parameter(
            LINE_TYPE,
            "Linientyp",
            ParameterKind::CadAttribute(CadAttributeKind::LineType),
        ))),
    ]
}

/// The first entry of `snapshot` that the reference `parameter` offers, by its kind and
/// filter.
fn first_entry(
    snapshot: &ProjectSnapshot,
    parameter: &ParameterDefinition,
) -> Option<ParameterValue> {
    match parameter.kind {
        ParameterKind::CadAttribute(kind) => {
            first_of(snapshot, kind, parameter.use_with.as_deref())
        }
        _ => None,
    }
}

/// The ID of the first entry of `kind` in `snapshot` for the use `use_with` (any without).
fn first_of(
    snapshot: &ProjectSnapshot,
    kind: CadAttributeKind,
    use_with: Option<&str>,
) -> Option<ParameterValue> {
    snapshot
        .cad_attributes()
        .iter()
        .filter(|entry| entry.kind() == kind)
        .find(|entry| use_with.is_none_or(|use_with| entry.is_used_with(use_with)))
        .map(|entry| text(entry.id()))
}

/// The rows of a Layer Combination with the state of every Layer of `snapshot`, in the order
/// of its file (#176): its ID and its four values, the standard value where it names none.
fn layer_states(snapshot: &ProjectSnapshot) -> ParameterValue {
    let layer = CadAttributeKind::Layer.table().schema();
    ParameterValue::Rows(
        snapshot
            .cad_attributes()
            .iter()
            .filter(|entry| entry.kind() == CadAttributeKind::Layer)
            .map(|entry| {
                let id = ParameterSetting {
                    key: "layerRef".to_string(),
                    value: Some(text(entry.id())),
                };
                std::iter::once(id)
                    .chain(
                        ["visible", "locked", "wireframe", "intersectionGroup"].map(|key| {
                            ParameterSetting {
                                key: key.to_string(),
                                value: layer.read(entry.json(), key),
                            }
                        }),
                    )
                    .collect()
            })
            .collect(),
    )
}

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
