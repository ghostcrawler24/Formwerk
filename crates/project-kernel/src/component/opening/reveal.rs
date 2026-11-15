//! Die Laibung einer Öffnung (#343): the reveal of a window or door in `parameters.reveal`,
//! read typed as [`OpeningReveal`] for the geometry, and its check against the wall: a rebate
//! less than the outer layer, a wrapped layer the wall has. The fields stand in `fields.rs`
//! ([`reveal_fields`]), with their bounds.

use serde_json::Value;

use super::fields::{REVEAL_ANGLES, reveal_fields};
use super::typed::WallSide;
use crate::derivation::{WallLayer, wall_layers};
use crate::object_parameters::{ParameterBound, ParameterDefinition};
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;
use crate::{ProjectRecord, ProjectSnapshot};

/// The reveal of a window or door as the kernel interprets its Project Record: straight (all
/// angles 0, no rebate, no wrapped layer) where the record names none.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OpeningReveal {
    interior_angle: f64,
    exterior_angle: f64,
    head_angle: f64,
    sill_angle: f64,
    rebate_depth: f64,
    wrap_layer: Option<usize>,
}

impl OpeningReveal {
    /// The reveal of the opening `json`; a value that is no number reads as 0, a wrapped
    /// layer that is no whole number from 1 as none. Validation blocks both.
    pub(crate) fn of(json: &Value) -> Self {
        let number = |key: &str| {
            json.pointer(&format!("/parameters/reveal/{key}"))
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
        };
        let [interior_angle, exterior_angle, head_angle, sill_angle] = REVEAL_ANGLES.map(number);
        Self {
            interior_angle,
            exterior_angle,
            head_angle,
            sill_angle,
            rebate_depth: number("rebateDepth"),
            wrap_layer: json
                .pointer("/parameters/reveal/wrapLayer")
                .and_then(Value::as_f64)
                .filter(|layer| layer.fract() == 0.0 && *layer >= 1.0)
                .map(|layer| layer as usize - 1),
        }
    }

    /// Angle of the reveal at the sides inside the frame, from the square reveal (degrees): the
    /// hole widens towards the interior face by its tangent per metre on either side.
    pub fn interior_angle(&self) -> f64 {
        self.interior_angle
    }

    /// Angle of the reveal at the sides outside the frame, towards the exterior face (degrees).
    pub fn exterior_angle(&self) -> f64 {
        self.exterior_angle
    }

    /// Angle of the head (Sturz) inside the frame, rising towards the interior face (degrees).
    pub fn head_angle(&self) -> f64 {
        self.head_angle
    }

    /// Angle of the sill (Brüstung) inside the frame, falling towards the interior face
    /// (degrees).
    pub fn sill_angle(&self) -> f64 {
        self.sill_angle
    }

    /// Depth of the rebate (Maueranschlag, metres): how far the outer layer of the wall, the
    /// one on its exterior side, stands into the hole at the sides and the head; 0 for none.
    pub fn rebate_depth(&self) -> f64 {
        self.rebate_depth
    }

    /// Index of the layer of the wall wrapped round into the reveal up to the frame, from 0 at
    /// the left face (the record counts from 1); `None` for none.
    pub fn wrap_layer(&self) -> Option<usize> {
        self.wrap_layer
    }
}

/// The Validation Errors of the reveal of the opening `json` (`object_type` `id`), outside on
/// `exterior_side` of the wall `host_json`: a rebate not less than the thickness of the outer
/// layer of the wall, and a wrapped layer from 1 on that is no whole number up to the number of
/// its layers. The bounds of the fields themselves are checked with every field of the window
/// (`window/fields.rs::bound_errors`, #333). A wall whose layers are unreadable has its own
/// Validation Error, so the rebate and the wrapped layer are not checked against it.
pub(super) fn reveal_errors(
    snapshot: &ProjectSnapshot,
    record: &ProjectRecord,
    json: &Value,
    host_json: Option<&Value>,
    exterior_side: WallSide,
) -> Vec<ValidationDiagnostic> {
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let object_type = string_field(json, "type").unwrap_or("opening");
    let mut diagnostics = Vec::new();
    let mut error = |key: &str, rule: String| {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("{object_type} opening {id} parameters.reveal.{key} {rule}"),
        ));
    };
    let fields = reveal_fields();
    let value = |key: &str| json.pointer(&format!("/parameters/reveal/{key}"));
    let field = |key: &str| {
        fields
            .iter()
            .find(|field| field.definition.key == key)
            .map(|field| &field.definition)
            .expect("a field of the reveal")
    };
    let Some(layers) = host_json.and_then(|host| wall_layers(snapshot, host)) else {
        return diagnostics;
    };
    let outer = match exterior_side {
        WallSide::Left => layers.first(),
        WallSide::Right => layers.last(),
    }
    .map(WallLayer::thickness);
    if let (Some(depth), Some(outer)) = (value("rebateDepth").and_then(Value::as_f64), outer)
        && depth > 0.0
        && depth >= outer
    {
        error(
            "rebateDepth",
            format!("must be less than {outer}, the thickness of the outer layer of its wall"),
        );
    }
    if let Some(layer) = value("wrapLayer") {
        let layers = ParameterDefinition {
            max: Some(ParameterBound {
                value: layers.len() as f64,
                inclusive: true,
            }),
            ..field("wrapLayer").clone()
        };
        // Below 1 the bounds of the field say so already.
        if layer
            .as_f64()
            .is_some_and(|layer| layer >= 1.0 && !(layer.fract() == 0.0 && layers.allows(layer)))
        {
            error(
                "wrapLayer",
                format!(
                    "must be a whole number {}, a layer of its wall",
                    layers.bounds_text()
                ),
            );
        }
    }
    diagnostics
}
