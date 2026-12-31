//! The settings of components: the parameter list of a tool, the values of the
//! selected components and „Einstellungen ändern“. The Project Kernel describes the
//! parameters and decides what is valid; the orchestrator adds the project's CAD Attributes
//! and Storeys as options of the fields that reference them, merges the values of several
//! components, and applies the change on the path of `changes.rs`.

use project_kernel::{ProjectChange, ProjectSnapshot};
use serde::{Deserialize, Serialize};

use crate::changes::ChangeResult;
use crate::projects::kernel_error;
use crate::tool_presets::new_parameters;
use crate::{Orchestrator, OrchestratorError};

/// One entry of a parameter list, from which the UI builds its field.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ParameterDefinition {
    /// Name of the value, as in the record, e.g. `thickness`.
    pub key: String,
    /// Label of the field, e.g. „Dicke“.
    pub label: String,
    /// The group the field is shown in.
    pub group: ParameterGroup,
    /// What the parameter holds, and so which field it gets.
    pub kind: ParameterKind,
    /// For [`ParameterKind::CadAttribute`], the kind of CAD Attribute it references.
    pub attribute_kind: Option<CadAttributeKind>,
    /// What can be chosen: the options of a choice, the entries of the CAD Attribute kind
    /// (ID and name) or the Storeys of the project; none for the other kinds.
    pub options: Vec<ParameterOption>,
    /// Whether the parameter may have no value, e.g. a wall without Building Material.
    pub optional: bool,
    /// Lower bound of a number.
    pub min: Option<ParameterBound>,
    /// Upper bound of a number.
    pub max: Option<ParameterBound>,
    /// When the field applies; always without one.
    pub condition: Option<ParameterCondition>,
    /// For [`ParameterKind::Table`], the columns of a row; none for the other kinds.
    pub columns: Vec<ParameterDefinition>,
    /// For a table with fixed rows shown as a grid, e.g. the 255 pens of a Pen Set (#185):
    /// the columns its fields show; `null` for a table whose rows are added, removed and
    /// moved, and for the other kinds. Optional in TypeScript, so that a definition without
    /// it is no grid.
    #[specta(optional)]
    pub grid: Option<TableGrid>,
    /// For a column of a table whose rows are added, removed and moved: whether its field
    /// stands below the table, for the row chosen there, instead of in the row (#275), e.g.
    /// the pens and Line Types of the lines of a layer. Optional in TypeScript, so that a
    /// definition without it is no detail.
    #[specta(optional)]
    pub detail: bool,
    /// For a table with detail columns: the name of a row, e.g. „Schicht“; `null` for
    /// „Zeile“. Optional in TypeScript.
    #[specta(optional)]
    pub row_label: Option<String>,
    /// Whether the value is computed from others and never stored, e.g. the frame size of a
    /// window (#333): the dialog shows it without letting it be changed. Optional in
    /// TypeScript, so that a definition without it can be changed.
    #[specta(optional)]
    pub read_only: bool,
}

/// A table with fixed rows, shown as a grid of fields, one per row: no row is added,
/// removed or moved. Each field shows the value of its row's column `label`, which does not
/// change either, on the colour of its column `color`, with its column `title` as the
/// title; beside the grid stand the fields of the other columns of the row chosen in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TableGrid {
    /// Key of the column that names a row, e.g. `number`.
    pub label: String,
    /// Key of the column with the colour of a row, e.g. `color`.
    pub color: String,
    /// Key of the column with the title of a row, e.g. `description`.
    pub title: String,
}

/// The group a parameter is shown in: „Geometrie“, „Geschosse“, „Aufbau“, „Darstellung“,
/// for the Project Settings „Projektinfo“, „Einheiten“, „Höhenbezug“, „Allgemein“ for
/// a CAD Attribute entry, and „Oberflächen“ for the Surface of each side of a wall; of a
/// window or door (#331) „Lage“, „Höhe“, „Maße“, „Rahmen“, „Teilung“, „Verglasung“,
/// „Fensterbank“, „Laibung“, „Türblatt“, „Zarge“ and „Aufschlag“, and since M5.1 „Form“ and
/// „Eckfenster“; of a stair (#603) „Steigung“, „Konstruktion“, „Stufen“, „Podest“ and
/// „Handlauf“.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ParameterGroup {
    Geometry,
    Storeys,
    Structure,
    Display,
    ProjectInfo,
    Units,
    Elevation,
    General,
    Surfaces,
    Slope,
    Placement,
    Height,
    Dimensions,
    Frame,
    Division,
    Glazing,
    Sill,
    Reveal,
    Leaf,
    DoorFrame,
    Swing,
    Shape,
    Corner,
    Rise,
    Construction,
    Steps,
    Landing,
    Handrail,
}

/// What a parameter holds: a length in metres, an angle in degrees, a number, a whole
/// number, one of its options, the ID of a CAD Attribute entry, the ID of a Storey, on
/// and off, a free text, a colour `#rrggbb`, a table of rows with a value per column,
/// the value of a criterion of a Criteria Set (a number or a text, by its field; none for
/// no entry), or the number of a pen from 1 to 255 (#186), which the UI shows with the
/// colour and width of the pen. The last four are no fields of a list but the fields of a
/// record a changed parameter of the Working Changes and the merge can be (#375): the axis
/// `[[x, y, z], …]` and the outline `[{ point, bulge }, …]` in metres, the connections of
/// one end of a wall `[{ wallRef, end }, …]` and all of them by end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ParameterKind {
    Length,
    Angle,
    Number,
    Integer,
    Choice,
    CadAttribute,
    Storey,
    Switch,
    Text,
    Color,
    Table,
    CriterionValue,
    Pen,
    Axis,
    Outline,
    Connection,
    Connections,
}

/// Kind of a CAD Attribute, one per file under `cad/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum CadAttributeKind {
    Layer,
    PenSet,
    HatchPattern,
    Surface,
    BuildingMaterial,
    Assembly,
    /// How a line is drawn, in `cad/line-types.json`: `solid` or `dashed` with dashes and
    /// gaps, bound to paper or to the model.
    LineType,
    /// Saved criteria of *Suchen & Auswählen*, in `cad/criteria.json`: a name and the
    /// parameter `criteria`, a table of field, operator and value per criterion.
    CriteriaSet,
    /// Saved states of the Layers, in `cad/layer-combinations.json` (#176): a name and the
    /// parameter `layers`, a table of Layer, visible, locked, wireframe and intersection
    /// group per Layer.
    LayerCombination,
    /// Fenstertyp, in `cad/window-types.json` (#344): a code (Kürzel, e.g. `F01`), a name
    /// and the values of a window without position, size, side and height, which the
    /// windows naming it in `typeRef` take where they have none of their own.
    WindowType,
    /// Türtyp, in `cad/door-types.json` (#344), like the Window Type for doors.
    DoorType,
    /// Umbau-Filter, in `cad/renovation-filters.json` (#586): a name and for each
    /// Renovation Status whether its components are shown, e.g. `existing.visible`.
    RenovationFilter,
    /// Modellansichtsoptionen, in `cad/model-view-options.json` (#588): a name, whether the
    /// floor plan hatches (`hatches`) and whether an Assembly shows all layers or its core
    /// only (`assemblies`: `full`, `core`), and how it draws windows, doors and
    /// stairs (`window.display`, `door.display`, `stair.display`: `detailed`, `simplified`, #589).
    ModelViewOptions,
    /// Override-Regel, in `cad/override-rules.json` (#590): a name, a Criteria Set
    /// (`criteriaSetRef`) and how the floor plan draws what it hits: `visibility` (`visible`,
    /// `hidden`), `pen`, `color`, `fill` and `lineTypeRef`, each optional.
    OverrideRule,
}

/// Something to choose: the value stored and its label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ParameterOption {
    pub value: String,
    pub label: String,
}

/// A lower or upper bound of a number.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ParameterBound {
    pub value: f64,
    /// Whether the bound itself is allowed.
    pub inclusive: bool,
}

/// When a field applies: while the parameter `key` has one of `values` (`null` for none),
/// or with `negated` while it has none of them.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ParameterCondition {
    pub key: String,
    pub values: Vec<Option<ParameterValue>>,
    pub negated: bool,
}

/// The value of a parameter: a number (lengths in metres, angles in degrees), a text
/// (choices, IDs and colours), a switch, or the rows of a table, each with a setting per
/// column.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(untagged)]
pub enum ParameterValue {
    Number(f64),
    Text(String),
    Switch(bool),
    Rows(Vec<Vec<ParameterSetting>>),
}

/// A parameter to set, with its new value; `null` for none, e.g. no Building Material.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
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

impl From<ParameterSetting> for project_kernel::ParameterSetting {
    fn from(setting: ParameterSetting) -> Self {
        Self {
            key: setting.key,
            value: setting.value.map(Into::into),
        }
    }
}

impl From<project_kernel::ParameterSetting> for ParameterSetting {
    fn from(setting: project_kernel::ParameterSetting) -> Self {
        Self {
            key: setting.key,
            value: setting.value.map(Into::into),
        }
    }
}

/// The value of a parameter across the components asked for.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ObjectParameter {
    pub key: String,
    /// The value all of them have; `null` if they have none, or if it is varied.
    pub value: Option<ParameterValue>,
    /// Whether the components have different values („verschieden“).
    pub varied: bool,
    /// For a value of the type of a window or door with a type (#345): whether it comes from
    /// the type or is overridden, of several components overridden if one of them overrides
    /// it; left out for every other value. Optional in TypeScript.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub origin: Option<ValueOrigin>,
}

/// Where a value of a window or door with a type comes from (#345, ADR 0015): its type, or
/// its own file, which overrides the type („überschrieben“).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ValueOrigin {
    Type,
    Override,
}

impl From<project_kernel::ValueOrigin> for ValueOrigin {
    fn from(origin: project_kernel::ValueOrigin) -> Self {
        match origin {
            project_kernel::ValueOrigin::Type => Self::Type,
            project_kernel::ValueOrigin::Override => Self::Override,
        }
    }
}

impl Orchestrator {
    /// The parameter list of the tool `tool` (by the type of its
    /// components, e.g. `wall`), with the CAD Attributes and Storeys of the open project as
    /// the options of the fields that reference them. An error without an open project or
    /// for a tool without a list.
    pub fn parameter_list(
        &self,
        tool: &str,
    ) -> Result<Vec<ParameterDefinition>, OrchestratorError> {
        parameter_list_of(&self.current_project()?.snapshot, tool)
    }

    /// The parameter list of the component `entity_id` of the open project, with the options of
    /// [`Orchestrator::parameter_list`]: that of its kind, of a promoted detail (`part`, #643)
    /// only the parameters of that detail. An error without an open project, for an ID that is
    /// no 3D Object or a component without parameter list, with the kernel's text.
    pub fn object_parameter_list(
        &self,
        entity_id: &str,
    ) -> Result<Vec<ParameterDefinition>, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let list = project_kernel::object_parameter_list(snapshot, entity_id)
            .map_err(|error| kernel_error(snapshot.root(), error))?;
        Ok(list
            .into_iter()
            .map(|parameter| definition(snapshot, parameter))
            .collect())
    }

    /// The values of the components `entity_ids` of the open project, per parameter of
    /// their parameter list: the value they all have, or „verschieden“ (`varied`) where
    /// they differ. No ID gives none. An error without an open project, for an ID that is
    /// no 3D Object or a component without parameter list, with the kernel's text.
    pub fn object_parameters(
        &self,
        entity_ids: &[String],
    ) -> Result<Vec<ObjectParameter>, OrchestratorError> {
        object_parameters_of(&self.current_project()?.snapshot, entity_ids)
    }

    /// „Einstellungen ändern“: gives the components `entity_ids` of the open project the
    /// values of `settings` and nothing else, through „Änderung anwenden“ of the Project
    /// Kernel. A new Reference Side keeps the body where it is. An accepted change is one
    /// Undo Step „Einstellungen ändern“; only the changed walls go to the engine again.
    ///
    /// A change the kernel blocks (e.g. a thickness of zero, a Layer that does not exist)
    /// is a result with [`crate::ChangeStatus::Blocked`] („Die Einstellungen wurden nicht
    /// geändert: …“). An error means there is no open project, the kernel refuses the
    /// change as invalid (no ID, an unknown one, an unknown key, a value of the wrong kind,
    /// a field whose condition does not hold), or it could not read or write the project
    /// folder.
    pub fn change_object_parameters(
        &mut self,
        entity_ids: &[String],
        settings: &[ParameterSetting],
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::ChangeObjectParameters {
            entity_ids: entity_ids.to_vec(),
            settings: settings.iter().cloned().map(Into::into).collect(),
        };
        self.apply(&change)
    }

    /// „Spritze“: gives the component `entity_id` of the open project the
    /// Werkzeug-Voreinstellungen of its tool (see [`Orchestrator::tool_presets`]), without its
    /// place and geometry: of a wall its axis, its arc angle and its Storeys with their
    /// offsets stay, of a slab its outline, its Base Storey and the offset from it (#305), of a
    /// stair its Walking Line and its Storeys with their offsets (#604), of a window or door its
    /// place in the wall. A field of the presets that does not apply to the
    /// component as it then is (e.g. the height of a wall with a Top Storey, a thickness beside
    /// an Assembly) is left out, and a reference the project lacks falls back as for a new
    /// component of its kind, with [`ChangeResult::notice`] saying which. Only the fields whose
    /// value differs from the component's go to the kernel, so an unchanged Reference Side moves
    /// no axis; a new one keeps the body where it is, as with „Einstellungen ändern“, whose
    /// rules apply otherwise. An accepted change is one Undo Step „Spritze“; a component that
    /// already has the presets is none.
    ///
    /// A change the kernel blocks is a result with [`crate::ChangeStatus::Blocked`] („Die
    /// Voreinstellung wurde nicht übertragen: …“). An error means there is no open project,
    /// `entity_id` names no component of it, its kind has no tool and so no presets
    /// ([`OrchestratorError::NoParameterList`], e.g. a Freeform, #551), or the project folder
    /// could not be read or written; nothing was changed.
    pub fn spray_tool_presets(
        &mut self,
        entity_id: &str,
    ) -> Result<ChangeResult, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let recorded = project_kernel::object_parameters(snapshot, entity_id)
            .map_err(|error| kernel_error(snapshot.root(), error))?;
        let kind = snapshot
            .first_object(entity_id)
            .expect("a component with parameters is in the project")
            .kind();
        // The tool of a kind has its text; a kind without a tool has no presets.
        let tool = kind.record_text();
        let presets = self.tool_presets(tool)?;
        let list = project_kernel::parameter_list(tool).expect("the tool has a parameter list");
        // Neither the arc nor the Storeys and the offsets from them, which give the place.
        let transferred = |key: &str| {
            list.iter().any(|parameter| {
                parameter.key == key
                    && parameter.key != "arcAngle"
                    && parameter.group != project_kernel::ParameterGroup::Storeys
            })
        };
        let presets: Vec<ParameterSetting> = presets
            .into_iter()
            .filter(|setting| transferred(&setting.key))
            .collect();
        let (presets, notice) = new_parameters(snapshot, kind, &presets);
        // A Surface of all sides beside that of a side counts as one per side, like in presets.
        let current = project_kernel::surfaces_by_side(tool, &recorded);
        // The component as it would be: its values, with those of the presets in their place.
        let merged: Vec<project_kernel::ParameterSetting> = current
            .iter()
            .map(|setting| {
                presets
                    .iter()
                    .find(|preset| preset.key == setting.key)
                    .map_or_else(|| setting.clone(), |preset| preset.clone().into())
            })
            .collect();
        let applicable: Vec<_> = project_kernel::applicable_settings(tool, &merged)
            .into_iter()
            .filter(|setting| presets.iter().any(|preset| preset.key == setting.key))
            .collect();
        // Only what changes: an unchanged Reference Side moves no axis.
        let mut settings = Vec::new();
        if applicable.iter().any(|setting| !current.contains(setting)) {
            // The Surface of all sides the record has beside that of a side goes, unless the
            // presets have one: a side they leave empty would show it.
            let dropped = current.iter().filter(|setting| {
                setting.value.is_none()
                    && !recorded.contains(setting)
                    && !applicable.iter().any(|other| other.key == setting.key)
            });
            settings.extend(dropped.cloned());
            settings.extend(
                applicable
                    .iter()
                    .filter(|setting| !recorded.contains(setting))
                    .cloned(),
            );
        }
        let change = ProjectChange::ChangeObjectParameters {
            entity_ids: vec![entity_id.to_string()],
            settings,
        };
        let mut result = self.apply_as(
            &change,
            "Spritze",
            "Die Voreinstellung wurde nicht übertragen",
        )?;
        result.add_notice(notice);
        Ok(result)
    }
}

/// The parameter list of the tool `tool` with the CAD Attributes and Storeys of the state
/// `snapshot`, as [`Orchestrator::parameter_list`] says: the open project, or the state of a
/// commit for a view on a Model Branch (#472).
pub(crate) fn parameter_list_of(
    snapshot: &ProjectSnapshot,
    tool: &str,
) -> Result<Vec<ParameterDefinition>, OrchestratorError> {
    let list =
        project_kernel::parameter_list(tool).ok_or_else(|| OrchestratorError::NoParameterList {
            tool: tool.to_string(),
        })?;
    Ok(list
        .into_iter()
        .map(|parameter| definition(snapshot, parameter))
        .collect())
}

/// The values of the components `entity_ids` of the state `snapshot`, merged as
/// [`Orchestrator::object_parameters`] says: the open project, or the state of a commit for a
/// view on a Model Branch (#385).
pub(crate) fn object_parameters_of(
    snapshot: &ProjectSnapshot,
    entity_ids: &[String],
) -> Result<Vec<ObjectParameter>, OrchestratorError> {
    let mut merged = Vec::<ObjectParameter>::new();
    for (index, id) in entity_ids.iter().enumerate() {
        let values = project_kernel::object_parameters(snapshot, id)
            .map_err(|error| kernel_error(snapshot.root(), error))?;
        // Whether the values come from the type of a window or door (#345).
        let origins = project_kernel::parameter_origins(snapshot, id)
            .map_err(|error| kernel_error(snapshot.root(), error))?;
        for setting in values {
            let value = setting.value.map(ParameterValue::from);
            let origin = origins
                .iter()
                .find(|(key, _)| *key == setting.key)
                .map(|(_, origin)| ValueOrigin::from(*origin));
            match merged.iter_mut().find(|merged| merged.key == setting.key) {
                Some(merged) => {
                    if !merged.varied && merged.value != value {
                        merged.value = None;
                        merged.varied = true;
                    }
                    merged.origin = match (merged.origin, origin) {
                        (Some(ValueOrigin::Override), _) | (_, Some(ValueOrigin::Override)) => {
                            Some(ValueOrigin::Override)
                        }
                        (Some(ValueOrigin::Type), Some(ValueOrigin::Type)) => {
                            Some(ValueOrigin::Type)
                        }
                        _ => None,
                    };
                }
                None => merged.push(ObjectParameter {
                    key: setting.key,
                    value,
                    // A parameter that only a later component has differs.
                    varied: index > 0,
                    origin,
                }),
            }
        }
    }
    Ok(merged)
}

/// `parameter` of the kernel as the UI gets it, with the CAD Attributes and Storeys of
/// `snapshot` as the options of the fields that reference them; a reference with a filter
/// offers only the entries for its use.
/// The label of `entry` as an option of a reference: its name; a Window or Door Type with its
/// code before it, e.g. „F01 Holz-Metall“ (#344).
fn option_label(entry: &project_kernel::CadAttribute) -> String {
    match entry.json().get("code").and_then(serde_json::Value::as_str) {
        Some(code) => format!("{code} {}", entry.name()),
        None => entry.name().to_string(),
    }
}

pub(crate) fn definition(
    snapshot: &ProjectSnapshot,
    parameter: project_kernel::ParameterDefinition,
) -> ParameterDefinition {
    let mut columns = Vec::new();
    let (kind, attribute_kind, options) = match parameter.kind {
        project_kernel::ParameterKind::Length => (ParameterKind::Length, None, vec![]),
        project_kernel::ParameterKind::Angle => (ParameterKind::Angle, None, vec![]),
        project_kernel::ParameterKind::Number => (ParameterKind::Number, None, vec![]),
        project_kernel::ParameterKind::Integer => (ParameterKind::Integer, None, vec![]),
        project_kernel::ParameterKind::Switch => (ParameterKind::Switch, None, vec![]),
        project_kernel::ParameterKind::Text => (ParameterKind::Text, None, vec![]),
        project_kernel::ParameterKind::Color => (ParameterKind::Color, None, vec![]),
        project_kernel::ParameterKind::CriterionValue => {
            (ParameterKind::CriterionValue, None, vec![])
        }
        project_kernel::ParameterKind::Pen => (ParameterKind::Pen, None, vec![]),
        project_kernel::ParameterKind::Table(cells) => {
            columns = cells
                .into_iter()
                .map(|column| definition(snapshot, column))
                .collect();
            (ParameterKind::Table, None, vec![])
        }
        project_kernel::ParameterKind::Choice(options) => (
            ParameterKind::Choice,
            None,
            options
                .into_iter()
                .map(|option| ParameterOption {
                    value: option.value,
                    label: option.label,
                })
                .collect(),
        ),
        project_kernel::ParameterKind::CadAttribute(kind) => (
            ParameterKind::CadAttribute,
            Some(CadAttributeKind::from(kind)),
            snapshot
                .cad_attributes()
                .iter()
                .filter(|entry| entry.kind() == kind)
                // Only the entries for the use of the reference, e.g. the cut (#181).
                .filter(|entry| {
                    parameter
                        .use_with
                        .as_deref()
                        .is_none_or(|use_with| entry.is_used_with(use_with))
                })
                .map(|entry| ParameterOption {
                    value: entry.id().to_string(),
                    label: option_label(entry),
                })
                .collect(),
        ),
        project_kernel::ParameterKind::Storey => (
            ParameterKind::Storey,
            None,
            snapshot
                .storeys()
                .iter()
                .map(|storey| ParameterOption {
                    value: storey.id().to_string(),
                    label: storey.name().to_string(),
                })
                .collect(),
        ),
    };
    ParameterDefinition {
        key: parameter.key,
        label: parameter.label,
        group: match parameter.group {
            project_kernel::ParameterGroup::Geometry => ParameterGroup::Geometry,
            project_kernel::ParameterGroup::Storeys => ParameterGroup::Storeys,
            project_kernel::ParameterGroup::Structure => ParameterGroup::Structure,
            project_kernel::ParameterGroup::Display => ParameterGroup::Display,
            project_kernel::ParameterGroup::ProjectInfo => ParameterGroup::ProjectInfo,
            project_kernel::ParameterGroup::Units => ParameterGroup::Units,
            project_kernel::ParameterGroup::Elevation => ParameterGroup::Elevation,
            project_kernel::ParameterGroup::General => ParameterGroup::General,
            project_kernel::ParameterGroup::Surfaces => ParameterGroup::Surfaces,
            project_kernel::ParameterGroup::Slope => ParameterGroup::Slope,
            project_kernel::ParameterGroup::Placement => ParameterGroup::Placement,
            project_kernel::ParameterGroup::Height => ParameterGroup::Height,
            project_kernel::ParameterGroup::Dimensions => ParameterGroup::Dimensions,
            project_kernel::ParameterGroup::Frame => ParameterGroup::Frame,
            project_kernel::ParameterGroup::Division => ParameterGroup::Division,
            project_kernel::ParameterGroup::Glazing => ParameterGroup::Glazing,
            project_kernel::ParameterGroup::Sill => ParameterGroup::Sill,
            project_kernel::ParameterGroup::Reveal => ParameterGroup::Reveal,
            project_kernel::ParameterGroup::Leaf => ParameterGroup::Leaf,
            project_kernel::ParameterGroup::DoorFrame => ParameterGroup::DoorFrame,
            project_kernel::ParameterGroup::Swing => ParameterGroup::Swing,
            project_kernel::ParameterGroup::Shape => ParameterGroup::Shape,
            project_kernel::ParameterGroup::Corner => ParameterGroup::Corner,
            project_kernel::ParameterGroup::Rise => ParameterGroup::Rise,
            project_kernel::ParameterGroup::Construction => ParameterGroup::Construction,
            project_kernel::ParameterGroup::Steps => ParameterGroup::Steps,
            project_kernel::ParameterGroup::Landing => ParameterGroup::Landing,
            project_kernel::ParameterGroup::Handrail => ParameterGroup::Handrail,
        },
        kind,
        attribute_kind,
        options,
        optional: parameter.optional,
        min: parameter.min.map(Into::into),
        max: parameter.max.map(Into::into),
        condition: parameter.condition.map(|condition| ParameterCondition {
            key: condition.key,
            values: condition
                .values
                .into_iter()
                .map(|value| value.map(Into::into))
                .collect(),
            negated: condition.negated,
        }),
        columns,
        grid: parameter.grid.map(|grid| TableGrid {
            label: grid.label,
            color: grid.color,
            title: grid.title,
        }),
        detail: parameter.detail,
        row_label: parameter.row_label,
        read_only: parameter.read_only,
    }
}

impl From<project_kernel::CadAttributeKind> for CadAttributeKind {
    fn from(kind: project_kernel::CadAttributeKind) -> Self {
        match kind {
            project_kernel::CadAttributeKind::Layer => Self::Layer,
            project_kernel::CadAttributeKind::PenSet => Self::PenSet,
            project_kernel::CadAttributeKind::HatchPattern => Self::HatchPattern,
            project_kernel::CadAttributeKind::Surface => Self::Surface,
            project_kernel::CadAttributeKind::BuildingMaterial => Self::BuildingMaterial,
            project_kernel::CadAttributeKind::Assembly => Self::Assembly,
            project_kernel::CadAttributeKind::LineType => Self::LineType,
            project_kernel::CadAttributeKind::CriteriaSet => Self::CriteriaSet,
            project_kernel::CadAttributeKind::LayerCombination => Self::LayerCombination,
            project_kernel::CadAttributeKind::WindowType => Self::WindowType,
            project_kernel::CadAttributeKind::DoorType => Self::DoorType,
            project_kernel::CadAttributeKind::RenovationFilter => Self::RenovationFilter,
            project_kernel::CadAttributeKind::ModelViewOptions => Self::ModelViewOptions,
            project_kernel::CadAttributeKind::OverrideRule => Self::OverrideRule,
        }
    }
}

impl From<project_kernel::ParameterBound> for ParameterBound {
    fn from(bound: project_kernel::ParameterBound) -> Self {
        Self {
            value: bound.value,
            inclusive: bound.inclusive,
        }
    }
}

impl From<project_kernel::ParameterValue> for ParameterValue {
    fn from(value: project_kernel::ParameterValue) -> Self {
        match value {
            project_kernel::ParameterValue::Number(number) => Self::Number(number),
            project_kernel::ParameterValue::Text(text) => Self::Text(text),
            project_kernel::ParameterValue::Switch(switch) => Self::Switch(switch),
            project_kernel::ParameterValue::Rows(rows) => Self::Rows(
                rows.into_iter()
                    .map(|row| row.into_iter().map(Into::into).collect())
                    .collect(),
            ),
        }
    }
}

impl From<ParameterValue> for project_kernel::ParameterValue {
    fn from(value: ParameterValue) -> Self {
        match value {
            ParameterValue::Number(number) => Self::Number(number),
            ParameterValue::Text(text) => Self::Text(text),
            ParameterValue::Switch(switch) => Self::Switch(switch),
            ParameterValue::Rows(rows) => Self::Rows(
                rows.into_iter()
                    .map(|row| row.into_iter().map(Into::into).collect())
                    .collect(),
            ),
        }
    }
}
