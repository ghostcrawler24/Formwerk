//! What mirroring does to a window or door, once for „Links/rechts spiegeln“ (#342) and for
//! „Spiegeln“ of its wall (#654): what counts from the left seen from outside or along the axis
//! of the wall changes sides. These are the hinge side of a door, the direction of a sliding
//! door (#442), which has no hinge, and the frame widths of the left and right side, the
//! mullions and the fields with their hinge of a window.
//!
//! When its wall is mirrored, the axis runs the other way as well: the opening counts from the
//! new start of the wall, and the corner of a corner window lies at the other end. What counts
//! across the axis (swing side, exterior side, installation position, the layer that wraps) is
//! mirrored already with the axis turned round, and so is the same on the left and on the right
//! (the angle of the reveal, an arch); the share of the active leaf, the cut-out of a leaf and
//! the pocket follow the hinge or the direction.
//!
//! The values mirrored are those the opening resolves to: one of its type becomes one of its
//! own, and goes again once it is that of the type, so mirroring twice gives back the file.

use serde_json::Value;

use crate::ProjectSnapshot;
use crate::component::door::fields::{HINGE_SIDE, SLIDE_TO, door_kind, side_of};
use crate::component::opening::typed::DoorKind;
use crate::component::types;
use crate::component::window::fields::{mirrored_corner_values, mirrored_values};
use crate::component_kind::ComponentKind;
use crate::numerical_interpretation::{json_number, round_coordinate, wall_axis_length};

/// Mirrors the window or door `json`, which has all its own values, left to right in its place
/// in the wall.
pub(crate) fn mirror(snapshot: &ProjectSnapshot, json: &mut Value) {
    let values = {
        let resolved = types::with_type(snapshot, json);
        match ComponentKind::of_record(json) {
            ComponentKind::Window => mirrored_values(&resolved),
            ComponentKind::Door => {
                let key = side_that_mirrors(&resolved);
                let side = match side_of(key, &resolved) {
                    "right" => "left",
                    _ => "right",
                };
                vec![(key, Some(Value::from(side)))]
            }
            _ => Vec::new(),
        }
    };
    set_values(snapshot, json, values);
}

/// The side of the door `resolved`, with the values of its type, that mirroring swaps: the
/// direction of a sliding door, else the hinge side.
pub(crate) fn side_that_mirrors(resolved: &Value) -> &'static str {
    if door_kind(resolved) == DoorKind::Sliding {
        SLIDE_TO
    } else {
        HINGE_SIDE
    }
}

/// The opening `values`, a record of `snapshot` with all its own values, once its host wall
/// `host` is mirrored: mirrored itself, its centre from the new start of the wall, the length of
/// the axis minus the old distance, rounded to 1e-9 m, and its corner at the other end. `None`
/// without a readable centre or axis, for validation to report.
pub(super) fn mirrored_in_host(
    snapshot: &ProjectSnapshot,
    values: &Value,
    host: &Value,
) -> Option<Value> {
    let length = wall_axis_length(host)?;
    let centre = "/parameters/opening/centerDistanceAlongHost";
    let old = values.pointer(centre)?.as_f64()?;
    let mut mirrored = values.clone();
    *mirrored.pointer_mut(centre)? = json_number(round_coordinate(length - old));
    mirror(snapshot, &mut mirrored);
    if ComponentKind::of_record(values) == ComponentKind::Window {
        set_values(snapshot, &mut mirrored, mirrored_corner_values(values));
    }
    Some(mirrored)
}

/// Gives the opening `json` the mirrored `values`, those it has first: a side without a value
/// loses its own only then, so that the object they stand in stays.
fn set_values(
    snapshot: &ProjectSnapshot,
    json: &mut Value,
    mut values: Vec<(&'static str, Option<Value>)>,
) {
    values.sort_by_key(|(_, value)| value.is_none());
    for (key, value) in values {
        types::set_resolved(snapshot, json, key, value);
    }
}
