//! Höhe der Öffnung mit Bezug und Anker (#334), shared by window and door: the fields of the
//! group Höhe and the height of both edges of the opening above the floor of its wall,
//! calculated from them.
//!
//! The value is stored at the fixed edge (the anchor): `sillHeight` of a window or
//! `thresholdHeight` of a door with the anchor at the bottom, `headHeight` with it at the
//! top. It is measured from the reference: the floor of the wall (`wallBase`, the z of its
//! axis), the elevation of the Base Storey of the wall (`storey`), the project zero
//! (`projectZero`) or the top of the slab below the opening (`slabTop`, #348,
//! `slab_below.rs`; the floor of the wall without one). A record without reference and anchor
//! is the old format: `wallBase` and `bottom`.

use serde_json::Value;

use super::slab_below::slab_below;
use crate::ProjectSnapshot;
use crate::numerical_interpretation::{number_field, round_coordinate, wall_axis};
use crate::object_parameters::{
    ParameterCondition, ParameterDefinition, ParameterGroup, ParameterKind, ParameterOption,
    ParameterSetting, ParameterValue,
};
use crate::parameter_schema::{InitialValue, SchemaField};
use crate::representation::string_field;

/// Key of the reference of the height, `parameters.heightReference`.
pub(in crate::component) const HEIGHT_REFERENCE: &str = "heightReference";

/// Key of the anchor of the height, `parameters.heightAnchor`.
pub(in crate::component) const HEIGHT_ANCHOR: &str = "heightAnchor";

/// Key of the height of the top edge, `parameters.headHeight`, which fixes the opening while
/// its anchor is at the top.
pub(in crate::component) const HEAD_HEIGHT: &str = "headHeight";

/// The keys of the height of the bottom edge: `sillHeight` of a window, `thresholdHeight` of
/// a door.
pub(super) const BOTTOM_KEYS: [&str; 2] = ["sillHeight", "thresholdHeight"];

/// What the height of an opening is measured from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HeightReference {
    WallBase,
    Storey,
    ProjectZero,
    /// The top of the slab below the opening at its centre (#348), the floor of the wall
    /// without one.
    SlabTop,
}

impl HeightReference {
    /// The reference of the opening `json`: `wallBase` without one; `None` for a value that
    /// is none of them.
    pub(super) fn of(json: &Value) -> Option<Self> {
        match json
            .pointer("/parameters/heightReference")
            .map(|value| value.as_str())
        {
            None => Some(Self::WallBase),
            Some(Some("wallBase")) => Some(Self::WallBase),
            Some(Some("storey")) => Some(Self::Storey),
            Some(Some("projectZero")) => Some(Self::ProjectZero),
            Some(Some("slabTop")) => Some(Self::SlabTop),
            Some(_) => None,
        }
    }
}

/// Whether the anchor of the opening `json` is at the top; `bottom` without an anchor or
/// with a value that is none of them.
fn anchored_at_top(json: &Value) -> bool {
    json.pointer("/parameters/heightAnchor")
        .and_then(Value::as_str)
        == Some("top")
}

/// The fields of the height (group Höhe): the reference it is measured from,
/// `parameters.heightReference` (`wallBase`, `storey`, `projectZero`, and `slabTop` for the
/// opening above a slab, #348; standard `wallBase`), the anchor,
/// `parameters.heightAnchor` (`bottom` or `top`, standard `bottom`: the edge the value
/// fixes, so that changing the height moves the other one), the height of the bottom edge,
/// `parameters.<bottom_key>` (only while the anchor is at the bottom; `bottom` is its value
/// of a new opening), and the height of the top edge, `parameters.headHeight` (only while
/// the anchor is at the top). A new opening names neither reference nor anchor.
pub(in crate::component) fn height_fields(
    bottom_key: &str,
    bottom_label: &str,
    bottom: f64,
) -> [SchemaField; 4] {
    let anchor_is = |negated: bool| {
        Some(ParameterCondition {
            key: HEIGHT_ANCHOR.to_string(),
            values: vec![Some(ParameterValue::Text("top".to_string()))],
            negated,
        })
    };
    let length = |key: &str, label: &str, condition| {
        SchemaField::new(ParameterDefinition {
            condition,
            ..ParameterDefinition::new(key, label, ParameterGroup::Height, ParameterKind::Length)
        })
        .at(&format!("parameters.{key}"))
    };
    [
        SchemaField::new(ParameterDefinition::new(
            HEIGHT_REFERENCE,
            "Bezug der Höhe",
            ParameterGroup::Height,
            ParameterKind::Choice(vec![
                ParameterOption::new("wallBase", "Wandunterkante"),
                ParameterOption::new("storey", "Geschoss"),
                ParameterOption::new("projectZero", "Projektnull"),
                ParameterOption::new("slabTop", "Oberkante der Decke"),
            ]),
        ))
        .at("parameters.heightReference")
        .standard(ParameterValue::Text("wallBase".to_string())),
        SchemaField::new(ParameterDefinition::new(
            HEIGHT_ANCHOR,
            "Anker der Höhe",
            ParameterGroup::Height,
            ParameterKind::Choice(vec![
                ParameterOption::new("bottom", "Unterkante fest"),
                ParameterOption::new("top", "Oberkante fest"),
            ]),
        ))
        .at("parameters.heightAnchor")
        .standard(ParameterValue::Text("bottom".to_string())),
        length(bottom_key, bottom_label, anchor_is(true))
            .initial(InitialValue::Value(ParameterValue::Number(bottom))),
        length(HEAD_HEIGHT, "Sturzhöhe", anchor_is(false)),
    ]
}

/// The height of the top edge of the opening `json` as the field `headHeight` shows it: its
/// value, else the top edge the height of the bottom edge gives, so that switching the
/// anchor to the top leaves the opening where it is; `None` without either.
pub(in crate::component) fn head_height(json: &Value) -> Option<f64> {
    let parameters = json.get("parameters")?;
    number_field(parameters, HEAD_HEIGHT).or_else(|| {
        let height = number_field(parameters.get("opening")?, "height")?;
        let bottom = BOTTOM_KEYS
            .into_iter()
            .find_map(|key| number_field(parameters, key))?;
        Some(round_coordinate(bottom + height))
    })
}

/// Before `settings` are written into the record `json` of an opening: if they move the
/// anchor to the other edge and do not name the value of that edge, the edge the opening has
/// now is written as that value, so that the opening stays where it is while the anchor
/// changes and a new height in the same change moves the edge that is no longer fixed. To the
/// top that is `headHeight`, to the bottom the field of the bottom edge (`sillHeight` or
/// `thresholdHeight`, whichever the record has).
pub(in crate::component) fn keep_fixed_edge(json: &mut Value, settings: &[ParameterSetting]) {
    let moved_to = |anchor: &str| {
        settings.iter().any(|setting| {
            setting.key == HEIGHT_ANCHOR
                && setting.value == Some(ParameterValue::Text(anchor.to_string()))
        })
    };
    let names = |key: &str| settings.iter().any(|setting| setting.key == key);
    let at_top = anchored_at_top(json);
    let Some(height) = json
        .pointer("/parameters/opening/height")
        .and_then(Value::as_f64)
    else {
        return;
    };
    let (key, edge) = if moved_to("top") && !at_top {
        if json.pointer("/parameters/headHeight").is_some() {
            return;
        }
        (HEAD_HEIGHT, head_height(json))
    } else if moved_to("bottom") && at_top {
        let key = BOTTOM_KEYS
            .into_iter()
            .find(|key| json.pointer(&format!("/parameters/{key}")).is_some())
            .unwrap_or(BOTTOM_KEYS[0]);
        if BOTTOM_KEYS.into_iter().any(names) {
            return;
        }
        (
            key,
            head_height(json).map(|head| round_coordinate(head - height)),
        )
    } else {
        return;
    };
    if let (Some(edge), Some(parameters)) = (
        edge,
        json.get_mut("parameters").and_then(Value::as_object_mut),
    ) {
        parameters.insert(key.to_string(), Value::from(edge));
    }
}

/// The height of the bottom edge of the opening `json` of the height `height` above the
/// floor of its wall `host_json` (the z of its axis): the stored value of the fixed edge
/// measured from the reference, less the height at the anchor at the top. `bottom_keys` name
/// the field of the bottom edge. `None` if a value is missing or the reference is none.
pub(super) fn bottom_above_floor(
    snapshot: &ProjectSnapshot,
    host_json: &Value,
    json: &Value,
    height: f64,
    bottom_keys: &[&str],
) -> Option<f64> {
    let parameters = json.get("parameters")?;
    let edge = if anchored_at_top(json) {
        head_height(json)? - height
    } else {
        bottom_keys
            .iter()
            .find_map(|key| number_field(parameters, key))?
    };
    let floor = wall_axis(host_json)?[0][2];
    let reference = match HeightReference::of(json)? {
        HeightReference::WallBase => 0.0,
        HeightReference::SlabTop => {
            slab_below(snapshot, host_json, json).map_or(0.0, |slab| slab.top - floor)
        }
        HeightReference::ProjectZero => -floor,
        HeightReference::Storey => {
            let base_storey = host_json
                .get("references")
                .and_then(|references| string_field(references, "baseStorey"));
            snapshot
                .storeys()
                .iter()
                .find(|storey| Some(storey.id()) == base_storey)
                .map_or(0.0, |storey| storey.elevation() - floor)
        }
    };
    Some(round_coordinate(edge + reference))
}

/// „In Wand einpassen“ (#347) for the height of the opening `json` in its wall `host_json`
/// of the height `wall_height`: its bottom edge above the floor of the wall is shifted into
/// `0 ..= wall_height`, and the height is shrunk to the wall only where the opening is taller
/// than it, from the floor. The anchor stays: the value is written at the fixed edge,
/// `headHeight` with the anchor at the top, else the field of the bottom edge, measured from
/// the reference as before. `None` if a value or the reference is unreadable.
pub(crate) fn fit_into_height(
    snapshot: &ProjectSnapshot,
    host_json: &Value,
    json: &mut Value,
    wall_height: f64,
) -> Option<()> {
    let height = number_field(json.pointer("/parameters/opening")?, "height")?;
    let bottom = bottom_above_floor(snapshot, host_json, json, height, &BOTTOM_KEYS)?;
    let at_top = anchored_at_top(json);
    let parameters = json.get("parameters")?;
    let bottom_key = BOTTOM_KEYS
        .into_iter()
        .find(|key| number_field(parameters, key).is_some());
    let edge = if at_top {
        head_height(json)? - height
    } else {
        number_field(parameters, bottom_key?)?
    };
    let reference = bottom - edge;
    let [new_bottom, new_height] = if height >= wall_height {
        [0.0, wall_height]
    } else {
        [bottom.clamp(0.0, wall_height - height), height]
    };
    let parameters = json.get_mut("parameters")?.as_object_mut()?;
    let put = |parent: &mut serde_json::Map<String, Value>, key: &str, value: f64| {
        let value = round_coordinate(value);
        if parent
            .get(key)
            .and_then(Value::as_f64)
            .is_none_or(|old| (old - value).abs() > 1e-9)
        {
            parent.insert(key.to_string(), Value::from(value));
        }
    };
    if let Some(opening) = parameters.get_mut("opening").and_then(Value::as_object_mut) {
        put(opening, "height", new_height);
    }
    if at_top {
        put(parameters, HEAD_HEIGHT, new_bottom + new_height - reference);
    } else {
        put(parameters, bottom_key?, new_bottom - reference);
    }
    Some(())
}
