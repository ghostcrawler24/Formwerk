//! Ausrichtung der Schnittschraffur (#182): `parameters.hatchOrientation` of a wall aligns
//! the hatch of its cut areas in plan `global`, at the project origin along x (the standard,
//! also without the field), or at the `element`, from the start of its axis along it, for an
//! arc along its chord. Any other value is a Validation Error; the wall then aligns globally.
//!
//! Since #195 each layer of an Assembly has its own `hatchOrientation` (missing = `global`).
//! The wall's field applies only with direct thickness (correction of 23.10.2026): at a wall
//! with Assembly each layer has its own and a field of the wall counts for nothing.

use serde_json::Value;

use crate::ProjectRecord;
use crate::component_kind::ComponentKind;
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;

/// Key of the orientation among the wall's parameters, `parameters.hatchOrientation`.
pub(crate) const HATCH_ORIENTATION: &str = "hatchOrientation";

/// How the cut hatch of a wall is aligned in plan (see the module).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HatchOrientation {
    /// At the project origin, the pattern's x along the project's x (`global`).
    #[default]
    Global,
    /// At the start of the wall's axis, the pattern's x along the axis, for an arc along its
    /// chord, and its y to the left of it (`element`). It moves, turns and mirrors with the
    /// axis.
    Element,
}

impl HatchOrientation {
    /// Both, in the order of the parameter list.
    pub const ALL: [Self; 2] = [Self::Global, Self::Element];

    /// The value in the record.
    pub fn key(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Element => "element",
        }
    }

    /// Label in the parameter list.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Global => "Global",
            Self::Element => "Am Element",
        }
    }

    fn of_key(key: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|orientation| orientation.key() == key)
    }
}

/// Where the hatch of a wall's cut areas lies in plan, by its [`HatchOrientation`]: the
/// origin of the pattern and its x and y axis as unit vectors, in project coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HatchFrame {
    pub origin: [f64; 2],
    pub x_axis: [f64; 2],
    pub y_axis: [f64; 2],
}

impl HatchFrame {
    /// At the project origin along the project's axes.
    pub(crate) const GLOBAL: Self = Self {
        origin: [0.0, 0.0],
        x_axis: [1.0, 0.0],
        y_axis: [0.0, 1.0],
    };

    /// The frame of a wall from `start` to `end` of its axis (for an arc its chord) aligned
    /// `orientation`: at the element from `start` along the chord, y to its left; global for
    /// `global` and for an axis without length.
    pub(crate) fn of(orientation: HatchOrientation, start: [f64; 2], end: [f64; 2]) -> Self {
        let along = [end[0] - start[0], end[1] - start[1]];
        let length = along[0].hypot(along[1]);
        match orientation {
            HatchOrientation::Element if length > 0.0 => {
                let x_axis = [along[0] / length, along[1] / length];
                Self {
                    origin: start,
                    x_axis,
                    y_axis: [-x_axis[1], x_axis[0]],
                }
            }
            _ => Self::GLOBAL,
        }
    }
}

/// The orientation of a layer of the wall with `parameters`: of the Assembly layer `layer` its
/// `hatchOrientation`, at a wall with direct thickness (`None`) the wall's, else global. A
/// value that is neither `global` nor `element` (a Validation Error) counts as missing.
pub(crate) fn layer_hatch_orientation(
    parameters: &Value,
    layer: Option<&Value>,
) -> HatchOrientation {
    string_field(layer.unwrap_or(parameters), HATCH_ORIENTATION)
        .and_then(HatchOrientation::of_key)
        .unwrap_or_default()
}

/// Whether `value`, the `hatchOrientation` of a wall or of an Assembly layer, is `global` or
/// `element`.
pub(crate) fn is_hatch_orientation(value: &Value) -> bool {
    value.as_str().and_then(HatchOrientation::of_key).is_some()
}

/// Requires `parameters.hatchOrientation` of a wall to be missing, `global` or `element`.
pub(crate) fn validate_wall_hatch_orientation(
    record: &ProjectRecord,
    json: &Value,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    if ComponentKind::of_record(json) != ComponentKind::Wall {
        return;
    }
    let Some(orientation) = json
        .get("parameters")
        .and_then(|parameters| parameters.get(HATCH_ORIENTATION))
    else {
        return;
    };
    if !is_hatch_orientation(orientation) {
        let id = string_field(json, "id").unwrap_or("<unknown>");
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("wall {id} parameters.{HATCH_ORIENTATION} must be global or element"),
        ));
    }
}
