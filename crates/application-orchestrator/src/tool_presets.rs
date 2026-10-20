//! The Werkzeug-Voreinstellungen: the start values of a tool's new components, per user, in
//! the user-local folder beside the recently used projects, so they never land in Git and
//! outlast a restart. „Wand anlegen“ takes them, and a reference the open project lacks
//! falls back with a notice instead of blocking the wall.
//!
//! `tool-presets.json` holds one object per tool, with the keys of its Main Node's
//! parameter list and `null` for none:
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

use project_kernel::{CadAttributeKind, ProjectSnapshot};
use serde_json::{Map, Value};

use crate::{Orchestrator, OrchestratorError, ParameterSetting, ParameterValue};

/// Name of the file in the user-local folder.
const TOOL_PRESETS_FILE: &str = "tool-presets.json";

/// Thickness of a new wall without its Assembly (metres).
const FALLBACK_THICKNESS: f64 = 0.24;

impl Orchestrator {
    /// The Werkzeug-Voreinstellungen of the tool `tool` (e.g. `wall`): a value for each
    /// parameter of its Main Node's list, in its order, as saved, else the standard value
    /// (for the wall height 2.80 m, thickness 0.24 m without Building Material, Reference
    /// Side centre, straight, upright, without offset and Top Storey, on the Layer „Wand“ of
    /// the open project, else its first). A reference the open project lacks is given as
    /// saved; [`Orchestrator::create_wall`] replaces it. An error without an open project or for a tool without a list.
    pub fn tool_presets(&self, tool: &str) -> Result<Vec<ParameterSetting>, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let list = project_kernel::parameter_list(tool).ok_or_else(|| {
            OrchestratorError::NoParameterList {
                tool: tool.to_string(),
            }
        })?;
        let file = self.read_tool_presets();
        let saved = file.get(tool).and_then(Value::as_object);
        Ok(list
            .into_iter()
            .map(|parameter| {
                let key = parameter.key;
                let saved = saved
                    .and_then(|saved| saved.get(&key))
                    .map(|value| ParameterSetting {
                        key: key.clone(),
                        value: parameter_value(value),
                    })
                    .filter(|setting| {
                        project_kernel::check_tool_setting(tool, &setting.clone().into()).is_ok()
                    });
                saved.unwrap_or_else(|| ParameterSetting {
                    value: standard_value(snapshot, tool, &key),
                    key,
                })
            })
            .collect())
    }

    /// Saves `settings` as the Werkzeug-Voreinstellungen of the tool `tool`; the values of
    /// other parameters and tools stay. No change to the project and no Undo Step. An error
    /// for a tool without a list, an unknown key or a value of the wrong kind (the kernel's
    /// text, nothing is saved), or if the file could not be written.
    pub fn save_tool_presets(
        &self,
        tool: &str,
        settings: &[ParameterSetting],
    ) -> Result<(), OrchestratorError> {
        if project_kernel::parameter_list(tool).is_none() {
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
        for setting in settings {
            presets.insert(setting.key.clone(), json_value(setting.value.as_ref()));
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

/// The parameters of a new wall in `snapshot` from `settings`, as „Wand anlegen“ sends them
/// to the kernel, and the notice for the UI if one of them fell back. A reference the project
/// lacks is replaced: a Layer by the first Layer, an Assembly by the thickness 0.24 m without
/// Building Material, a Building Material by none. Settings whose condition does not hold
/// with the others (e.g. a thickness beside an Assembly) and empty values of parameters that
/// cannot be empty are left out, so the kernel's defaults apply.
pub(crate) fn new_wall_parameters(
    snapshot: &ProjectSnapshot,
    settings: &[ParameterSetting],
) -> (Vec<ParameterSetting>, Option<String>) {
    let list = project_kernel::parameter_list("wall").expect("the wall has a parameter list");
    let missing = |kind: CadAttributeKind, id: &str| {
        !snapshot
            .cad_attributes()
            .iter()
            .any(|entry| entry.kind() == kind && entry.id() == id)
    };
    let mut parameters = settings.to_vec();
    let mut notices = Vec::new();
    let mut index = 0;
    while index < parameters.len() {
        let setting = &parameters[index];
        let definition = list.iter().find(|parameter| parameter.key == setting.key);
        // A Storey the project lacks, e.g. the Top Storey of another project: none.
        if let (Some(definition), Some(ParameterValue::Text(id))) = (definition, &setting.value)
            && matches!(definition.kind, project_kernel::ParameterKind::Storey)
            && definition.optional
            && !snapshot.storeys().iter().any(|storey| storey.id() == id)
        {
            notices.push(format!(
                "Das Geschoss „{id}“ der Voreinstellung gibt es im Projekt nicht; \
                 die Wand hat kein oberes Geschoss."
            ));
            parameters[index].value = None;
            index += 1;
            continue;
        }
        let kind = list
            .iter()
            .find(|parameter| parameter.key == setting.key)
            .and_then(|parameter| match parameter.kind {
                project_kernel::ParameterKind::CadAttribute(kind) => Some(kind),
                _ => None,
            });
        let (Some(kind), Some(ParameterValue::Text(id))) = (kind, &setting.value) else {
            index += 1;
            continue;
        };
        if !missing(kind, id) {
            index += 1;
            continue;
        }
        let id = id.clone();
        match kind {
            CadAttributeKind::Layer => {
                let first = snapshot
                    .cad_attributes()
                    .iter()
                    .find(|entry| entry.kind() == CadAttributeKind::Layer);
                if let Some(first) = first {
                    notices.push(format!(
                        "Den Layer „{id}“ der Voreinstellung gibt es im Projekt nicht; \
                         die Wand liegt auf „{}“.",
                        first.name()
                    ));
                    parameters[index].value = Some(ParameterValue::Text(first.id().to_string()));
                }
                index += 1;
            }
            CadAttributeKind::Assembly => {
                notices.push(format!(
                    "Den Aufbau „{id}“ der Voreinstellung gibt es im Projekt nicht; \
                     die Wand hat die Dicke 0,24 m ohne Baustoff."
                ));
                parameters[index] = ParameterSetting::number("thickness", FALLBACK_THICKNESS);
                let thickness_at = index;
                let mut position = 0;
                parameters.retain(|setting| {
                    let keep = position == thickness_at
                        || !matches!(setting.key.as_str(), "thickness" | "materialRef");
                    position += 1;
                    keep
                });
                for setting in &mut parameters {
                    if setting.key == "structure" {
                        setting.value = Some(ParameterValue::Text("thickness".to_string()));
                    }
                }
                index = 0;
            }
            CadAttributeKind::BuildingMaterial => {
                notices.push(format!(
                    "Den Baustoff „{id}“ der Voreinstellung gibt es im Projekt nicht; \
                     die Wand hat keinen Baustoff."
                ));
                parameters[index].value = None;
                index += 1;
            }
            _ => index += 1,
        }
    }

    let value_of = |key: &str| {
        parameters
            .iter()
            .find(|setting| setting.key == key)
            .map(|setting| setting.value.clone())
    };
    let applies: Vec<bool> = parameters
        .iter()
        .map(|setting| {
            let Some(parameter) = list.iter().find(|parameter| parameter.key == setting.key) else {
                // Unknown to the list: the kernel refuses it.
                return true;
            };
            if setting.value.is_none() && !parameter.optional {
                return false;
            }
            parameter.condition.as_ref().is_none_or(|condition| {
                match value_of(&condition.key) {
                    // Without the other parameter, the kernel decides.
                    None => true,
                    Some(value) => {
                        let value = value.map(project_kernel::ParameterValue::from);
                        condition.values.contains(&value) != condition.negated
                    }
                }
            })
        })
        .collect();
    let mut applies = applies.into_iter();
    parameters.retain(|_| applies.next().unwrap_or(true));
    let notice = (!notices.is_empty()).then(|| notices.join(" "));
    (parameters, notice)
}

/// The standard value of the parameter `key` of the tool `tool` in `snapshot`.
fn standard_value(snapshot: &ProjectSnapshot, tool: &str, key: &str) -> Option<ParameterValue> {
    if tool != "wall" {
        return None;
    }
    let text = |text: &str| Some(ParameterValue::Text(text.to_string()));
    match key {
        "height" => Some(ParameterValue::Number(2.8)),
        "thickness" => Some(ParameterValue::Number(FALLBACK_THICKNESS)),
        "arcAngle" | "inclination" | "baseOffset" => Some(ParameterValue::Number(0.0)),
        "referenceSide" => text("center"),
        "structure" => text("thickness"),
        "layerRef" => project_kernel::wall_layer(snapshot).map(ParameterValue::Text),
        _ => None,
    }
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
