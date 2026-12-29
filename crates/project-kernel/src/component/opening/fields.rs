//! Felder, die Fenster und Tür teilen (#331): the rough opening (Rohbaumaß) in
//! `parameters.opening` and, since #333, the installation in the wall (gap and position in
//! its depth), as entries of the field table of each kind (see `window/fields.rs`).
//! The distance of its centre along the wall, `parameters.opening.centerDistanceAlongHost`,
//! is no parameter but its place in the wall, like the axis of a wall. The reveal
//! (`parameters.reveal`, #343) is shared too.

use std::sync::LazyLock;

use serde_json::Value;

use super::types::TYPE_REF;
use crate::cad_attributes::CadAttributeKind;
use crate::object_parameters::{
    ParameterBound, ParameterDefinition, ParameterGroup, ParameterKind, ParameterOption,
    ParameterValue,
};
use crate::parameter_schema::{InitialValue, SchemaField};

/// Installation gap (Einbaufuge) of an opening without one (metres).
const STANDARD_INSTALLATION_GAP: f64 = 0.01;

/// The width and the height of the rough opening, greater than zero, with the values of a
/// new opening `width` and `height` (metres).
pub(in crate::component) fn rough_opening_fields(width: f64, height: f64) -> Vec<SchemaField> {
    let greater_than_zero = Some(ParameterBound {
        value: 0.0,
        inclusive: false,
    });
    let length = |key: &str, label: &str, initial: f64| {
        SchemaField::new(ParameterDefinition {
            min: greater_than_zero,
            ..ParameterDefinition::new(
                key,
                label,
                ParameterGroup::Dimensions,
                ParameterKind::Length,
            )
        })
        .at(&format!("parameters.opening.{key}"))
        .initial(InitialValue::Value(ParameterValue::Number(initial)))
    };
    vec![
        length("width", "Breite", width),
        length("height", "Höhe", height),
    ]
}

/// The largest angle of a splayed reveal, head or sill (degrees).
pub(crate) const MAX_REVEAL_ANGLE: f64 = 60.0;

/// The keys of the angles of the reveal in `parameters.reveal`, in the order of the list.
pub(crate) const REVEAL_ANGLES: [&str; 4] =
    ["interiorAngle", "exteriorAngle", "headAngle", "sillAngle"];

/// Die Laibung (#343) in `parameters.reveal`, group *Laibung*: the angles of the splayed
/// reveal inside and outside and of the head and the sill, from 0 (straight) to
/// [`MAX_REVEAL_ANGLE`]; the depth of the rebate (Maueranschlag) by which the outer layer
/// stands into the hole, from 0; and the layer of the wall wrapped round into the reveal up to
/// the frame, from 1 counted from the left face like `referenceLayerBoundary`, none for none.
/// A window without them has a straight reveal; a new one leaves them out.
pub(in crate::component) fn reveal_fields() -> Vec<SchemaField> {
    let zero = ParameterValue::Number(0.0);
    let from = |value: f64| {
        Some(ParameterBound {
            value,
            inclusive: true,
        })
    };
    let field = |key: &str, label: &str, kind: ParameterKind| {
        ParameterDefinition::new(key, label, ParameterGroup::Reveal, kind)
    };
    let labels = [
        "Winkel innen",
        "Winkel außen",
        "Winkel Sturz",
        "Winkel Brüstung",
    ];
    let mut fields: Vec<SchemaField> = REVEAL_ANGLES
        .iter()
        .zip(labels)
        .map(|(key, label)| {
            SchemaField::new(ParameterDefinition {
                min: from(0.0),
                max: from(MAX_REVEAL_ANGLE),
                ..field(key, label, ParameterKind::Angle)
            })
            .at(&format!("parameters.reveal.{key}"))
            .standard(zero.clone())
        })
        .collect();
    fields.extend([
        SchemaField::new(ParameterDefinition {
            min: from(0.0),
            ..field("rebateDepth", "Anschlag", ParameterKind::Length)
        })
        .at("parameters.reveal.rebateDepth")
        .standard(zero),
        SchemaField::new(ParameterDefinition {
            min: from(1.0),
            optional: true,
            ..field("wrapLayer", "Umgeschlagene Schicht", ParameterKind::Integer)
        })
        .at("parameters.reveal.wrapLayer"),
    ]);
    fields
}

/// The installation in the wall (#333): the installation gap from zero,
/// `parameters.installationGap` (group Maße, standard 1 cm), by which the frame or the door
/// frame sits inside the rough opening on every side; the reference of the installation
/// position in the depth of the wall, `parameters.insetReference` (`exterior`, `interior`,
/// `center`, or `core` for the outside of the core layer; standard `center`), and the
/// distance of the frame from it into the wall, `parameters.insetOffset` (group Lage,
/// standard 0; from the middle towards the inside).
pub(in crate::component) fn installation_fields() -> [SchemaField; 3] {
    let gap = ParameterValue::Number(STANDARD_INSTALLATION_GAP);
    let center = ParameterValue::Text("center".to_string());
    let zero = ParameterValue::Number(0.0);
    [
        SchemaField::new(ParameterDefinition {
            min: Some(ParameterBound {
                value: 0.0,
                inclusive: true,
            }),
            ..ParameterDefinition::new(
                "installationGap",
                "Einbaufuge",
                ParameterGroup::Dimensions,
                ParameterKind::Length,
            )
        })
        .at("parameters.installationGap")
        .standard(gap.clone())
        .initial(InitialValue::Value(gap)),
        SchemaField::new(ParameterDefinition::new(
            "insetReference",
            "Einbauposition",
            ParameterGroup::Placement,
            ParameterKind::Choice(vec![
                ParameterOption::new("exterior", "Außen"),
                ParameterOption::new("interior", "Innen"),
                ParameterOption::new("center", "Mitte"),
                ParameterOption::new("core", "Kernschicht"),
            ]),
        ))
        .at("parameters.insetReference")
        .standard(center.clone())
        .initial(InitialValue::Value(center)),
        SchemaField::new(ParameterDefinition::new(
            "insetOffset",
            "Abstand zur Einbauposition",
            ParameterGroup::Placement,
            ParameterKind::Length,
        ))
        .at("parameters.insetOffset")
        .standard(zero.clone())
        .initial(InitialValue::Value(zero)),
    ]
}

/// The table of [`installation_fields`], built once for reading them (#496).
static INSTALLATION_FIELDS: LazyLock<[SchemaField; 3]> = LazyLock::new(installation_fields);

/// The type of the opening (#344), `references.typeRef`: a Window Type of a window (`kind`
/// [`CadAttributeKind::WindowType`]), a Door Type of a door, which it may lack (group
/// Aufbau, like the Assembly of a wall). Writing it is „Typ zuweisen“ (see
/// `opening/types.rs`).
pub(in crate::component) fn type_field(kind: CadAttributeKind) -> SchemaField {
    SchemaField::new(ParameterDefinition {
        optional: true,
        ..ParameterDefinition::new(
            TYPE_REF,
            "Typ",
            ParameterGroup::Structure,
            ParameterKind::CadAttribute(kind),
        )
    })
    .at(&format!("references.{TYPE_REF}"))
}

/// The installation gap of the opening `json`; its standard without one or for a value that
/// is no number.
pub(in crate::component) fn installation_gap(json: &Value) -> f64 {
    match INSTALLATION_FIELDS[0].read(json) {
        Some(ParameterValue::Number(gap)) => gap,
        _ => STANDARD_INSTALLATION_GAP,
    }
}

/// The reference of the installation position of the opening `json` and the distance of its
/// frame from it (see [`installation_fields`]).
pub(in crate::component) fn installation_position(json: &Value) -> (String, f64) {
    let [_, reference, offset] = &*INSTALLATION_FIELDS;
    let reference = match reference.read(json) {
        Some(ParameterValue::Text(reference)) => reference,
        _ => "center".to_string(),
    };
    let offset = match offset.read(json) {
        Some(ParameterValue::Number(offset)) => offset,
        _ => 0.0,
    };
    (reference, offset)
}
