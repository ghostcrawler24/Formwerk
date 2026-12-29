//! The Werkzeug-Voreinstellungen: the start values of a tool's new components, per user, in
//! the user-local folder beside the recently used projects, so they never land in Git and
//! outlast a restart. „Wand anlegen“, „Decke anlegen“ and „Fenster anlegen“ take them, and a
//! reference the open project lacks falls back with a notice instead of blocking the
//! component ([`new_parameters`], one line per kind).
//!
//! `tool-presets.json` holds one object per tool, with the keys of its Main Node's
//! parameter list and `null` for none; the description of a component is never one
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

use project_kernel::{CadAttributeKind, ComponentKind, ProjectSnapshot};
use serde_json::{Map, Value};

use crate::{Orchestrator, OrchestratorError, ParameterSetting, ParameterValue};

/// Name of the file in the user-local folder.
const TOOL_PRESETS_FILE: &str = "tool-presets.json";

impl Orchestrator {
    /// The Werkzeug-Voreinstellungen of the tool `tool` (e.g. `wall`): a value for each
    /// parameter of its Main Node's list, in its order, as saved, else the standard value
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

/// The parameters of a new wall in `snapshot` from `settings`, as „Wand anlegen“ sends them
/// to the kernel, and the notice for the UI if one of them fell back. A reference the project
/// lacks is replaced: a Layer by the first Layer, an Assembly by the thickness 0.24 m without
/// Building Material (one that is not for walls, #181, by the thickness of the presets, else
/// 0.24 m), a Building Material by none, the Surface of a side by none, the
/// Building Material's (#187), a Line Type as [`line_type_fallback`] says (#471). Which
/// settings apply with the others is up to the kernel
/// ([`project_kernel::applicable_settings`]); the others are left out, so the kernel's
/// defaults apply.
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
            // An Assembly that is not for walls (#181): the thickness of the presets.
            let not_for_walls = kind == CadAttributeKind::Assembly
                && snapshot.cad_attributes().iter().any(|entry| {
                    entry.kind() == kind && entry.id() == id && !entry.is_used_with("wall")
                });
            if not_for_walls {
                let thickness = parameters
                    .iter()
                    .find(|setting| setting.key == "thickness")
                    .and_then(|setting| setting.value.clone())
                    .or_else(|| standard_value(snapshot, "wall", "thickness"));
                notices.push(format!(
                    "Der Aufbau „{id}“ der Voreinstellung ist nicht für Wände; \
                     die Wand hat die Dicke {} m ohne Baustoff.",
                    metres(thickness.as_ref())
                ));
                without_assembly(&mut parameters, index, thickness);
                index = 0;
            } else {
                index += 1;
            }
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
                without_assembly(
                    &mut parameters,
                    index,
                    standard_value(snapshot, "wall", "thickness"),
                );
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
            CadAttributeKind::Surface => {
                notices.push(format!(
                    "Die Oberfläche „{id}“ der Voreinstellung gibt es im Projekt nicht; \
                     die Seite zeigt die Oberfläche des Baustoffs."
                ));
                parameters[index].value = None;
                index += 1;
            }
            CadAttributeKind::LineType => {
                let (value, notice) =
                    line_type_fallback(snapshot, "wall", &parameters[index].key, &id);
                notices.push(notice);
                parameters[index].value = value;
                index += 1;
            }
            _ => index += 1,
        }
    }

    let parameters = project_kernel::applicable_settings(
        "wall",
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

/// The parameters of a new slab in `snapshot` from `settings`, as „Decke anlegen“ sends them
/// to the kernel, and the notice for the UI if one of them fell back (#303), like those of a
/// wall ([`new_wall_parameters`]): a Layer the project lacks by the first Layer, an Assembly it
/// lacks, or one that is not for slabs, by the standard thickness of the slab without Building
/// Material, a Building Material it lacks by none, the Line Type of the contour by the first
/// solid one (#471), the Surface of a side by none, the Building Material's (#478). Which
/// settings apply with the others is up to the kernel
/// ([`project_kernel::applicable_settings`]).
pub(crate) fn new_slab_parameters(
    snapshot: &ProjectSnapshot,
    settings: &[ParameterSetting],
) -> (Vec<ParameterSetting>, Option<String>) {
    let list = project_kernel::parameter_list("slab").expect("the slab has a parameter list");
    let entry = |kind: CadAttributeKind, id: &str| {
        snapshot
            .cad_attributes()
            .iter()
            .find(|entry| entry.kind() == kind && entry.id() == id)
    };
    let mut parameters = settings.to_vec();
    let mut notices = Vec::new();
    let mut index = 0;
    while index < parameters.len() {
        let kind = list
            .iter()
            .find(|parameter| parameter.key == parameters[index].key)
            .and_then(|parameter| match parameter.kind {
                project_kernel::ParameterKind::CadAttribute(kind) => Some(kind),
                _ => None,
            });
        let (Some(kind), Some(ParameterValue::Text(id))) = (kind, &parameters[index].value) else {
            index += 1;
            continue;
        };
        let id = id.clone();
        let found = entry(kind, &id);
        match (kind, found) {
            (CadAttributeKind::Assembly, found)
                if found.is_none_or(|assembly| !assembly.is_used_with("slab")) =>
            {
                let thickness = standard_value(snapshot, "slab", "thickness");
                let reason = if found.is_none() {
                    format!("Den Aufbau „{id}“ der Voreinstellung gibt es im Projekt nicht")
                } else {
                    format!("Der Aufbau „{id}“ der Voreinstellung ist nicht für Decken")
                };
                notices.push(format!(
                    "{reason}; die Decke hat die Dicke {} m ohne Baustoff.",
                    metres(thickness.as_ref())
                ));
                without_assembly(&mut parameters, index, thickness);
                index = 0;
            }
            (CadAttributeKind::Layer, None) => {
                let first = snapshot
                    .cad_attributes()
                    .iter()
                    .find(|entry| entry.kind() == CadAttributeKind::Layer);
                if let Some(first) = first {
                    notices.push(format!(
                        "Den Layer „{id}“ der Voreinstellung gibt es im Projekt nicht; die Decke liegt auf „{}“.",
                        first.name()
                    ));
                    parameters[index].value = Some(ParameterValue::Text(first.id().to_string()));
                }
                index += 1;
            }
            (CadAttributeKind::BuildingMaterial, None) => {
                notices.push(format!(
                    "Den Baustoff „{id}“ der Voreinstellung gibt es im Projekt nicht; die Decke hat keinen Baustoff."
                ));
                parameters[index].value = None;
                index += 1;
            }
            (CadAttributeKind::Surface, None) => {
                notices.push(format!(
                    "Die Oberfläche „{id}“ der Voreinstellung gibt es im Projekt nicht; die Seite zeigt die Oberfläche des Baustoffs."
                ));
                parameters[index].value = None;
                index += 1;
            }
            (CadAttributeKind::LineType, None) => {
                let (value, notice) =
                    line_type_fallback(snapshot, "slab", &parameters[index].key, &id);
                notices.push(notice);
                parameters[index].value = value;
                index += 1;
            }
            _ => index += 1,
        }
    }
    let parameters = project_kernel::applicable_settings(
        "slab",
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

/// The parameters of a new component of the tool `tool` (`wall`, `slab`, `window`, `door`) in
/// `snapshot` from `settings`, as its „anlegen“ and the Spritze send them to the kernel, and
/// the notice for the UI if one of them fell back: by the rules of that kind. A further kind
/// with presets adds its line here.
pub(crate) fn new_parameters(
    snapshot: &ProjectSnapshot,
    tool: &str,
    settings: &[ParameterSetting],
) -> (Vec<ParameterSetting>, Option<String>) {
    match tool {
        "slab" => new_slab_parameters(snapshot, settings),
        "window" => new_opening_parameters(snapshot, ComponentKind::Window, settings),
        "door" => new_opening_parameters(snapshot, ComponentKind::Door, settings),
        _ => new_wall_parameters(snapshot, settings),
    }
}

/// The parameters of a new window or door (`kind`) in `snapshot` from `settings` (#331): a
/// Layer the project lacks by the first Layer, a type it lacks by none, so that the window
/// carries the values of the presets itself (#344), each with the notice saying so. Which
/// settings apply with the others is up to the kernel ([`project_kernel::applicable_settings`]).
pub(crate) fn new_opening_parameters(
    snapshot: &ProjectSnapshot,
    kind: ComponentKind,
    settings: &[ParameterSetting],
) -> (Vec<ParameterSetting>, Option<String>) {
    let tool = kind.record_text();
    // „das Fenster“, „die Tür“ in the middle of the sentence.
    let mut subject = kind.display_name_with_article().to_string();
    subject[..1].make_ascii_lowercase();
    let mut parameters = settings.to_vec();
    let mut notices = Vec::new();
    let layers = || {
        snapshot
            .cad_attributes()
            .iter()
            .filter(|entry| entry.kind() == CadAttributeKind::Layer)
    };
    let type_kind = match kind {
        ComponentKind::Door => CadAttributeKind::DoorType,
        _ => CadAttributeKind::WindowType,
    };
    for setting in &mut parameters {
        let Some(ParameterValue::Text(id)) = &setting.value else {
            continue;
        };
        if setting.key == "typeRef" {
            let found = snapshot
                .cad_attributes()
                .iter()
                .any(|entry| entry.kind() == type_kind && entry.id() == id);
            if !found {
                notices.push(format!(
                    "Den Typ „{id}“ der Voreinstellung gibt es im Projekt nicht; {subject} trägt seine Werte selbst."
                ));
                setting.value = None;
            }
            continue;
        }
        if setting.key != "layerRef" || layers().any(|layer| layer.id() == id) {
            continue;
        }
        if let Some(first) = layers().next() {
            notices.push(format!(
                "Den Layer „{id}“ der Voreinstellung gibt es im Projekt nicht; {subject} liegt auf „{}“.",
                first.name()
            ));
            setting.value = Some(ParameterValue::Text(first.id().to_string()));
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

/// Replaces the Assembly at `index` of `parameters` by the thickness `thickness`, without
/// another thickness or a Building Material, and the structure by `thickness`.
fn without_assembly(
    parameters: &mut Vec<ParameterSetting>,
    index: usize,
    thickness: Option<ParameterValue>,
) {
    parameters[index] = ParameterSetting {
        key: "thickness".to_string(),
        value: thickness,
    };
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

/// `value`, a length in metres, as the notices write it, e.g. `0,30`; `0,24` without one.
fn metres(value: Option<&ParameterValue>) -> String {
    match value {
        Some(ParameterValue::Number(metres)) => format!("{metres:.2}").replace('.', ","),
        _ => "0,24".to_string(),
    }
}

/// The value a new wall or slab (`tool`) gets for its field `key`, whose Line Type `id` of the
/// presets the project lacks (#471), and the notice saying so: its contour the standard value,
/// the first solid Line Type; the layer lines of a wall none, those of its Assembly.
fn line_type_fallback(
    snapshot: &ProjectSnapshot,
    tool: &str,
    key: &str,
    id: &str,
) -> (Option<ParameterValue>, String) {
    let value = standard_value(snapshot, tool, key);
    let name = snapshot
        .cad_attributes()
        .iter()
        .find(|entry| {
            entry.kind() == CadAttributeKind::LineType
                && value == Some(ParameterValue::Text(entry.id().to_string()))
        })
        .map(|entry| entry.name());
    let component = if tool == "slab" { "Decke" } else { "Wand" };
    let line = match (key, name) {
        ("boundaryLineTypeRef", _) => {
            format!("die Schichtlinien der {component} haben den Linientyp ihres Aufbaus")
        }
        (_, Some(name)) => format!("die Kontur der {component} hat „{name}“"),
        (_, None) => format!("die Kontur der {component} ist durchgezogen"),
    };
    let notice =
        format!("Den Linientyp „{id}“ der Voreinstellung gibt es im Projekt nicht; {line}.");
    (value, notice)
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
