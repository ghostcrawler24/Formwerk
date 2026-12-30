//! Where a 3D Object lies, read typed from its `placement` (#261). The axis of a wall and
//! its arc angle have their readers in `numerical_interpretation.rs`; where an opening sits
//! in its wall is [`super::opening`]'s.

use serde_json::Value;

use super::slab::outline::has_old_outline;

/// The coordinate frame of a 3D Object, `placement.coordinateFrame`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CoordinateFrame {
    /// `project`: the axis lies in project coordinates, e.g. of a wall.
    Project,
    /// `host`: the component sits in its host, e.g. a window in its wall.
    Host,
}

impl CoordinateFrame {
    /// The coordinate frame of the 3D Object record `json`; `None` without one or for any
    /// other text.
    pub(crate) fn of(json: &Value) -> Option<Self> {
        match json.pointer("/placement/coordinateFrame")?.as_str()? {
            "project" => Some(Self::Project),
            "host" => Some(Self::Host),
            _ => None,
        }
    }
}

/// Whether the 3D Object record `json` lies in plan on points the plan transformations
/// („Verschieben“, „Drehen“, „Spiegeln“ …) change: the axis of a wall, the Walking Line of a
/// stair (#604) or the outline of a slab (#306), also of a slab in the old format, which the
/// change writes as an outline first (US 78).
pub(crate) fn has_plan_points(json: &Value) -> bool {
    [
        "/placement/axis",
        "/placement/walkingLine",
        "/placement/outline",
    ]
    .iter()
    .any(|pointer| json.pointer(pointer).is_some_and(Value::is_array))
        || has_old_outline(json)
}

/// The points in plan of the 3D Object record `json`, `[x, y]` or `[x, y, z]`, for a plan
/// transformation to change in place: the points of `placement.axis`, of
/// `placement.walkingLine` (#604), of `placement.outline` and of every ring of `placement.cutouts` (#306), and the three points of a distorted cover
/// hatch, `parameters.coverHatchFrame` (#320), so that the hatch goes along with the slab, and
/// the start of every slope arrow `parameters.slopes[].start` (#314) and both ends of every
/// slope divider `parameters.slopeDividers[].from`/`to` (#315). An entry that is no list stays
/// out, for validation to report.
pub(crate) fn plan_points_mut(json: &mut Value) -> Vec<&mut Vec<Value>> {
    let mut points = Vec::new();
    let Some(record) = json.as_object_mut() else {
        return points;
    };
    for (key, value) in record.iter_mut() {
        match key.as_str() {
            "placement" => points.extend(placement_points_mut(value)),
            "parameters" => points.extend(parameter_points_mut(value)),
            _ => {}
        }
    }
    points
}

/// The points in plan of `parameters`, the `parameters` of a record: the three points of
/// `coverHatchFrame` (#320), the start of every slope arrow (#314) and both ends of every
/// slope divider (#315); see [`plan_points_mut`].
fn parameter_points_mut(parameters: &mut Value) -> Vec<&mut Vec<Value>> {
    let mut points = Vec::new();
    let Some(parameters) = parameters.as_object_mut() else {
        return points;
    };
    for (key, value) in parameters.iter_mut() {
        match key.as_str() {
            "coverHatchFrame" => points.extend(
                value
                    .as_array_mut()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_array_mut),
            ),
            "slopes" => points.extend(slope_fields_mut(Some(value), "start")),
            "slopeDividers" => points.extend(
                value
                    .as_array_mut()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_object_mut)
                    .flat_map(|divider| {
                        divider
                            .iter_mut()
                            .filter(|(end, _)| matches!(end.as_str(), "from" | "to"))
                            .filter_map(|(_, point)| point.as_array_mut())
                    }),
            ),
            _ => {}
        }
    }
    points
}

/// The points in plan of `placement`, the `placement` of a record; see [`plan_points_mut`].
fn placement_points_mut(placement: &mut Value) -> Vec<&mut Vec<Value>> {
    let mut points = Vec::new();
    let Some(placement) = placement.as_object_mut() else {
        return points;
    };
    for (key, value) in placement.iter_mut() {
        match key.as_str() {
            "axis" | "walkingLine" => points.extend(
                value
                    .as_array_mut()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_array_mut),
            ),
            "outline" => points.extend(ring_points_mut(value)),
            "cutouts" => {
                for ring in value.as_array_mut().into_iter().flatten() {
                    points.extend(ring_points_mut(ring));
                }
            }
            _ => {}
        }
    }
    points
}

/// The directions in plan of the 3D Object record `json`, `[dx, dy]`, for a plan
/// transformation to turn in place: `parameters.slopes[].direction` (#314). A move leaves
/// them; a rotation and a mirroring turn them like the points, but about no centre.
pub(crate) fn plan_directions_mut(json: &mut Value) -> Vec<&mut Vec<Value>> {
    slope_fields_mut(json.pointer_mut("/parameters/slopes"), "direction").collect()
}

/// The field `key` of every entry of `slopes`, the list `parameters.slopes`, that is a list.
fn slope_fields_mut<'a>(
    slopes: Option<&'a mut Value>,
    key: &'a str,
) -> impl Iterator<Item = &'a mut Vec<Value>> {
    slopes
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter_map(move |slope| slope.get_mut(key)?.as_array_mut())
}

/// The `point` of every entry of the ring `ring`, a list of `{ point, bulge }`.
fn ring_points_mut(ring: &mut Value) -> impl Iterator<Item = &mut Vec<Value>> {
    ring.as_array_mut()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.get_mut("point")?.as_array_mut())
}

/// Turns the bulge of every piece of `placement.outline` and of the rings of
/// `placement.cutouts` of the record `json` round, as a mirroring does: a mirror image of an
/// arc bulges to the other side. The points keep their order, so every piece keeps its number
/// (`edge-<n>`, `cutout-<k>-edge-<n>`). A straight piece (0) and a bulge that is no number
/// stay as they are.
pub(crate) fn turn_bulges(json: &mut Value) {
    let Some(placement) = json.get_mut("placement").and_then(Value::as_object_mut) else {
        return;
    };
    let mut rings = Vec::new();
    for (key, value) in placement.iter_mut() {
        match key.as_str() {
            "outline" => rings.push(value),
            "cutouts" => rings.extend(value.as_array_mut().into_iter().flatten()),
            _ => {}
        }
    }
    for entry in rings.into_iter().filter_map(Value::as_array_mut).flatten() {
        if let Some(bulge) = entry.get_mut("bulge") {
            if let Some(value) = bulge.as_f64().filter(|value| *value != 0.0) {
                *bulge = Value::from(-value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn mirroring_turns_the_bulges_of_the_outline_and_the_cutouts_and_leaves_straight_pieces() {
        let mut slab = json!({"placement": {
            "outline": [
                {"point": [0.0, 0.0], "bulge": 0.5},
                {"point": [4.0, 0.0], "bulge": 0.0},
                {"point": [4.0, 2.0], "bulge": -0.25}
            ],
            "cutouts": [[{"point": [1.0, 1.0], "bulge": 1.0}]]
        }});

        turn_bulges(&mut slab);

        assert_eq!(
            slab["placement"],
            json!({
                "outline": [
                    {"point": [0.0, 0.0], "bulge": -0.5},
                    {"point": [4.0, 0.0], "bulge": 0.0},
                    {"point": [4.0, 2.0], "bulge": 0.25}
                ],
                "cutouts": [[{"point": [1.0, 1.0], "bulge": -1.0}]]
            })
        );
    }

    #[test]
    fn the_plan_points_of_a_stair_are_those_of_its_walking_line() {
        let mut stair = json!({"placement": {"walkingLine": [[0.0, 0.0], [3.0, 0.0]]}});

        assert_eq!(plan_points_mut(&mut stair).len(), 2);
        assert!(has_plan_points(&stair));
    }

    #[test]
    fn the_plan_points_are_those_of_the_axis_the_outline_and_the_cutouts() {
        let mut slab = json!({"placement": {
            "outline": [{"point": [0.0, 0.0], "bulge": 0.0}, {"point": [1.0, 0.0], "bulge": 0.0}],
            "cutouts": [[{"point": [0.2, 0.2], "bulge": 0.0}], [{"point": [0.3, 0.3], "bulge": 0.0}]]
        }});

        assert_eq!(plan_points_mut(&mut slab).len(), 4);
        assert!(has_plan_points(&slab));
        assert!(!has_plan_points(&json!({"placement": {"cutouts": []}})));
    }
}
