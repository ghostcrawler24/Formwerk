//! The parameter list of a Main Node and „Einstellungen ändern“ (`ChangeObjectParameters`).
//!
//! The kernel knows what is valid, so it describes the parameters of each tool as data: key,
//! label, group, kind, bounds and the condition under which a field applies. The settings
//! dialog of the UI is built from this list alone. The same list says where each value
//! lives in the record, so reading the values of a component and „Einstellungen ändern“
//! follow it too. In M3 the wall is the one tool with a list.
//!
//! A value the list allows but the project may not have (a thickness of zero, a Layer that
//! does not exist) is written, and validation blocks it; what the list does not allow (an
//! unknown key, a value of the wrong kind, a field whose condition does not hold) is an
//! invalid change.

use serde_json::{Map, Value};

use crate::cad_attributes::{CadAttributeKind, wall_layer};
use crate::component_kind::ComponentKind;
use crate::connection::RecordEdits;
use crate::derivation::{DEFAULT_CUT_CONTOUR_PEN, ReferenceSide, WallLayer, wall_layers};
use crate::general_material::general_material;
use crate::hatch_orientation::{HATCH_ORIENTATION, HatchOrientation};
use crate::line_types::{LineTypeKind, derive_line_types};
use crate::numerical_interpretation::{
    json_number, reference_side, resolved_wall_height, round_coordinate, wall_base_offset,
    wall_top_storey,
};
use crate::reference_side_switch::move_reference_lines;
use crate::side_surfaces::{
    SEPARATE_SIDES, separate_sides, side_of_key, side_surface_field, side_surface_parameters,
    write_separate_sides, write_side_surface,
};
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// The group a parameter is shown in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterGroup {
    /// „Geometrie“.
    Geometry,
    /// „Geschosse“.
    Storeys,
    /// „Aufbau“.
    Structure,
    /// „Darstellung“.
    Display,
    /// „Projektinfo“, of the Project Settings.
    ProjectInfo,
    /// „Einheiten“, of the Project Settings.
    Units,
    /// „Höhenbezug“, of the Project Settings.
    Elevation,
    /// „Allgemein“, of a CAD Attribute entry.
    General,
    /// „Oberflächen“: the Surface of each side of a wall (#187).
    Surfaces,
}

/// What a parameter holds and so which field the dialog shows for it.
#[derive(Debug, Clone, PartialEq)]
pub enum ParameterKind {
    /// A length in metres, a number.
    Length,
    /// An angle in degrees, a number.
    Angle,
    /// A number without unit.
    Number,
    /// A whole number.
    Integer,
    /// One of the options, by its value, a text.
    Choice(Vec<ParameterOption>),
    /// The ID of a CAD Attribute entry of that kind, a text.
    CadAttribute(CadAttributeKind),
    /// The ID of a Storey, a text.
    Storey,
    /// On or off.
    Switch,
    /// A free text, e.g. the address of the project.
    Text,
    /// A colour `#rrggbb`, a text.
    Color,
    /// A list of rows, each with a value per column, e.g. the pens of a Pen Set or the
    /// layers of an Assembly, in their order; its value is [`ParameterValue::Rows`].
    Table(Vec<ParameterDefinition>),
    /// The value of a criterion of a Criteria Set: a number or a text, of the kind its field
    /// takes (see [`crate::Criterion`]); validation checks that it fits.
    CriterionValue,
    /// The number of a pen, a whole number from 1 to 255 (the bounds of the parameter), e.g.
    /// the foreground pen of a Hatch Pattern: in every Pen Set the same pen (#186).
    Pen,
}

/// One option of a [`ParameterKind::Choice`]: the value in the record and its label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterOption {
    pub value: String,
    pub label: String,
}

impl ParameterOption {
    pub fn new(value: &str, label: &str) -> Self {
        Self {
            value: value.to_string(),
            label: label.to_string(),
        }
    }
}

/// A lower or upper bound of a number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterBound {
    pub value: f64,
    /// Whether the bound itself is allowed.
    pub inclusive: bool,
}

/// When a parameter applies: while the parameter `key` has one of `values` (`None` for
/// none), or with `negated` while it has none of them.
#[derive(Debug, Clone, PartialEq)]
pub struct ParameterCondition {
    pub key: String,
    pub values: Vec<Option<ParameterValue>>,
    pub negated: bool,
}

impl ParameterCondition {
    /// Whether the condition holds while the parameter [`Self::key`] has `value` (`None`
    /// for none). The one place that evaluates a condition; the UI mirrors it for the
    /// fields it shows (`applies` in `app/src/workspace/ParameterForm.ts`).
    pub fn holds(&self, value: Option<&ParameterValue>) -> bool {
        self.values
            .iter()
            .any(|candidate| candidate.as_ref() == value)
            != self.negated
    }
}

/// One parameter of a Main Node.
#[derive(Debug, Clone, PartialEq)]
pub struct ParameterDefinition {
    /// Name of the value, as in the record where it is stored, e.g. `thickness`.
    pub key: String,
    /// Label of the field, e.g. „Dicke“.
    pub label: String,
    pub group: ParameterGroup,
    pub kind: ParameterKind,
    /// Whether the parameter may have no value, e.g. a wall without Building Material.
    pub optional: bool,
    pub min: Option<ParameterBound>,
    pub max: Option<ParameterBound>,
    /// When the parameter applies; always without one.
    pub condition: Option<ParameterCondition>,
    /// The filter of a reference ([`ParameterKind::CadAttribute`]): the use its entry must
    /// be for, one of [`CadAttributeKind::uses`], e.g. `cut` for the cut fill of a Building
    /// Material (#181). Only entries for it are offered, and validation refuses the others.
    /// `None` for any entry of the kind.
    pub use_with: Option<String>,
    /// For a table ([`ParameterKind::Table`]) with fixed rows, shown as a grid, e.g. the
    /// pens of a Pen Set (#185): which of its columns the fields of the grid show. `None`
    /// for a table whose rows are added, removed and moved, and for every other parameter.
    pub grid: Option<TableGrid>,
}

/// A table with fixed rows, shown as a grid (Raster) of fields, one per row, e.g. the 255
/// pens of a Pen Set (#185): no row is added, removed or moved. Each field shows the value
/// of its row's column `label`, which does not change either, on the colour of its column
/// `color`, with its column `title` as the title; beside the grid the dialog edits the
/// other columns of the row chosen in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableGrid {
    pub label: String,
    pub color: String,
    pub title: String,
}

/// The value of a parameter: a number for lengths, angles and numbers, a text for choices,
/// references and colours, a switch, the rows of a table with a setting per column.
#[derive(Debug, Clone, PartialEq)]
pub enum ParameterValue {
    Number(f64),
    Text(String),
    Switch(bool),
    Rows(Vec<Vec<ParameterSetting>>),
}

/// The key of the cell that each row of a table has beside its columns when read: the
/// position of the row in its field, from 0, as a number. An editor sends it back with the
/// row, wherever the row moved; the row then keeps its fields that are no column, e.g. a
/// field of a newer Formwerk, each in its place. A new row has none. No column is called
/// so.
pub(crate) const ROW: &str = "row";

/// A parameter with its value, `None` for none: the value of a component, or one to set.
#[derive(Debug, Clone, PartialEq)]
pub struct ParameterSetting {
    pub key: String,
    pub value: Option<ParameterValue>,
}

impl ParameterSetting {
    /// The parameter `key` with the number `value`, e.g. a thickness of 0.24 m.
    pub fn number(key: &str, value: f64) -> Self {
        Self {
            key: key.to_string(),
            value: Some(ParameterValue::Number(value)),
        }
    }
}

/// Whether `setting` is a parameter of the Main Node of the tool `tool` with a value of its
/// kind, e.g. for the Werkzeug-Voreinstellungen, which are not written into a project. A
/// tool without a parameter list, an unknown key or a value of the wrong kind is a
/// [`ProjectKernelError::InvalidChange`].
pub fn check_tool_setting(
    tool: &str,
    setting: &ParameterSetting,
) -> Result<(), ProjectKernelError> {
    let list = parameter_list(tool).ok_or_else(|| {
        ProjectKernelError::invalid_change(format!("the tool {tool} has no parameter list"))
    })?;
    check_setting(&list, setting, &format!("a {tool}"))
}

/// The standard value of each parameter of the Main Node of the tool `tool` in `snapshot`,
/// in the order of its list, `None` for none: what a new component starts with without
/// Werkzeug-Voreinstellungen. For the wall the height 2.80 m, the thickness 0.24 m without
/// Building Material and Assembly, Reference Side centre, straight, upright, without offset
/// and Top Storey, on the Layer „Wand“ of the project, else its first. `None` for a tool
/// without a parameter list.
pub fn tool_standard_values(
    snapshot: &ProjectSnapshot,
    tool: &str,
) -> Option<Vec<ParameterSetting>> {
    let list = parameter_list(tool)?;
    let text = |text: &str| Some(ParameterValue::Text(text.to_string()));
    Some(
        list.into_iter()
            .map(|parameter| {
                let value = match parameter.key.as_str() {
                    "height" => Some(ParameterValue::Number(STANDARD_WALL_HEIGHT)),
                    "thickness" => Some(ParameterValue::Number(STANDARD_WALL_THICKNESS)),
                    ARC_ANGLE | "inclination" | BASE_OFFSET => Some(ParameterValue::Number(0.0)),
                    "referenceSide" => text(ReferenceSide::Center.key()),
                    STRUCTURE => text("thickness"),
                    "layerRef" => wall_layer(snapshot).map(ParameterValue::Text),
                    "materialRef" => first_wall_material(snapshot).map(ParameterValue::Text),
                    CUT_CONTOUR_PEN => {
                        Some(ParameterValue::Number(f64::from(DEFAULT_CUT_CONTOUR_PEN)))
                    }
                    CUT_CONTOUR_LINE_TYPE_REF => {
                        first_solid_line_type(snapshot).map(ParameterValue::Text)
                    }
                    HATCH_ORIENTATION => text(HatchOrientation::Global.key()),
                    SEPARATE_SIDES => Some(ParameterValue::Switch(false)),
                    _ => None,
                };
                ParameterSetting {
                    key: parameter.key,
                    value,
                }
            })
            .collect(),
    )
}

/// The Building Material „Allgemein“ of the project if it may be used with walls (#214),
/// else the first one, in the order of its file, that may (#210); `None` without one.
fn first_wall_material(snapshot: &ProjectSnapshot) -> Option<String> {
    general_material(snapshot).or_else(|| first_material_for_walls(snapshot))
}

fn first_material_for_walls(snapshot: &ProjectSnapshot) -> Option<String> {
    snapshot
        .cad_attributes()
        .iter()
        .find(|entry| {
            entry.kind() == CadAttributeKind::BuildingMaterial && entry.is_used_with("wall")
        })
        .map(|entry| entry.id().to_string())
}

/// The first solid Line Type of the project, in the order of its file (#210); `None` without
/// one, which draws solid as well.
fn first_solid_line_type(snapshot: &ProjectSnapshot) -> Option<String> {
    derive_line_types(snapshot)
        .into_iter()
        .find(|line_type| line_type.kind() == LineTypeKind::Solid)
        .map(|line_type| line_type.id().to_string())
}

/// Height of a new wall without Werkzeug-Voreinstellungen (metres).
const STANDARD_WALL_HEIGHT: f64 = 2.8;

/// Thickness of a new wall without Werkzeug-Voreinstellungen, and of one whose preset
/// Assembly the project lacks (metres).
const STANDARD_WALL_THICKNESS: f64 = 0.24;

/// The settings of `settings` for a new component of the tool `tool` that apply with the
/// others, in their order: left out are an empty value of a parameter that cannot be empty
/// and a parameter whose condition does not hold with the value `settings` give the other
/// parameter (e.g. a thickness beside an Assembly). A condition on a parameter `settings`
/// lack, and a key the list does not know, are kept for the kernel to decide when the
/// component is made. All settings for a tool without a parameter list.
pub fn applicable_settings(tool: &str, settings: &[ParameterSetting]) -> Vec<ParameterSetting> {
    let Some(list) = parameter_list(tool) else {
        return settings.to_vec();
    };
    settings
        .iter()
        .filter(|setting| {
            let Some(parameter) = list.iter().find(|parameter| parameter.key == setting.key) else {
                return true;
            };
            if setting.value.is_none() && !parameter.optional {
                return false;
            }
            parameter.condition.as_ref().is_none_or(|condition| {
                settings
                    .iter()
                    .find(|other| other.key == condition.key)
                    .is_none_or(|other| condition.holds(other.value.as_ref()))
            })
        })
        .cloned()
        .collect()
}

/// Key of the wall's choice between direct thickness and Assembly. It is no field of the
/// record: a wall with `parameters.assemblyRef` has `assembly`, every other `thickness`.
const STRUCTURE: &str = "structure";

/// The keys that together give where the reference line lies.
const REFERENCE_LINE: [&str; 3] = ["referenceSide", "referenceLayerBoundary", "referenceOffset"];

/// Key of the offset of the wall's underside from its Base Storey, `parameters.baseOffset`.
const BASE_OFFSET: &str = "baseOffset";

/// Key of the wall's Top Storey Reference. It lives in `references`, not `parameters`.
const TOP_STOREY: &str = "topStorey";

/// Key of the offset of the wall's top from its Top Storey, `parameters.topOffset`.
const TOP_OFFSET: &str = "topOffset";

/// Key of the pen of the wall's contour, `parameters.cutContourPen`: pen 1 without one.
const CUT_CONTOUR_PEN: &str = "cutContourPen";

/// Key of the Line Type of the wall's contour, `parameters.cutContourLineTypeRef`: solid
/// without one.
const CUT_CONTOUR_LINE_TYPE_REF: &str = "cutContourLineTypeRef";

/// Key of the pen of every boundary between two layers of the wall, `parameters.boundaryPen`
/// (#180): those of its Assembly without one.
const BOUNDARY_PEN: &str = "boundaryPen";

/// Key of the wall's arc angle, which lives in `placement`, not in `parameters`: 0 for a
/// straight wall, also without the field, which a value of 0 removes.
const ARC_ANGLE: &str = "arcAngle";

/// The magnitude of an arc angle stays below a full circle (degrees).
const FULL_CIRCLE: f64 = 360.0;

/// The parameter list of the Main Node of the tool `tool`, by the type of its components,
/// e.g. `wall`; `None` for a tool without one.
pub fn parameter_list(tool: &str) -> Option<Vec<ParameterDefinition>> {
    kind_parameter_list(&ComponentKind::from_record_text(tool))
}

/// The parameter list of the 3D Objects of the kind `kind`; `None` for a kind without one.
fn kind_parameter_list(kind: &ComponentKind) -> Option<Vec<ParameterDefinition>> {
    match kind {
        ComponentKind::Wall => Some(wall_parameter_list()),
        _ => None,
    }
}

/// The parameters of the wall, in the order of the dialog, with the group „Oberflächen“
/// last.
fn wall_parameter_list() -> Vec<ParameterDefinition> {
    let mut list = wall_parameters();
    list.extend(side_surface_parameters());
    list
}

/// The parameters of the wall, in the order of the dialog.
fn wall_parameters() -> Vec<ParameterDefinition> {
    let positive = Some(ParameterBound {
        value: 0.0,
        inclusive: false,
    });
    let only_with_value = |key: &str, value: &str| {
        Some(ParameterCondition {
            key: key.to_string(),
            values: vec![Some(ParameterValue::Text(value.to_string()))],
            negated: false,
        })
    };
    // Without a Top Storey the wall has a height of its own, with one an offset at the top.
    let unbound = |negated| {
        Some(ParameterCondition {
            key: TOP_STOREY.to_string(),
            values: vec![None],
            negated,
        })
    };
    let only_with = |value: &str| only_with_value(STRUCTURE, value);
    let from_zero = Some(ParameterBound {
        value: 0.0,
        inclusive: true,
    });
    let parameter = |key: &str, label: &str, group, kind| ParameterDefinition {
        key: key.to_string(),
        label: label.to_string(),
        group,
        kind,
        optional: false,
        min: None,
        max: None,
        condition: None,
        use_with: None,
        grid: None,
    };
    vec![
        ParameterDefinition {
            min: positive,
            condition: unbound(false),
            ..parameter(
                "height",
                "Höhe",
                ParameterGroup::Geometry,
                ParameterKind::Length,
            )
        },
        parameter(
            "referenceSide",
            "Bezugsseite",
            ParameterGroup::Geometry,
            ParameterKind::Choice(vec![
                ParameterOption::new("left", "Links"),
                ParameterOption::new("center", "Mitte"),
                ParameterOption::new("right", "Rechts"),
                ParameterOption::new("layer", "Schicht"),
                ParameterOption::new("free", "Frei"),
            ]),
        ),
        ParameterDefinition {
            min: Some(ParameterBound {
                value: 1.0,
                inclusive: true,
            }),
            condition: only_with_value("referenceSide", "layer"),
            ..parameter(
                "referenceLayerBoundary",
                "Schichtgrenze",
                ParameterGroup::Geometry,
                ParameterKind::Integer,
            )
        },
        ParameterDefinition {
            min: from_zero,
            condition: only_with_value("referenceSide", "free"),
            ..parameter(
                "referenceOffset",
                "Abstand ab links",
                ParameterGroup::Geometry,
                ParameterKind::Length,
            )
        },
        ParameterDefinition {
            min: Some(ParameterBound {
                value: -FULL_CIRCLE,
                inclusive: false,
            }),
            max: Some(ParameterBound {
                value: FULL_CIRCLE,
                inclusive: false,
            }),
            ..parameter(
                ARC_ANGLE,
                "Bogenwinkel",
                ParameterGroup::Geometry,
                ParameterKind::Angle,
            )
        },
        ParameterDefinition {
            min: Some(ParameterBound {
                value: -90.0,
                inclusive: false,
            }),
            max: Some(ParameterBound {
                value: 90.0,
                inclusive: false,
            }),
            ..parameter(
                "inclination",
                "Neigung",
                ParameterGroup::Geometry,
                ParameterKind::Angle,
            )
        },
        parameter(
            BASE_OFFSET,
            "Versatz",
            ParameterGroup::Storeys,
            ParameterKind::Length,
        ),
        ParameterDefinition {
            optional: true,
            ..parameter(
                TOP_STOREY,
                "Oberes Geschoss",
                ParameterGroup::Storeys,
                ParameterKind::Storey,
            )
        },
        // None is 0, as in the record.
        ParameterDefinition {
            optional: true,
            condition: unbound(true),
            ..parameter(
                TOP_OFFSET,
                "Versatz oben",
                ParameterGroup::Storeys,
                ParameterKind::Length,
            )
        },
        parameter(
            STRUCTURE,
            "Dicke oder Aufbau",
            ParameterGroup::Structure,
            ParameterKind::Choice(vec![
                ParameterOption::new("thickness", "Dicke"),
                ParameterOption::new("assembly", "Aufbau"),
            ]),
        ),
        ParameterDefinition {
            min: positive,
            condition: only_with("thickness"),
            ..parameter(
                "thickness",
                "Dicke",
                ParameterGroup::Structure,
                ParameterKind::Length,
            )
        },
        ParameterDefinition {
            optional: true,
            condition: only_with("thickness"),
            ..parameter(
                "materialRef",
                "Baustoff",
                ParameterGroup::Structure,
                ParameterKind::CadAttribute(CadAttributeKind::BuildingMaterial),
            )
        },
        ParameterDefinition {
            condition: only_with("assembly"),
            use_with: Some("wall".to_string()),
            ..parameter(
                "assemblyRef",
                "Aufbau",
                ParameterGroup::Structure,
                ParameterKind::CadAttribute(CadAttributeKind::Assembly),
            )
        },
        parameter(
            "layerRef",
            "Layer",
            ParameterGroup::Display,
            ParameterKind::CadAttribute(CadAttributeKind::Layer),
        ),
        // #182: global without the field. Only with thickness: with an Assembly each layer has
        // its own (#195, correction of 23.10.2026).
        ParameterDefinition {
            condition: only_with("thickness"),
            ..parameter(
                HATCH_ORIENTATION,
                "Ausrichtung der Schnittschraffur",
                ParameterGroup::Display,
                ParameterKind::Choice(
                    HatchOrientation::ALL
                        .map(|orientation| {
                            ParameterOption::new(orientation.key(), orientation.label())
                        })
                        .to_vec(),
                ),
            )
        },
        // Pen and Line Type of the contour, also of the view lines (#178). None is pen 1
        // and solid, as in the record.
        ParameterDefinition {
            optional: true,
            min: Some(ParameterBound {
                value: 1.0,
                inclusive: true,
            }),
            max: Some(ParameterBound {
                value: 255.0,
                inclusive: true,
            }),
            ..parameter(
                CUT_CONTOUR_PEN,
                "Konturstift",
                ParameterGroup::Display,
                ParameterKind::Pen,
            )
        },
        ParameterDefinition {
            optional: true,
            ..parameter(
                CUT_CONTOUR_LINE_TYPE_REF,
                "Linientyp der Kontur",
                ParameterGroup::Display,
                ParameterKind::CadAttribute(CadAttributeKind::LineType),
            )
        },
        // Pen and Line Type of every boundary between two layers (#180). None takes those of
        // each layer of the Assembly.
        ParameterDefinition {
            optional: true,
            min: Some(ParameterBound {
                value: 1.0,
                inclusive: true,
            }),
            max: Some(ParameterBound {
                value: 255.0,
                inclusive: true,
            }),
            ..parameter(
                BOUNDARY_PEN,
                "Stift der Schichtlinien",
                ParameterGroup::Display,
                ParameterKind::Pen,
            )
        },
        ParameterDefinition {
            optional: true,
            ..parameter(
                "boundaryLineTypeRef",
                "Linientyp der Schichtlinien",
                ParameterGroup::Display,
                ParameterKind::CadAttribute(CadAttributeKind::LineType),
            )
        },
    ]
}

/// The values of the component `entity_id` for each parameter of its list, in its order;
/// `None` where the record has none. An ID that is no 3D Object, or whose component has no
/// parameter list or no readable record, is a [`ProjectKernelError::InvalidChange`].
pub fn object_parameters(
    snapshot: &ProjectSnapshot,
    entity_id: &str,
) -> Result<Vec<ParameterSetting>, ProjectKernelError> {
    let (list, json) = component(snapshot, entity_id)?;
    Ok(values_of(snapshot, &list, json))
}

/// The parameter list of the component `entity_id` and its record.
fn component<'s>(
    snapshot: &'s ProjectSnapshot,
    entity_id: &str,
) -> Result<(Vec<ParameterDefinition>, &'s Value), ProjectKernelError> {
    let object = snapshot.first_object(entity_id).ok_or_else(|| {
        ProjectKernelError::invalid_change(format!("{entity_id} is no 3D Object of the project"))
    })?;
    let list = kind_parameter_list(object.kind()).ok_or_else(|| {
        ProjectKernelError::invalid_change(format!("{entity_id} has no parameter list"))
    })?;
    let json = snapshot
        .record(object.record_path())
        .and_then(|record| record.json())
        .ok_or_else(|| {
            ProjectKernelError::invalid_change(format!("{entity_id} has no readable record"))
        })?;
    Ok((list, json))
}

fn values_of(
    snapshot: &ProjectSnapshot,
    list: &[ParameterDefinition],
    json: &Value,
) -> Vec<ParameterSetting> {
    list.iter()
        .map(|parameter| ParameterSetting {
            key: parameter.key.clone(),
            value: value_of(snapshot, &parameter.key, json),
        })
        .collect()
}

/// The value of the wall parameter `key` in the record `json`. A missing `baseOffset` is 0,
/// and so is a missing `topOffset` of a wall with Top Storey; the height of such a wall is
/// the one resolved from its Top Storey. A missing `cutContourPen` is pen 1. A side's
/// Surface stands in `parameters.sideSurfaces`; „Seiten einzeln“ is on while one does (#196).
fn value_of(snapshot: &ProjectSnapshot, key: &str, json: &Value) -> Option<ParameterValue> {
    let parameters = json.get("parameters");
    let field = |key: &str| parameters.and_then(|parameters| parameters.get(key));
    let top_storey = wall_top_storey(json);
    let value = match key {
        "height" if top_storey.is_some() => {
            return resolved_wall_height(snapshot, json).map(ParameterValue::Number);
        }
        BASE_OFFSET | TOP_OFFSET
            if field(key).is_none() && (key == BASE_OFFSET || top_storey.is_some()) =>
        {
            return Some(ParameterValue::Number(0.0));
        }
        TOP_STOREY => {
            return top_storey.map(|storey| ParameterValue::Text(storey.to_string()));
        }
        STRUCTURE => {
            let structure = if field("assemblyRef").is_some() {
                "assembly"
            } else {
                "thickness"
            };
            return Some(ParameterValue::Text(structure.to_string()));
        }
        "referenceSide" if field(key).is_none() => {
            return Some(ParameterValue::Text(
                ReferenceSide::Center.key().to_string(),
            ));
        }
        "inclination" if field(key).is_none() => return Some(ParameterValue::Number(0.0)),
        CUT_CONTOUR_PEN if field(key).is_none() => {
            return Some(ParameterValue::Number(f64::from(DEFAULT_CUT_CONTOUR_PEN)));
        }
        "layerRef" => json.get(key),
        // At a wall with Assembly a field counts for nothing, its layers have their own (#195):
        // the standard, ready for a switch to thickness.
        HATCH_ORIENTATION if field(key).is_none() || field("assemblyRef").is_some() => {
            return Some(ParameterValue::Text(
                HatchOrientation::Global.key().to_string(),
            ));
        }
        _ if side_of_key(key).is_some() => side_surface_field(json, key),
        SEPARATE_SIDES => return Some(ParameterValue::Switch(separate_sides(json))),
        ARC_ANGLE => {
            return match json.pointer("/placement/arcAngle") {
                None => Some(ParameterValue::Number(0.0)),
                Some(value) => value.as_f64().map(ParameterValue::Number),
            };
        }
        _ => field(key),
    }?;
    match value {
        Value::Number(number) => number.as_f64().map(ParameterValue::Number),
        Value::String(text) => Some(ParameterValue::Text(text.clone())),
        Value::Bool(switch) => Some(ParameterValue::Switch(*switch)),
        _ => None,
    }
}

/// „Einstellungen ändern“: the records of the components `entity_ids` with the parameters
/// of `settings` set and every other field as it was. A new Reference Side, layer boundary
/// or free offset keeps the body where it is, its axis moves across to the new reference
/// line, as with „Bezugsseite umschalten“, and its L corners and T joints follow the new
/// reference line (see `reference_side_switch.rs`); the boundary or offset of another Reference Side is removed. `layer` without a
/// boundary and `free` without an offset are an invalid change; a boundary or offset outside
/// the wall is written with the axis where it was, and validation blocks it. A thickness, or
/// `structure` `thickness`, removes the Assembly; an Assembly, or `structure` `assembly`,
/// removes thickness and Building Material.
pub(crate) fn change_object_parameters(
    snapshot: &ProjectSnapshot,
    entity_ids: &[String],
    settings: &[ParameterSetting],
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    if entity_ids.is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "changing the settings needs at least one component".to_string(),
        ));
    }
    for id in entity_ids {
        let (list, _) = component(snapshot, id)?;
        for setting in settings {
            check_setting(&list, setting, "a wall")?;
        }
    }

    let mut edits = RecordEdits::new(snapshot);
    if settings
        .iter()
        .any(|setting| REFERENCE_LINE.contains(&setting.key.as_str()))
    {
        move_reference_lines(snapshot, &mut edits, entity_ids, |wall| {
            let (_, json) = component(snapshot, wall.entity_id())?;
            reference_line_after(snapshot, json, settings)
        })?;
    }
    for id in entity_ids {
        let (list, before) = component(snapshot, id)?;
        let height = resolved_wall_height(snapshot, before);
        let json = edits
            .object_mut(id)
            .expect("a component with a readable record can be edited");
        for setting in settings {
            write(json, setting, height);
        }
        let values = values_of(snapshot, &list, json);
        // Emptying a field never conflicts, e.g. the last side of a wall, which turns
        // „Seiten einzeln“ off (#196).
        for setting in settings.iter().filter(|setting| setting.value.is_some()) {
            check_condition(&list, &values, id, &setting.key)?;
        }
    }
    let mut records = edits.into_changed_records();
    records.retain(|record| record.before() != record.after());
    Ok(records)
}

/// „Wand anlegen“: writes `settings` into `json`, the record of the new wall `id`, in their
/// order. The drawn axis is the reference line of the new wall, so the Reference Side, its
/// layer boundary and its offset are written as they are, `center` without a side. A
/// `baseOffset` raises the axis above the Base Storey. Each setting must be one of the wall's
/// list with a value of its kind and apply with the values written, otherwise it is an
/// invalid change.
pub(crate) fn write_new_wall(
    snapshot: &ProjectSnapshot,
    json: &mut Value,
    id: &str,
    settings: &[ParameterSetting],
) -> Result<(), ProjectKernelError> {
    let list = wall_parameter_list();
    for setting in settings {
        check_setting(&list, setting, "a wall")?;
    }
    // #210: what the settings leave out of material, contour pen and contour Line Type is the
    // standard value of the kernel; a Building Material only beside a direct thickness.
    let assembly = settings.iter().any(|setting| {
        setting.key == STRUCTURE
            && setting.value == Some(ParameterValue::Text("assembly".to_string()))
            || setting.key == "assemblyRef" && setting.value.is_some()
    });
    let defaults = tool_standard_values(snapshot, "wall")
        .unwrap_or_default()
        .into_iter()
        .filter(|standard| {
            ["materialRef", CUT_CONTOUR_PEN, CUT_CONTOUR_LINE_TYPE_REF]
                .contains(&standard.key.as_str())
                && standard.value.is_some()
                && !(assembly && standard.key == "materialRef")
                && !settings.iter().any(|setting| setting.key == standard.key)
        });
    let settings = &settings.iter().cloned().chain(defaults).collect::<Vec<_>>();
    for setting in settings {
        if REFERENCE_LINE.contains(&setting.key.as_str()) {
            let value = setting
                .value
                .as_ref()
                .map(|value| json_value(value, &ParameterKind::Number));
            if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) {
                put(parameters, &setting.key, value);
            }
        } else {
            write(json, setting, None);
        }
    }
    if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut)
        && !parameters.contains_key("referenceSide")
    {
        parameters.insert(
            "referenceSide".to_string(),
            Value::String(ReferenceSide::Center.key().to_string()),
        );
    }
    let values = values_of(snapshot, &list, json);
    for setting in settings {
        check_condition(&list, &values, id, &setting.key)?;
    }
    Ok(())
}

/// The Reference Side of the wall `json` after `settings`, with the distance of its axis from
/// the left face by the layers after `settings`; `None` for that distance if the boundary or
/// offset lies outside the wall. `layer` without a boundary and `free` without an offset
/// are an invalid change.
fn reference_line_after(
    snapshot: &ProjectSnapshot,
    json: &Value,
    settings: &[ParameterSetting],
) -> Result<(ReferenceSide, Option<f64>), ProjectKernelError> {
    let mut after = json.clone();
    for setting in settings {
        write(&mut after, setting, None);
    }
    let value = |key: &str| match settings.iter().find(|setting| setting.key == key) {
        Some(setting) => setting.value.clone(),
        None => value_of(snapshot, key, json),
    };
    let side = match value("referenceSide") {
        Some(ParameterValue::Text(side)) => side,
        _ => ReferenceSide::Center.key().to_string(),
    };
    let number = |key: &str| match value(key) {
        Some(ParameterValue::Number(number)) => Some(number),
        _ => None,
    };
    let side = reference_side(
        &side,
        number("referenceLayerBoundary"),
        number("referenceOffset"),
    )
    .ok_or_else(|| {
        let needed = if side == "layer" {
            "referenceSide layer needs a referenceLayerBoundary from 1"
        } else {
            "referenceSide free needs a referenceOffset"
        };
        ProjectKernelError::invalid_change(needed.to_string())
    })?;
    let offset = wall_layers(snapshot, &after).and_then(|layers| {
        side.offset_from_left_face(&layers.iter().map(WallLayer::thickness).collect::<Vec<_>>())
    });
    Ok((side, offset))
}

/// Whether `setting` names a parameter of `list`, the list of `owner` (e.g. „a wall“), with
/// a value of its kind.
pub(crate) fn check_setting(
    list: &[ParameterDefinition],
    setting: &ParameterSetting,
    owner: &str,
) -> Result<(), ProjectKernelError> {
    let key = &setting.key;
    let Some(parameter) = list.iter().find(|parameter| &parameter.key == key) else {
        return Err(ProjectKernelError::invalid_change(format!(
            "{key} is no parameter of {owner}"
        )));
    };
    let Some(value) = &setting.value else {
        return if parameter.optional {
            Ok(())
        } else {
            Err(ProjectKernelError::invalid_change(format!(
                "{key} cannot be empty"
            )))
        };
    };
    let fits = match (&parameter.kind, value) {
        (
            ParameterKind::Length | ParameterKind::Angle | ParameterKind::Number,
            ParameterValue::Number(_),
        ) => true,
        (ParameterKind::Integer | ParameterKind::Pen, ParameterValue::Number(number)) => {
            number.fract() == 0.0
        }
        (ParameterKind::Choice(options), ParameterValue::Text(text)) => {
            if !options.iter().any(|option| &option.value == text) {
                let values = options
                    .iter()
                    .map(|option| option.value.as_str())
                    .collect::<Vec<_>>();
                return Err(ProjectKernelError::invalid_change(format!(
                    "{key} takes one of {}",
                    values.join(", ")
                )));
            }
            true
        }
        (
            ParameterKind::CadAttribute(_)
            | ParameterKind::Storey
            | ParameterKind::Text
            | ParameterKind::Color,
            ParameterValue::Text(_),
        ) => true,
        (ParameterKind::Switch, ParameterValue::Switch(_)) => true,
        (ParameterKind::CriterionValue, ParameterValue::Number(_) | ParameterValue::Text(_)) => {
            true
        }
        (ParameterKind::Table(columns), ParameterValue::Rows(rows)) => {
            let owner = format!("{key} of {owner}");
            for row in rows {
                for cell in row {
                    if cell.key != ROW {
                        check_setting(columns, cell, &owner)?;
                    } else if row_position(cell).is_none() {
                        return Err(ProjectKernelError::invalid_change(format!(
                            "{ROW} of {owner} takes the position of a row, a whole number from 0"
                        )));
                    }
                }
            }
            true
        }
        _ => false,
    };
    if fits {
        Ok(())
    } else {
        let expected = match parameter.kind {
            ParameterKind::Length
            | ParameterKind::Angle
            | ParameterKind::Number
            | ParameterKind::Integer => "a number",
            ParameterKind::Pen => "a pen number",
            ParameterKind::Switch => "on or off",
            ParameterKind::Table(_) => "a list of rows",
            ParameterKind::CriterionValue => "a number or a text",
            _ => "a text",
        };
        Err(ProjectKernelError::invalid_change(format!(
            "{key} takes {expected}"
        )))
    }
}

/// `value` as JSON, for a parameter of `kind`: a whole number without decimals, the rows of
/// a table as objects with the fields of their columns in the order of the columns, a
/// column without value left out (see [`json_rows`]).
pub(crate) fn json_value(value: &ParameterValue, kind: &ParameterKind) -> Value {
    match value {
        // `check_setting` made sure a whole number is one.
        ParameterValue::Number(number)
            if matches!(kind, ParameterKind::Integer | ParameterKind::Pen) =>
        {
            Value::from(*number as i64)
        }
        ParameterValue::Number(number) => json_number(*number),
        ParameterValue::Text(text) => Value::String(text.clone()),
        ParameterValue::Switch(switch) => Value::Bool(*switch),
        ParameterValue::Rows(rows) => {
            let columns = match kind {
                ParameterKind::Table(columns) => columns.as_slice(),
                _ => &[],
            };
            json_rows(rows, columns, None)
        }
    }
}

/// `rows` of a table with `columns` as JSON, the rows `before` of the field replaced: each
/// row an object with the fields of its cells, a cell without value removing its field. A
/// row with the cell [`ROW`] starts from that row of `before` and so keeps its fields that
/// are no column, each in its place; a row without it, or naming no row of `before`, has
/// the fields of its cells only, in their order.
pub(crate) fn json_rows(
    rows: &[Vec<ParameterSetting>],
    columns: &[ParameterDefinition],
    before: Option<&Value>,
) -> Value {
    Value::Array(
        rows.iter()
            .map(|row| {
                let mut object = row
                    .iter()
                    .find(|cell| cell.key == ROW)
                    .and_then(row_position)
                    .and_then(|position| before?.get(position)?.as_object().cloned())
                    .unwrap_or_default();
                for cell in row.iter().filter(|cell| cell.key != ROW) {
                    let Some(value) = &cell.value else {
                        object.shift_remove(&cell.key);
                        continue;
                    };
                    let kind = columns
                        .iter()
                        .find(|column| column.key == cell.key)
                        .map_or(&ParameterKind::Number, |column| &column.kind);
                    object.insert(cell.key.clone(), json_value(value, kind));
                }
                Value::Object(object)
            })
            .collect(),
    )
}

/// The position of a row that the cell [`ROW`] names; `None` for no whole number from 0.
fn row_position(cell: &ParameterSetting) -> Option<usize> {
    match cell.value {
        Some(ParameterValue::Number(number)) if number >= 0.0 && number.fract() == 0.0 => {
            Some(number as usize)
        }
        _ => None,
    }
}

/// Writes `setting` into the record `json`, a wall's whose height before the change was
/// `height`. The Reference Side is written with its axis, by [`move_reference_lines`]. A
/// new `baseOffset` moves the z of the axis by its difference to the old one. A Top Storey
/// removes the height and adds a `topOffset` of 0 where there is none; none removes the
/// `topOffset` and gives a wall without height the one it had. The Surface of a side
/// (`sideSurfaces.<side>`) goes into the object `parameters.sideSurfaces`, in the order of
/// the sides (see `side_surfaces.rs`).
fn write(json: &mut Value, setting: &ParameterSetting, height: Option<f64>) {
    let key = setting.key.as_str();
    if REFERENCE_LINE.contains(&key) {
        return;
    }
    if key == BASE_OFFSET {
        if let (Some(ParameterValue::Number(offset)), Some(before)) =
            (&setting.value, wall_base_offset(json))
        {
            move_axis_up(json, offset - before);
        }
    }
    // A pen without decimals.
    let kind = match key {
        CUT_CONTOUR_PEN | BOUNDARY_PEN => ParameterKind::Pen,
        _ => ParameterKind::Number,
    };
    let value = setting.value.as_ref().map(|value| json_value(value, &kind));
    let Some(object) = json.as_object_mut() else {
        return;
    };
    if key == "layerRef" {
        put(object, key, value);
        return;
    }
    if let Some(side) = side_of_key(key) {
        if let Some(parameters) = object.get_mut("parameters").and_then(Value::as_object_mut) {
            write_side_surface(parameters, side, value);
        }
        return;
    }
    if key == SEPARATE_SIDES {
        if let (Some(parameters), Some(ParameterValue::Switch(separate))) = (
            object.get_mut("parameters").and_then(Value::as_object_mut),
            &setting.value,
        ) {
            write_separate_sides(parameters, *separate);
        }
        return;
    }
    if key == TOP_STOREY {
        let bound = value.is_some();
        if let Some(references) = object.get_mut("references").and_then(Value::as_object_mut) {
            put(references, key, value);
        }
        let Some(parameters) = object.get_mut("parameters").and_then(Value::as_object_mut) else {
            return;
        };
        if bound {
            parameters.shift_remove("height");
            if !parameters.contains_key(TOP_OFFSET) {
                parameters.insert(TOP_OFFSET.to_string(), Value::from(0.0));
            }
        } else {
            parameters.shift_remove(TOP_OFFSET);
            if let (false, Some(height)) = (parameters.contains_key("height"), height) {
                parameters.insert("height".to_string(), json_number(height));
            }
        }
        return;
    }
    // 0 is a straight or upright wall, like a missing field: the field goes.
    let zero = setting
        .value
        .as_ref()
        .is_none_or(|value| *value == ParameterValue::Number(0.0));
    if key == ARC_ANGLE {
        if let Some(placement) = object.get_mut("placement").and_then(Value::as_object_mut) {
            put(placement, key, value.filter(|_| !zero));
        }
        return;
    }
    let value = value.filter(|_| !(key == "inclination" && zero));
    // Global is the standard, like a missing field: the field goes (#182).
    let value = value.filter(|value| {
        !(key == HATCH_ORIENTATION && value.as_str() == Some(HatchOrientation::Global.key()))
    });
    let Some(parameters) = object.get_mut("parameters").and_then(Value::as_object_mut) else {
        return;
    };
    let structure = match key {
        STRUCTURE => match &setting.value {
            Some(ParameterValue::Text(structure)) => structure.as_str(),
            _ => return,
        },
        "thickness" => "thickness",
        "assemblyRef" => "assembly",
        _ => "",
    };
    match structure {
        "thickness" => {
            parameters.shift_remove("assemblyRef");
        }
        "assembly" => {
            parameters.shift_remove("thickness");
            parameters.shift_remove("materialRef");
            // The layers of the Assembly have their own (#195).
            parameters.shift_remove(HATCH_ORIENTATION);
        }
        _ => {}
    }
    if key != STRUCTURE {
        put(parameters, key, value);
    }
}

/// Moves every point of the axis of the wall `json` up by `difference`, rounded to 1e-9 m.
fn move_axis_up(json: &mut Value, difference: f64) {
    let Some(axis) = json
        .get_mut("placement")
        .and_then(|placement| placement.get_mut("axis"))
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for z in axis.iter_mut().filter_map(|point| point.get_mut(2)) {
        if let Some(before) = z.as_f64() {
            *z = json_number(round_coordinate(before + difference));
        }
    }
}

/// Sets `key` of `object` to `value` in its place, or at the end; `None` removes it.
fn put(object: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    match value {
        Some(value) => {
            object.insert(key.to_string(), value);
        }
        None => {
            object.shift_remove(key);
        }
    }
}

/// Whether the parameter `key` applies to the component `id` with the `values` after the
/// change; an invalid change if not.
fn check_condition(
    list: &[ParameterDefinition],
    values: &[ParameterSetting],
    id: &str,
    key: &str,
) -> Result<(), ProjectKernelError> {
    let Some(condition) = list
        .iter()
        .find(|parameter| parameter.key == key)
        .and_then(|parameter| parameter.condition.as_ref())
    else {
        return Ok(());
    };
    let value = values
        .iter()
        .find(|setting| setting.key == condition.key)
        .and_then(|setting| setting.value.clone());
    if condition.holds(value.as_ref()) {
        return Ok(());
    }
    let shown = match value {
        Some(ParameterValue::Text(text)) => text.clone(),
        Some(ParameterValue::Number(number)) => number.to_string(),
        Some(ParameterValue::Switch(switch)) => switch.to_string(),
        Some(ParameterValue::Rows(rows)) => format!("{} rows", rows.len()),
        None => "none".to_string(),
    };
    Err(ProjectKernelError::invalid_change(format!(
        "{key} does not apply to {id} with {} {shown}",
        condition.key
    )))
}
