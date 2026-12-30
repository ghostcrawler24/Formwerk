//! The parameter list of a component and „Einstellungen ändern“ (`ChangeObjectParameters`).
//!
//! The kernel knows what is valid, so it describes the parameters of each tool as data: key,
//! label, group, kind, bounds and the condition under which a field applies. The settings
//! dialog of the UI is built from this list alone. The same list says where each value
//! lives in the record, so reading the values of a component and „Einstellungen ändern“
//! follow it too. Each list stands in the module of its Component Kind, which also reads and
//! writes the values (`component/`, #261); so far the wall is the one kind with a list of its
//! own. Every kind has the description (`description`, #283) and the Renovation Status
//! (`renovationStatus`, #319), which this layer adds to the list, reads and writes for all of
//! them (`component/description.rs`, `component/renovation.rs`).
//!
//! A value the list allows but the project may not have (a thickness of zero, a Layer that
//! does not exist) is written, and validation blocks it; what the list does not allow (an
//! unknown key, a value of the wrong kind, a field whose condition does not hold) is an
//! invalid change.

use serde_json::Value;

use crate::cad_attributes::CadAttributeKind;
use crate::component::description::{self, DESCRIPTION};
use crate::component::opening::details::refuse_type_of_part;
use crate::component::renovation::{self, RENOVATION_STATUS};
use crate::component::types::TYPE_REF;
use crate::component::{ComponentModule, component_module};
use crate::component_kind::ComponentKind;
use crate::numerical_interpretation::json_number;
use crate::side_surfaces::{ALL_SIDES, SEPARATE_SIDES, SIDE_SURFACES};
use crate::storey_move::BASE_STOREY;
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
    /// „Gefälle“: the minimum slope of the Project Settings (#314).
    Slope,
    /// „Lage“ of a window or door: its side in the wall (#331).
    Placement,
    /// „Höhe“ of a window or door: its height above the floor of the wall.
    Height,
    /// „Maße“ of a window or door: its rough opening (Rohbaumaß).
    Dimensions,
    /// „Rahmen“ of a window.
    Frame,
    /// „Teilung“ of a window: mullions, transoms and their fields.
    Division,
    /// „Verglasung“ of a window.
    Glazing,
    /// „Fensterbank“ of a window, inside and outside.
    Sill,
    /// „Laibung“ of a window or door.
    Reveal,
    /// „Türblatt“ of a door.
    Leaf,
    /// „Zarge“ of a door.
    DoorFrame,
    /// „Aufschlag“ of a door.
    Swing,
    /// „Form“ of a window or door: rectangle, arches, round (M5.1); its values are values of
    /// the type.
    Shape,
    /// „Eckfenster“ of a window (M5.1): its corner, which stays with the window and is no
    /// value of the type.
    Corner,
    /// „Steigung“ of a stair (M6): what the number of its risers and its going follow from.
    Rise,
    /// „Konstruktion“ of a stair: solid or with stringers.
    Construction,
    /// „Stufen“ of a stair: treads and risers.
    Steps,
    /// „Podest“ of a stair.
    Landing,
    /// „Handlauf“ of a stair.
    Handrail,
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

/// One entry of a parameter list.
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
    /// For a column of a table whose rows are added, removed and moved: whether its field
    /// stands not in the row but below the table, for the row chosen there (#275), e.g. the
    /// pens and Line Types of the lines of a layer. `false` for every other parameter. It
    /// changes only where the field is shown, not the value.
    pub detail: bool,
    /// For a table with detail columns: the name of a row, e.g. „Schicht“, with which the
    /// dialog names the row chosen; `None` for „Zeile“ and for every other parameter.
    pub row_label: Option<String>,
    /// Whether the value is computed from others and never stored, e.g. the frame size of a
    /// window (#333): the dialog shows it, and setting it is an invalid change. `false` for
    /// every other parameter.
    pub read_only: bool,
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

/// Whether `setting` is a parameter of the Werkzeug-Voreinstellungen of the tool `tool`
/// (see [`preset_parameter_list`]) with a value of its kind; they are not written into a
/// project. A tool without a parameter list, the description, an unknown key or a value of
/// the wrong kind is a [`ProjectKernelError::InvalidChange`].
pub fn check_tool_setting(
    tool: &str,
    setting: &ParameterSetting,
) -> Result<(), ProjectKernelError> {
    let list = preset_parameter_list(tool).ok_or_else(|| {
        ProjectKernelError::invalid_change(format!("the tool {tool} has no parameter list"))
    })?;
    if setting.key == DESCRIPTION {
        return Err(ProjectKernelError::invalid_change(format!(
            "{DESCRIPTION} belongs to one component and is no preset of a {tool}"
        )));
    }
    check_setting(&list, setting, &format!("a {tool}"))
}

/// The parameters of the Werkzeug-Voreinstellungen of the tool `tool`, by the type of its
/// components: their parameter list without the description, which belongs
/// to one component and so is never a preset, picked up by the Pipette or given by the
/// Spritze, without the Base Storey (#324), since a new component stands on the active
/// Storey, and without computed values (`read_only`, #333), e.g. the frame size of a window.
/// `None` for a tool without a list of its own kind, e.g. a freeform, and for a kind no tool
/// draws because it is part of its host (a promoted detail).
pub fn preset_parameter_list(tool: &str) -> Option<Vec<ParameterDefinition>> {
    let module = component_module(&ComponentKind::from_record_text(tool))
        .filter(|module| !module.inherits_from_host())?;
    let mut list = module.parameter_list()?;
    list.retain(|parameter| parameter.key != BASE_STOREY && !parameter.read_only);
    list.push(renovation::definition());
    Some(list)
}

/// The standard value of each parameter of the Werkzeug-Voreinstellungen of the tool `tool`
/// in `snapshot` ([`preset_parameter_list`]), in the order of its list, `None` for none: what
/// a new component starts with without Werkzeug-Voreinstellungen (see
/// [`ComponentModule::standard_values`]). `None` for a tool without a parameter list.
pub fn tool_standard_values(
    snapshot: &ProjectSnapshot,
    tool: &str,
) -> Option<Vec<ParameterSetting>> {
    let module = component_module(&ComponentKind::from_record_text(tool))?;
    let read_only = module
        .parameter_list()
        .unwrap_or_default()
        .into_iter()
        .filter(|parameter| parameter.read_only)
        .map(|parameter| parameter.key)
        .collect::<Vec<_>>();
    let mut values = module.standard_values(snapshot)?;
    values.retain(|value| value.key != BASE_STOREY && !read_only.contains(&value.key));
    values.push(renovation::standard_value());
    Some(values)
}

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

/// `settings`, all those of a component of the tool `tool`, with the Surface of all sides given
/// to each side without one of its own, if they have both: a record may hold
/// `parameters.surface` beside `parameters.sideSurfaces`, but „Alle Seiten“ does not apply with
/// „Seiten einzeln“ on (see [`applicable_settings`]). So the component keeps its look, as when
/// the dialog switches „Seiten einzeln“ on. Otherwise `settings` as they are.
pub fn surfaces_by_side(tool: &str, settings: &[ParameterSetting]) -> Vec<ParameterSetting> {
    let mut settings = settings.to_vec();
    let value_of = |key: &str| {
        settings
            .iter()
            .find(|setting| setting.key == key)
            .and_then(|setting| setting.value.clone())
    };
    let (Some(module), Some(ParameterValue::Switch(true)), Some(surface)) = (
        component_module(&ComponentKind::from_record_text(tool)),
        value_of(SEPARATE_SIDES),
        value_of(ALL_SIDES),
    ) else {
        return settings;
    };
    for side in module.surface_sides() {
        let key = format!("{SIDE_SURFACES}.{}", side.name);
        match settings.iter_mut().find(|setting| setting.key == key) {
            Some(setting) => {
                setting.value.get_or_insert_with(|| surface.clone());
            }
            None => settings.push(ParameterSetting {
                key,
                value: Some(surface.clone()),
            }),
        }
    }
    for setting in &mut settings {
        if setting.key == ALL_SIDES {
            setting.value = None;
        }
    }
    settings
}

/// The parameter list of the tool `tool`, by the type of its components, e.g. `wall`: the
/// list of its kind, then the Renovation Status and the description, which every kind has, but
/// for the Renovation Status of a kind that has it from its host; `None` for a tool of no known
/// kind. Which of them one component has says [`object_parameter_list`].
pub fn parameter_list(tool: &str) -> Option<Vec<ParameterDefinition>> {
    let module = component_module(&ComponentKind::from_record_text(tool))?;
    Some(element_list(module, module.parameter_list()))
}

/// The parameter list of the component `entity_id`: that of its kind ([`parameter_list`]), of a
/// promoted detail (`part`) only the parameters of that detail (#643). An ID that is no 3D
/// Object, or whose component is of no known kind or has no readable record, is a
/// [`ProjectKernelError::InvalidChange`].
pub fn object_parameter_list(
    snapshot: &ProjectSnapshot,
    entity_id: &str,
) -> Result<Vec<ParameterDefinition>, ProjectKernelError> {
    component(snapshot, entity_id).map(|(_, list, _)| list)
}

/// Where the value of the parameter `key` of [`parameter_list`] of the tool `tool` stands in
/// the record of its components, with dots: e.g. `parameters.height`, `references.topStorey`
/// and `layerRef` of a wall, `description` of every kind. `None` for a parameter that is no
/// field of the record but follows from others (`structure` of the wall: the record has
/// `parameters.thickness` or `parameters.assemblyRef`), for a key that is no parameter and
/// for a tool of no known kind.
pub fn parameter_record_path(tool: &str, key: &str) -> Option<String> {
    let module = component_module(&ComponentKind::from_record_text(tool))?;
    if key == DESCRIPTION || key == RENOVATION_STATUS {
        return Some(key.to_string());
    }
    module.record_path(key)
}

/// The parameter list of a component of `module`: `own`, that of its kind, if it has one, then
/// the Renovation Status, if it has one of its own, and the description, fields of the element
/// (ADR 0020).
fn element_list(
    module: &dyn ComponentModule,
    own: Option<Vec<ParameterDefinition>>,
) -> Vec<ParameterDefinition> {
    let mut list = own.unwrap_or_default();
    if !module.inherits_from_host() {
        list.push(renovation::definition());
    }
    list.push(description::definition());
    list
}

/// The values of the component `entity_id` for each parameter of its list, in its order;
/// `None` where the record has none. An ID that is no 3D Object, or whose component is of no
/// known kind or has no readable record, is a [`ProjectKernelError::InvalidChange`].
pub fn object_parameters(
    snapshot: &ProjectSnapshot,
    entity_id: &str,
) -> Result<Vec<ParameterSetting>, ProjectKernelError> {
    let (module, list, json) = component(snapshot, entity_id)?;
    Ok(values_of(module, snapshot, &list, json))
}

/// The module of the component `entity_id`, its parameter list and its record.
pub(crate) fn component<'s>(
    snapshot: &'s ProjectSnapshot,
    entity_id: &str,
) -> Result<
    (
        &'static dyn ComponentModule,
        Vec<ParameterDefinition>,
        &'s Value,
    ),
    ProjectKernelError,
> {
    let object = snapshot.first_object(entity_id).ok_or_else(|| {
        ProjectKernelError::invalid_change(format!("{entity_id} is no 3D Object of the project"))
    })?;
    let no_list =
        || ProjectKernelError::invalid_change(format!("{entity_id} has no parameter list"));
    let module = component_module(object.kind()).ok_or_else(no_list)?;
    let json = snapshot
        .record(object.record_path())
        .and_then(|record| record.json())
        .ok_or_else(|| {
            ProjectKernelError::invalid_change(format!("{entity_id} has no readable record"))
        })?;
    let list = element_list(module, module.parameter_list_of(json));
    Ok((module, list, json))
}

/// The value of each parameter of `list` in `json`, the record of a component of `module`,
/// in the order of the list.
pub(crate) fn values_of(
    module: &dyn ComponentModule,
    snapshot: &ProjectSnapshot,
    list: &[ParameterDefinition],
    json: &Value,
) -> Vec<ParameterSetting> {
    list.iter()
        .map(|parameter| ParameterSetting {
            key: parameter.key.clone(),
            value: if parameter.key == DESCRIPTION {
                description::read(json)
            } else if parameter.key == RENOVATION_STATUS {
                renovation::read(json)
            } else {
                module.read(snapshot, json, &parameter.key)
            },
        })
        .collect()
}

/// „Einstellungen ändern“: the records of the components `entity_ids` with the parameters
/// of `settings` set, written by the module of their kind (see
/// [`ComponentModule::write`]), the description by this layer for every kind. Each setting
/// must fit the parameter list of each component, otherwise the change is invalid.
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
    let mut modules = Vec::<&dyn ComponentModule>::new();
    for id in entity_ids {
        let (module, list, _) = component(snapshot, id)?;
        for setting in settings {
            if setting.key == TYPE_REF {
                refuse_type_of_part(snapshot, id)?;
            }
            check_setting(
                &list,
                setting,
                &format!("a {}", module.kind().record_text()),
            )?;
        }
        if !modules.iter().any(|known| known.kind() == module.kind()) {
            modules.push(module);
        }
    }
    // The module writes the parameters of its kind; a kind without a list of its own has
    // none but the description and the Renovation Status.
    let own = settings
        .iter()
        .filter(|setting| setting.key != DESCRIPTION && setting.key != RENOVATION_STATUS)
        .cloned()
        .collect::<Vec<_>>();
    if own.is_empty() {
        modules.clear();
    }
    let mut records = Vec::new();
    for module in modules {
        let ids = entity_ids
            .iter()
            .filter(|id| {
                snapshot
                    .first_object(id)
                    .is_some_and(|object| object.kind() == &module.kind())
            })
            .cloned()
            .collect::<Vec<_>>();
        for record in module.write(snapshot, &ids, &own)? {
            // A window and its promoted detail chosen together change the same records.
            if !records
                .iter()
                .any(|known: &ChangedRecord| known.path() == record.path())
            {
                records.push(record);
            }
        }
    }
    let records = description::write(snapshot, entity_ids, settings, records)?;
    renovation::write(snapshot, entity_ids, settings, records)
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
    if parameter.read_only {
        return match setting.value {
            None => Ok(()),
            Some(_) => Err(ProjectKernelError::invalid_change(format!(
                "{key} of {owner} is computed and cannot be set"
            ))),
        };
    }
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

/// Whether the parameter `key` applies to the component `id` with the `values` after the
/// change; an invalid change if not.
pub(crate) fn check_condition(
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
