//! Der Standardsatz an Fenster- und Türtypen eines neuen Projekts (#346): drei Fenstertypen
//! F01–F03 und drei Türtypen T01–T03 als Daten. Ein Typ ist ein Name mit den Werten, die ein
//! Fenster bzw. eine Tür von ihm übernimmt; die Werte stehen als Einstellungen mit den
//! Schlüsseln der Feldtabelle da und gehen durch dieselbe Schreibfunktion wie ein Wert, den
//! ein Nutzer im Editor einträgt (`types::write_type_value`), so liegen sie in der Form in der
//! Datei, in der Fenster und Tür sie lesen. Maße (Breite, Höhe) und Höhe gehören nach Spec
//! zum Fenster, nicht zum Typ: „80/200“ im Namen ist die übliche Größe.

use serde_json::{Value, json};

use super::types::write_type_value;
use crate::component_kind::ComponentKind;
use crate::id_counters::IdAssignment;
use crate::object_parameters::{ParameterSetting, ParameterValue};

fn number(key: &str, value: f64) -> ParameterSetting {
    ParameterSetting::number(key, value)
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

fn switch(key: &str, on: bool) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Switch(on)),
    }
}

/// The table `key` with a row per `[position, width]` of a bar (mullion or transom).
fn bars(key: &str, bars: &[[f64; 2]]) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Rows(
            bars.iter()
                .map(|&[position, width]| {
                    vec![number("position", position), number("width", width)]
                })
                .collect(),
        )),
    }
}

/// The table `division.fields` with a row per field, `[operation, hinge]`; `""` for no hinge.
fn division_fields(fields: &[[&str; 2]]) -> ParameterSetting {
    let cell = |key: &str, value: &str| ParameterSetting {
        key: key.to_string(),
        value: (!value.is_empty()).then(|| ParameterValue::Text(value.to_string())),
    };
    ParameterSetting {
        key: "division.fields".to_string(),
        value: Some(ParameterValue::Rows(
            fields
                .iter()
                .map(|&[operation, hinge]| vec![cell("operation", operation), cell("hinge", hinge)])
                .collect(),
        )),
    }
}

/// The Window Types of the standard set: name and values, the glazing of `glass`.
fn window_types(glass: &str) -> [(&'static str, Vec<ParameterSetting>); 3] {
    let sills = || {
        vec![
            switch("sillExterior", true),
            number("sillExterior.projection", 0.05),
            switch("sillInterior", true),
            number("sillInterior.projection", 0.03),
        ]
    };
    let frame = |width: f64| vec![number("frame.width", width), number("frame.depth", 0.08)];
    let glazing = |thickness: f64| {
        vec![
            number("glazing.thickness", thickness),
            number("glazing.panes", 2.0),
            text("glazing.materialRef", glass),
        ]
    };
    [
        (
            "Holz-Metall 1-flüglig",
            [
                frame(0.07),
                glazing(0.028),
                sills(),
                vec![
                    switch("division", true),
                    division_fields(&[["tiltTurn", "left"]]),
                ],
            ]
            .concat(),
        ),
        (
            "Holz-Metall 2-flüglig",
            [
                frame(0.07),
                glazing(0.028),
                sills(),
                vec![
                    switch("division", true),
                    bars("division.mullions", &[[0.6, 0.08]]),
                    division_fields(&[["turn", "left"], ["tiltTurn", "right"]]),
                ],
            ]
            .concat(),
        ),
        ("Festverglasung", [frame(0.05), glazing(0.032)].concat()),
    ]
}

/// The Door Types of the standard set: name and values, the leaf of the glass door of `glass`.
fn door_types(glass: &str) -> [(&'static str, Vec<ParameterSetting>); 3] {
    let door = |leaf: &str, thickness: f64, frame: &str, frame_width: f64| {
        vec![
            text("doorKind", "single"),
            text("leaf.kind", leaf),
            number("leaf.thickness", thickness),
            text("doorFrame.kind", frame),
            number("doorFrame.width", frame_width),
            number("undercut", 0.01),
            switch("handle", true),
        ]
    };
    [
        ("Innentür 80/200", door("plain", 0.04, "wraparound", 0.05)),
        (
            "Wohnungseingang 90/210",
            door("plain", 0.068, "block", 0.07),
        ),
        (
            "Glastür",
            [
                door("allGlass", 0.012, "block", 0.04),
                vec![text("leaf.materialRef", glass)],
            ]
            .concat(),
        ),
    ]
}

/// The entries of the standard set for the window or door `kind`, with IDs of `prefix` from
/// `ids` and the codes `F01`–`F03` or `T01`–`T03`; their glass is the Building Material
/// `glass`.
pub(crate) fn standard_types(
    kind: &ComponentKind,
    prefix: &str,
    glass: &str,
    ids: &mut IdAssignment<'_>,
) -> Vec<Value> {
    let (letter, types) = match kind {
        ComponentKind::Door => ('T', door_types(glass)),
        _ => ('F', window_types(glass)),
    };
    types
        .into_iter()
        .enumerate()
        .map(|(index, (name, settings))| {
            let mut entry = json!({
                "id": ids.next_id(prefix),
                "code": format!("{letter}{:02}", index + 1),
                "name": name,
                "values": {}
            });
            for setting in &settings {
                write_type_value(kind, &mut entry, setting);
            }
            entry
        })
        .collect()
}
