//! The Werkzeug-Voreinstellungen: the start values of a tool's new components, per user, in
//! the user-local folder beside the recently used projects, so they never land in Git and
//! outlast a restart. „Wand anlegen“, „Decke anlegen“, „Fenster anlegen“, „Tür anlegen“ and
//! „Treppe anlegen“ take them, and a reference the open project lacks falls back with a notice
//! instead of blocking the component ([`new_parameters`], one way for every kind over its
//! parameter list; where a kind wants something else, its [`project_kernel::ComponentModule`]
//! says so).
//!
//! `tool-presets.json` holds one object per tool, with the keys of its parameter list
//! and `null` for none; the description of a component is never one
//! ([`project_kernel::preset_parameter_list`]):
//!
//! ```json
//! {
//!   "wall": {
//!     "height": 2.8,
//!     "structure": "assembly",
//!     "assemblyRef": "assembly-001",
//!     "layerRef": "layer-001"
//!   }
//! }
//! ```
//!
//! A value missing from the file, or one the list does not allow, starts with the tool's
//! standard value. A file that cannot be read counts as empty. Saving is no change to the
//! project and no Undo Step.

use std::fs;
use std::io;
use std::path::PathBuf;

use project_kernel::{
    CadAttributeKind, ComponentKind, ComponentModule, ComponentTypes, ParameterDefinition,
    ParameterKind, ProjectSnapshot, component_module,
};
use serde_json::{Map, Value};

use crate::{Orchestrator, OrchestratorError, ParameterSetting, ParameterValue};

/// Name of the file in the user-local folder.
const TOOL_PRESETS_FILE: &str = "tool-presets.json";

impl Orchestrator {
    /// The Werkzeug-Voreinstellungen of the tool `tool` (e.g. `wall`): a value for each
    /// parameter of its parameter list, in its order, as saved, else the standard value
    /// the kernel gives for the open project ([`project_kernel::tool_standard_values`]). A
    /// reference the open project lacks is given as saved; [`Orchestrator::create_wall`]
    /// replaces it. An error without an open project or for a tool without a list.
    pub fn tool_presets(&self, tool: &str) -> Result<Vec<ParameterSetting>, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let standard = project_kernel::tool_standard_values(snapshot, tool).ok_or_else(|| {
            OrchestratorError::NoParameterList {
                tool: tool.to_string(),
            }
        })?;
        let file = self.read_tool_presets();
        let saved = file.get(tool).and_then(Value::as_object);
        Ok(standard
            .into_iter()
            .map(|standard| {
                let saved = saved
                    .and_then(|saved| saved.get(&standard.key))
                    .map(|value| ParameterSetting {
                        key: standard.key.clone(),
                        value: parameter_value(value),
                    })
                    .filter(|setting| {
                        project_kernel::check_tool_setting(tool, &setting.clone().into()).is_ok()
                    });
                saved.unwrap_or_else(|| ParameterSetting {
                    key: standard.key,
                    value: standard.value.map(Into::into),
                })
            })
            .collect())
    }

    /// Whether presets of the tool `tool` are saved in the user-local folder, e.g. by an
    /// earlier session; without, [`Orchestrator::tool_presets`] gives the standard values. No
    /// open project needed. An error for a tool without a list.
    pub fn has_saved_tool_presets(&self, tool: &str) -> Result<bool, OrchestratorError> {
        if project_kernel::preset_parameter_list(tool).is_none() {
            return Err(OrchestratorError::NoParameterList {
                tool: tool.to_string(),
            });
        }
        Ok(self
            .read_tool_presets()
            .get(tool)
            .and_then(Value::as_object)
            .is_some_and(|saved| !saved.is_empty()))
    }

    /// Saves `settings` as the Werkzeug-Voreinstellungen of the tool `tool`; the values of
    /// other parameters and tools stay. A Surface of all sides beside that of a side, as the
    /// Pipette may find them, goes to the sides without one of their own
    /// ([`project_kernel::surfaces_by_side`]). No change to the project and no Undo Step. An error
    /// for a tool without a list, an unknown key or a value of the wrong kind (the kernel's
    /// text, nothing is saved), or if the file could not be written.
    pub fn save_tool_presets(
        &self,
        tool: &str,
        settings: &[ParameterSetting],
    ) -> Result<(), OrchestratorError> {
        if project_kernel::preset_parameter_list(tool).is_none() {
            return Err(OrchestratorError::NoParameterList {
                tool: tool.to_string(),
            });
        }
        for setting in settings {
            project_kernel::check_tool_setting(tool, &setting.clone().into()).map_err(|error| {
                OrchestratorError::ProjectKernel {
                    message: error.to_string(),
                }
            })?;
        }
        let mut file = self.read_tool_presets();
        let presets = file
            .entry(tool.to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !presets.is_object() {
            *presets = Value::Object(Map::new());
        }
        let presets = presets.as_object_mut().expect("made an object above");
        let settings = settings
            .iter()
            .cloned()
            .map(Into::into)
            .collect::<Vec<project_kernel::ParameterSetting>>();
        for setting in project_kernel::surfaces_by_side(tool, &settings) {
            let value: Option<ParameterValue> = setting.value.map(Into::into);
            presets.insert(setting.key, json_value(value.as_ref()));
        }
        let write = || -> io::Result<()> {
            let mut text =
                serde_json::to_string_pretty(&Value::Object(file)).map_err(io::Error::other)?;
            text.push('\n');
            fs::create_dir_all(&self.user_data_folder)?;
            fs::write(self.tool_presets_file(), text)
        };
        write().map_err(|error| OrchestratorError::ToolPresetsNotSaved {
            message: error.to_string(),
        })
    }

    fn tool_presets_file(&self) -> PathBuf {
        self.user_data_folder.join(TOOL_PRESETS_FILE)
    }

    /// The saved presets of all tools; empty if the file is missing or unreadable.
    fn read_tool_presets(&self) -> Map<String, Value> {
        fs::read_to_string(self.tool_presets_file())
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|value| match value {
                Value::Object(map) => Some(map),
                _ => None,
            })
            .unwrap_or_default()
    }
}

/// The parameters of a new component of the kind `kind` in `snapshot` from `settings`, as its
/// „anlegen“ and the Spritze send them to the kernel, and the notice for the UI if one of them
/// fell back: each reference the project lacks as [`fallback`] says, by the parameter list of
/// the kind. Which settings apply with the others is up to the kernel
/// ([`project_kernel::applicable_settings`]); the others are left out, so the kernel's
/// defaults apply.
pub(crate) fn new_parameters(
    snapshot: &ProjectSnapshot,
    kind: &ComponentKind,
    settings: &[ParameterSetting],
) -> (Vec<ParameterSetting>, Option<String>) {
    let tool = kind.record_text();
    let list = project_kernel::parameter_list(tool).unwrap_or_default();
    let mut parameters = settings.to_vec();
    let mut notices = Vec::new();
    let mut index = 0;
    while index < parameters.len() {
        let fallen_back = list
            .iter()
            .find(|parameter| parameter.key == parameters[index].key)
            .and_then(|definition| fallback(snapshot, kind, definition, index, &parameters));
        match fallen_back {
            None => index += 1,
            Some((Fallback::Value(value), notice)) => {
                notices.push(notice);
                parameters[index].value = value;
                index += 1;
            }
            Some((Fallback::Thickness(thickness), notice)) => {
                notices.push(notice);
                without_assembly(&mut parameters, index, thickness);
                // Settings before it may be gone; what fell back already is in the project.
                index = 0;
            }
        }
    }
    let parameters = project_kernel::applicable_settings(
        tool,
        &parameters
            .into_iter()
            .map(project_kernel::ParameterSetting::from)
            .collect::<Vec<_>>(),
    )
    .into_iter()
    .map(|setting| ParameterSetting {
        key: setting.key,
        value: setting.value.map(Into::into),
    })
    .collect();
    let notice = (!notices.is_empty()).then(|| notices.join(" "));
    (parameters, notice)
}

/// What takes the place of a reference of the presets that a new component cannot have.
enum Fallback {
    /// Another value of the same parameter, `None` for none.
    Value(Option<ParameterValue>),
    /// In place of an Assembly this thickness in metres, without Building Material.
    Thickness(f64),
}

/// What the setting at `index` of `parameters`, the parameter `definition` of a new component
/// of the kind `kind`, falls back to in `snapshot`, and the notice saying so; `None` if it stays
/// as it is. A reference the project lacks is replaced: a Storey the component may lack, a
/// Building Material (if the kind drops it, see
/// [`project_kernel::ComponentModule::drops_missing_preset_material`]), the Surface of a side
/// and a type by none, a Layer by the first Layer, a Line Type as [`line_type_fallback`] says
/// (#471), an Assembly by the standard thickness of the kind. An Assembly that is not for the
/// kind (#181) is replaced too, by the thickness of the presets if the kind keeps it (see
/// [`project_kernel::ComponentModule::keeps_preset_thickness`]). Every other reference stays for
/// the kernel to check.
fn fallback(
    snapshot: &ProjectSnapshot,
    kind: &ComponentKind,
    definition: &ParameterDefinition,
    index: usize,
    parameters: &[ParameterSetting],
) -> Option<(Fallback, String)> {
    let Some(ParameterValue::Text(id)) = &parameters[index].value else {
        return None;
    };
    let module = component_module(kind)?;
    let subject = subject(kind);
    let missing = |what: &str| format!("{what} „{id}“ der Voreinstellung gibt es im Projekt nicht");
    let attribute = match definition.kind {
        ParameterKind::CadAttribute(attribute) => attribute,
        // E.g. the Top Storey of another project.
        ParameterKind::Storey
            if definition.optional
                && !snapshot.storeys().iter().any(|storey| storey.id() == id) =>
        {
            let notice = format!(
                "{}; {subject} hat kein {}.",
                missing("Das Geschoss"),
                in_sentence(&definition.label)
            );
            return Some((Fallback::Value(None), notice));
        }
        _ => return None,
    };
    let found = snapshot.cad_attribute_of(attribute, id);
    if attribute == CadAttributeKind::Assembly {
        let of_presets = || {
            parameters
                .iter()
                .find(|setting| setting.key == "thickness")
                .and_then(|setting| setting.value.clone())
        };
        let (reason, preset) = match (found, &definition.use_with) {
            (None, _) => (missing("Den Aufbau"), None),
            (Some(assembly), Some(use_with)) if !assembly.is_used_with(use_with) => (
                format!(
                    "Der Aufbau „{id}“ der Voreinstellung ist nicht für {}",
                    kind.display_name_plural()
                ),
                module.keeps_preset_thickness().then(of_presets).flatten(),
            ),
            _ => return None,
        };
        let thickness =
            preset.or_else(|| standard_value(snapshot, kind.record_text(), "thickness"));
        // Without a thickness the Assembly stays, for the kernel to refuse.
        let Some(ParameterValue::Number(thickness)) = thickness else {
            return None;
        };
        let metres = format!("{thickness:.2}").replace('.', ",");
        let notice = format!("{reason}; {subject} hat die Dicke {metres} m ohne Baustoff.");
        return Some((Fallback::Thickness(thickness), notice));
    }
    if found.is_some() {
        return None;
    }
    let (value, notice) = match attribute {
        CadAttributeKind::Layer => {
            let first = snapshot
                .cad_attributes()
                .iter()
                .find(|entry| entry.kind() == CadAttributeKind::Layer)?;
            let notice = format!(
                "{}; {subject} liegt auf „{}“.",
                missing("Den Layer"),
                first.name()
            );
            (Some(ParameterValue::Text(first.id().to_string())), notice)
        }
        CadAttributeKind::BuildingMaterial if module.drops_missing_preset_material() => {
            let reason = missing("Den Baustoff");
            // That of a part, e.g. „Baustoff Stufe“ of a stair, by its label (#604); of a part the
            // component does not have it counts for nothing.
            let notice = if definition.key == "materialRef" {
                format!("{reason}; {subject} hat keinen Baustoff.")
            } else if applies(definition, parameters) {
                format!("{reason}; {subject} hat keinen „{}“.", definition.label)
            } else {
                return None;
            };
            (None, notice)
        }
        CadAttributeKind::Surface => {
            let notice = format!(
                "{}; die Seite zeigt die Oberfläche des Baustoffs.",
                missing("Die Oberfläche")
            );
            (None, notice)
        }
        CadAttributeKind::LineType => {
            let (value, line) = line_type_fallback(snapshot, kind, module, definition);
            (value, format!("{}; {line}.", missing("Den Linientyp")))
        }
        // So that the component carries the values of the presets itself (#344).
        of_type if module.types().map(ComponentTypes::kind) == Some(of_type) => {
            let notice = format!(
                "{}; {subject} trägt seine Werte selbst.",
                missing("Den Typ")
            );
            (None, notice)
        }
        _ => return None,
    };
    Some((Fallback::Value(value), notice))
}

/// Whether the parameter `definition` applies with the values `parameters` give; a condition on a
/// parameter they lack is no reason against it.
fn applies(definition: &ParameterDefinition, parameters: &[ParameterSetting]) -> bool {
    definition.condition.as_ref().is_none_or(|condition| {
        parameters
            .iter()
            .find(|other| other.key == condition.key)
            .is_none_or(|other| condition.holds(other.value.clone().map(Into::into).as_ref()))
    })
}

/// The kind `kind` in the middle of a sentence, e.g. „die Wand“, „das Fenster“.
fn subject(kind: &ComponentKind) -> String {
    in_sentence(kind.display_name_with_article())
}

/// `text`, the start of a message or the label of a field, in the middle of a sentence, e.g.
/// „oberes Geschoss“ for „Oberes Geschoss“.
fn in_sentence(text: &str) -> String {
    let mut rest = text.chars();
    match rest.next() {
        Some(first) => first.to_lowercase().chain(rest).collect(),
        None => String::new(),
    }
}

/// Replaces the Assembly at `index` of `parameters` by the thickness `thickness`, without
/// another thickness or a Building Material, and the structure by `thickness`.
fn without_assembly(parameters: &mut Vec<ParameterSetting>, index: usize, thickness: f64) {
    parameters[index] = ParameterSetting::number("thickness", thickness);
    let mut position = 0;
    parameters.retain(|setting| {
        let keep =
            position == index || !matches!(setting.key.as_str(), "thickness" | "materialRef");
        position += 1;
        keep
    });
    for setting in parameters.iter_mut() {
        if setting.key == "structure" {
            setting.value = Some(ParameterValue::Text("thickness".to_string()));
        }
    }
    // Explicitly without Building Material: the kernel's standard one (#210) is not meant.
    parameters.push(ParameterSetting {
        key: "materialRef".to_string(),
        value: None,
    });
}

/// The value a new component of the kind `kind` gets for its field `definition`, whose Line Type
/// of the presets the project lacks (#471), and the end of the notice saying so: the standard
/// value, e.g. for its contour the first solid Line Type, or none, and what the lines the label
/// names do then ([`ComponentModule::without_line_type`]).
fn line_type_fallback(
    snapshot: &ProjectSnapshot,
    kind: &ComponentKind,
    module: &dyn ComponentModule,
    definition: &ParameterDefinition,
) -> (Option<ParameterValue>, String) {
    let key = definition.key.as_str();
    let value = standard_value(snapshot, kind.record_text(), key);
    let name = match &value {
        Some(ParameterValue::Text(id)) => snapshot.cad_attribute_of(CadAttributeKind::LineType, id),
        _ => None,
    }
    .map(|entry| entry.name());
    // „Linientyp der Kontur“ names the contour.
    let label = &definition.label;
    let lines = label.strip_prefix("Linientyp der ").unwrap_or(label);
    let lines = format!("die {lines} {}", kind.display_name_genitive());
    let line = match (name, module.without_line_type(key)) {
        (Some(name), _) => format!("{lines} hat „{name}“"),
        (None, Some(without)) => format!("{lines} {without}"),
        (None, None) => format!("{lines} ist durchgezogen"),
    };
    (value, line)
}

/// The kernel's standard value of the parameter `key` of the tool `tool` in `snapshot`.
fn standard_value(snapshot: &ProjectSnapshot, tool: &str, key: &str) -> Option<ParameterValue> {
    project_kernel::tool_standard_values(snapshot, tool)?
        .into_iter()
        .find(|setting| setting.key == key)?
        .value
        .map(Into::into)
}

/// `value` of the file as a parameter value; `None` for `null` and what is none.
fn parameter_value(value: &Value) -> Option<ParameterValue> {
    match value {
        Value::Number(number) => number.as_f64().map(ParameterValue::Number),
        Value::String(text) => Some(ParameterValue::Text(text.clone())),
        Value::Bool(switch) => Some(ParameterValue::Switch(*switch)),
        _ => None,
    }
}

/// `value` as written into the file.
fn json_value(value: Option<&ParameterValue>) -> Value {
    match value {
        None => Value::Null,
        Some(ParameterValue::Number(number)) => {
            serde_json::Number::from_f64(*number).map_or(Value::Null, Value::Number)
        }
        Some(ParameterValue::Text(text)) => Value::String(text.clone()),
        Some(ParameterValue::Switch(switch)) => Value::Bool(*switch),
        // No tool has a table yet; the rows are written as the UI sends them.
        Some(rows @ ParameterValue::Rows(_)) => serde_json::to_value(rows).unwrap_or(Value::Null),
    }
}
