//! „Fenster anlegen“ (#331): a new window in a wall, a Subblock in its folder
//! (`objects/<wall-id>/<window-id>.json`) in the coordinate frame of its host. The UI sends
//! the anchor point it placed (linke Kante, Mitte, rechte Kante); only the centre is stored,
//! `parameters.opening.centerDistanceAlongHost`. The anchor itself is not stored.

use serde::Serialize;
use serde_json::{Value, json};

use crate::cad_attributes::wall_layer;
use crate::component::opening::typed::WallSide;
use crate::component::opening::types::{TYPE_REF, assign};
use crate::component::renovation::{self, RENOVATION_STATUS};
use crate::component::window::fields::{self, EXTERIOR_SIDE, window_fields};
use crate::component_kind::ComponentKind;
use crate::id_counters::IdAssignment;
use crate::numerical_interpretation::round_coordinate;
use crate::object_parameters::{ParameterSetting, ParameterValue, check_setting};
use crate::representation::block_folder_path;
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// Which point of a window or door its distance along the wall gives: its edge nearer the
/// start of the axis (links), its centre or its edge nearer the end (rechts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpeningAnchor {
    Left,
    Center,
    Right,
}

/// Input of „Fenster anlegen“, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct NewWindow {
    /// ID of the wall that hosts the window.
    pub host_ref: String,
    /// Distance of the anchor point along the axis of the wall from its start, on an arc
    /// along the arc.
    pub distance: f64,
    /// Which point of the window `distance` gives.
    pub anchor: OpeningAnchor,
    /// The side of the wall that faces outside (`parameters.exteriorSide`), from the second
    /// click of the tool; it wins over an `exteriorSide` of the parameters.
    pub exterior_side: WallSide,
    /// The parameters of the window's Main Node, by the keys of its parameter list (see
    /// [`crate::parameter_list`]), written in this order over the standard values of a new
    /// window, e.g. `width`, `height` and `sillHeight`. Without `layerRef` the window goes on
    /// the Layer „Wand“, else on the first. An unknown key or a value of the wrong kind is an
    /// invalid change.
    pub parameters: Vec<ParameterSetting>,
}

/// „Fenster anlegen“: the ID of the new window, its record in the folder of its wall and
/// `id-counters.json` with the counter of the ID. The window starts with the standard values
/// of its fields, then `window.parameters` and its exterior side; its centre lies half its
/// width after a left anchor point, at a centre one or half its width before a right one,
/// rounded to 1e-9 m. A host that is no wall of the project is an invalid change; a window
/// that overlaps another opening of the wall is a Validation Error that blocks it, one that
/// reaches beyond the wall only a warning (ADR 0014).
pub(crate) fn create_window(
    snapshot: &ProjectSnapshot,
    window: &NewWindow,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let host = &window.host_ref;
    if snapshot
        .first_object(host)
        .is_none_or(|object| object.kind() != &ComponentKind::Wall)
    {
        return Err(ProjectKernelError::invalid_change(format!(
            "window host {host} is no wall of the project"
        )));
    }
    let schema = window_fields();
    let (status, parameters): (Vec<_>, Vec<_>) = window
        .parameters
        .iter()
        .cloned()
        .partition(|setting| setting.key == RENOVATION_STATUS);
    for setting in &parameters {
        schema.check(setting)?;
    }
    let mut ids = IdAssignment::new(snapshot);
    let id = ids.next_id("window");
    let mut json = serde_json::to_value(WindowRecordJson {
        id: &id,
        record_schema_version: RECORD_SCHEMA_VERSION,
        record_type: "window",
        role: "subblock",
        name: ComponentKind::Window.display_name(),
        layer_ref: wall_layer(snapshot),
        references: WindowReferencesJson { host_ref: host },
        placement: WindowPlacementJson {
            coordinate_frame: "host",
        },
        // The centre first, where it stands in every opening record.
        parameters: json!({ "opening": { "centerDistanceAlongHost": 0.0 } }),
    })
    .expect("the window record struct serializes to JSON");
    let side = ParameterSetting {
        key: EXTERIOR_SIDE.to_string(),
        value: Some(ParameterValue::Text(
            window.exterior_side.value().to_string(),
        )),
    };
    // The given values in the order of the fields: a division before its tables (#341).
    for setting in schema
        .initial_values(snapshot)
        .iter()
        .chain(fields::in_field_order(&parameters))
        .chain([&side])
    {
        fields::write(&mut json, setting);
    }
    // With a type of the presets the window takes its values from it (#344), whatever the
    // presets hold besides.
    if let Some(setting) = parameters.iter().rfind(|setting| setting.key == TYPE_REF) {
        assign(
            snapshot,
            &ComponentKind::Window,
            &mut json,
            setting.value.as_ref(),
        );
    }
    let width = json
        .pointer("/parameters/opening/width")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let center = match window.anchor {
        OpeningAnchor::Left => window.distance + width / 2.0,
        OpeningAnchor::Center => window.distance,
        OpeningAnchor::Right => window.distance - width / 2.0,
    };
    json["parameters"]["opening"]["centerDistanceAlongHost"] = json!(round_coordinate(center));
    // The Renovation Status (#319) is no field of the window module but of every kind.
    if let Some(setting) = status.last() {
        check_setting(&[renovation::definition()], setting, "a window")?;
        if let Some(ParameterValue::Text(text)) = &setting.value {
            renovation::put(
                &mut json,
                (text != renovation::NEW).then_some(text.as_str()),
            );
        }
    }
    let mut records = vec![ChangedRecord::new(
        snapshot,
        block_folder_path(host, &format!("{id}.json")),
        Some(format_project_record(&json)),
    )];
    records.extend(ids.changed_record());
    Ok((vec![id], records))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WindowRecordJson<'a> {
    id: &'a str,
    record_schema_version: i64,
    #[serde(rename = "type")]
    record_type: &'static str,
    role: &'static str,
    name: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    layer_ref: Option<String>,
    references: WindowReferencesJson<'a>,
    placement: WindowPlacementJson,
    parameters: Value,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WindowReferencesJson<'a> {
    host_ref: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WindowPlacementJson {
    coordinate_frame: &'static str,
}
