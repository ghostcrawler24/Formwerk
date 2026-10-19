//! „Bezugsseite umschalten“: each wall named goes to the next Reference Side, `left` to
//! `center` to `right` and back to `left`. Its body stays where it is: the axis jumps across
//! to the new reference line, by half the thickness or the whole of it, rounded to 1e-9 m;
//! z and everything else in the record stay as they were. Hosted windows and doors are
//! placed along the axis, so they stay at their place in the body without a change to their
//! records. A connection (Verknüpfung) of a switched wall stays only where its ends still
//! meet, e.g. with a wall in line that is switched along; otherwise it dissolves, in both
//! walls.

use std::collections::BTreeMap;

use serde_json::{Number, Value};

use crate::connection::{RecordEdits, WallEndRef};
use crate::derivation::ReferenceSide;
use crate::numerical_interpretation::round_coordinate;
use crate::validation::CONNECTION_TOLERANCE;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot, derive_wall_parameters};

/// The records of the walls `wall_ids` with the next Reference Side and the axis on its new
/// reference line, a wall named twice switched once; after them those of the walls that lose
/// a connection to one of them. An empty list, an ID that is no wall, a wall without a
/// readable axis, thickness and Reference Side and one with an axis of length zero are a
/// [`ProjectKernelError::InvalidChange`] naming the ID. A coordinate that is not finite
/// afterwards is written as `null`, which validation blocks.
pub(crate) fn switch_reference_sides(
    snapshot: &ProjectSnapshot,
    wall_ids: &[String],
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    if wall_ids.is_empty() {
        return Err(invalid(
            "switching the Reference Side needs at least one wall".to_string(),
        ));
    }
    let walls = derive_wall_parameters(snapshot);
    let mut edits = RecordEdits::new(snapshot);
    // The axes in plan after the change, of the switched walls and of the others.
    let mut axes = walls
        .iter()
        .map(|wall| {
            let [[start_x, start_y, _], [end_x, end_y, _]] = wall.axis();
            (wall.entity_id(), [[start_x, start_y], [end_x, end_y]])
        })
        .collect::<BTreeMap<_, _>>();
    let mut switched = Vec::<&str>::new();
    for id in wall_ids {
        if switched.contains(&id.as_str()) {
            continue;
        }
        let Some(wall) = walls.iter().find(|wall| wall.entity_id() == id) else {
            return Err(invalid(match snapshot.first_object(id) {
                Some(object) if object.object_type() == "wall" => {
                    format!("wall {id} has no readable axis, thickness and Reference Side")
                }
                Some(_) => format!("{id} is no wall and has no Reference Side"),
                None => format!("{id} is no 3D Object of the project"),
            }));
        };
        let [[start_x, start_y], [end_x, end_y]] = axes[wall.entity_id()];
        let length = (end_x - start_x).hypot(end_y - start_y);
        if length == 0.0 || !length.is_finite() {
            return Err(invalid(format!(
                "wall {id} has an axis of length zero in plan and so no sides"
            )));
        }
        let side = wall.reference_side();
        let next = next_side(side);
        // The right long face lies where it was: as far across the new axis as the old.
        let shift = side.faces_across_axis(wall.thickness())[0]
            - next.faces_across_axis(wall.thickness())[0];
        // The unit vector to the left of the axis, looking from its start to its end point.
        let left = [-(end_y - start_y) / length, (end_x - start_x) / length];

        let json = edits
            .object_mut(id)
            .expect("a wall with parameters has a JSON record");
        let mut new_axis = [[0.0; 2]; 2];
        if let Some(axis) = json
            .pointer_mut("/placement/axis")
            .and_then(Value::as_array_mut)
        {
            for (point, new_point) in axis
                .iter_mut()
                .filter_map(Value::as_array_mut)
                .zip(&mut new_axis)
            {
                // x and y; z stays.
                for ((coordinate, across), new_coordinate) in
                    point.iter_mut().zip(left).zip(new_point.iter_mut())
                {
                    if let Some(value) = coordinate.as_f64() {
                        *new_coordinate = round_coordinate(value + across * shift);
                        *coordinate =
                            Number::from_f64(*new_coordinate).map_or(Value::Null, Value::Number);
                    }
                }
            }
        }
        if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) {
            // In its place, or added at the end.
            parameters.insert("referenceSide".into(), Value::from(side_key(next)));
        }
        axes.insert(wall.entity_id(), new_axis);
        switched.push(wall.entity_id());
    }

    for &wall_id in &switched {
        for (end, partner) in edits.connections(wall_id).iter() {
            let [x, y] = axes[wall_id][end.index()];
            // A partner that is no wall keeps the connection, which validation reports.
            let meets = axes
                .get(partner.wall_id.as_str())
                .is_none_or(|partner_axis| {
                    let [partner_x, partner_y] = partner_axis[partner.end.index()];
                    round_coordinate((partner_x - x).hypot(partner_y - y)) <= CONNECTION_TOLERANCE
                });
            if !meets {
                let own = WallEndRef {
                    wall_id: wall_id.to_string(),
                    end,
                };
                edits.disconnect(&own, partner);
            }
        }
    }
    Ok(edits.into_changed_records())
}

/// The Reference Side after `side`: `left`, `center`, `right`, then `left` again.
fn next_side(side: ReferenceSide) -> ReferenceSide {
    match side {
        ReferenceSide::Left => ReferenceSide::Center,
        ReferenceSide::Center => ReferenceSide::Right,
        ReferenceSide::Right => ReferenceSide::Left,
    }
}

/// The value of `side` in `parameters.referenceSide`.
fn side_key(side: ReferenceSide) -> &'static str {
    match side {
        ReferenceSide::Left => "left",
        ReferenceSide::Center => "center",
        ReferenceSide::Right => "right",
    }
}

fn invalid(reason: String) -> ProjectKernelError {
    ProjectKernelError::InvalidChange { reason }
}
