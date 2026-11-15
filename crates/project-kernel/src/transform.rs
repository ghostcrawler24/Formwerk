//! „Transformieren“ (`TransformObjects`): components with an axis in the project's
//! coordinate frame, a slab with its outline (and cut-outs) in the same way (#306), go through one [`Transformation`] in plan, e.g. „Drehen“. Only x and y of
//! each axis point change, rounded to 1e-9 m; everything else in their records stays as it
//! was, fields the kernel does not know, their order and the arc angle included. Subblocks
//! lie in the coordinate frame of their host, so they go along without a change to their
//! records. As with „Verschieben“ (`moving.rs`), a wall that is transformed without a wall it
//! is connected to loses that connection, in both walls, an L corner and a T joint alike;
//! connections among the transformed walls stay.
//!
//! „Erhöhen“ ([`Transformation::Raise`]) leaves the plan as it is: it changes
//! `parameters.baseOffset` and the z of the axis instead, and every connection stays.
//!
//! A new transformation is one more variant of [`Transformation`] with its wording, its
//! point mapping, whether it is the identity and what it is applied `n` times over.
//!
//! Copies (#147): with [`ObjectTransform::copies`] `n` ≥ 1 the components stay as they are,
//! and `n` copies of them are written instead, copy `i` as the transformation applied `i`
//! times leaves them (a mirroring at most once). Each component goes with its Subblocks,
//! each with a new ID through `id-counters.json` (see `component_copies.rs`); connections
//! among the components go over to the copies of the same round, so no copy is connected
//! to an original.
//!
//! „Spiegeln“ (#145) changes more than x and y: it also reverses each axis, swaps the ends
//! of the connections and counts the openings of a mirrored wall from its new start.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::component::placement::{
    CoordinateFrame, has_plan_points, plan_directions_mut, plan_points_mut, turn_bulges,
};
use crate::component_copies::copy_round;
use crate::component_list::listed_components;
use crate::connection::RecordEdits;
use crate::id_counters::IdAssignment;
use crate::numerical_interpretation::{json_number, round_coordinate, wall_axis_length};
use crate::side_surfaces::swap_start_and_end;
use crate::writing::format_project_record;
use crate::{ChangedRecord, Object3d, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// Input of `TransformObjects`: which components, how, and into how many copies.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectTransform {
    /// The 3D Objects to transform, at least one; a Subblock listed with its host drops out.
    pub entity_ids: Vec<String>,
    /// What happens to them in plan.
    pub transformation: Transformation,
    /// 0 transforms the components themselves; `n` ≥ 1 leaves them as they are and writes
    /// `n` copies of them instead, copy `i` with the transformation applied `i` times. A
    /// mirroring has at most one copy.
    pub copies: u32,
}

/// A transformation of `TransformObjects` in plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Transformation {
    /// „Verschieben“: by `offset`, `[dx, dy]` in metres, like `MoveObjects`, e.g. for a copy
    /// while moving. No offset changes nothing.
    Move { offset: [f64; 2] },
    /// „Drehen“: about `centre`, `[x, y]` in metres, by `angle` degrees counter-clockwise.
    /// A multiple of 360° changes nothing.
    Rotate { centre: [f64; 2], angle: f64 },
    /// „Erhöhen“: by `difference` metres up, down if negative; `parameters.baseOffset` and the
    /// z of the axis change by it, x and y stay, so every connection stays. 0 changes nothing.
    Raise { difference: f64 },
    /// „Spiegeln“: at the line through the two points of `axis`, `[[x, y]; 2]` in metres,
    /// which must differ. Start and end of each axis swap, and with them the connections and
    /// where the windows and doors of a wall count from (`mirror_records`).
    Mirror { axis: [[f64; 2]; 2] },
}

/// How the messages of a transformation name it, e.g. „rotating needs …“.
struct Wording {
    /// e.g. „rotating“.
    gerund: &'static str,
    /// e.g. „rotates“.
    third_person: &'static str,
    /// e.g. „rotate“.
    infinitive: &'static str,
}

impl Transformation {
    fn wording(&self) -> Wording {
        match self {
            Self::Move { .. } => Wording {
                gerund: "moving",
                third_person: "moves",
                infinitive: "move",
            },
            Self::Rotate { .. } => Wording {
                gerund: "rotating",
                third_person: "rotates",
                infinitive: "rotate",
            },
            Self::Raise { .. } => Wording {
                gerund: "raising",
                third_person: "is raised",
                infinitive: "raise",
            },
            Self::Mirror { .. } => Wording {
                gerund: "mirroring",
                third_person: "mirrors",
                infinitive: "mirror",
            },
        }
    }

    /// Whether it leaves every point where it is, so the change has no record.
    fn is_identity(&self) -> bool {
        match *self {
            Self::Move { offset } => offset == [0.0, 0.0],
            Self::Rotate { angle, .. } => angle.rem_euclid(360.0) == 0.0,
            Self::Raise { difference } => difference == 0.0,
            Self::Mirror { .. } => false,
        }
    }

    /// Where the point `[x, y]` in plan goes, not rounded.
    fn plan_point(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        match *self {
            Self::Move { offset: [dx, dy] } => [x + dx, y + dy],
            Self::Rotate {
                centre: [centre_x, centre_y],
                angle,
            } => {
                let (sin, cos) = angle.to_radians().sin_cos();
                let (dx, dy) = (x - centre_x, y - centre_y);
                [
                    centre_x + dx * cos - dy * sin,
                    centre_y + dx * sin + dy * cos,
                ]
            }
            Self::Raise { .. } => [x, y],
            Self::Mirror { axis } => mirrored_point(axis, [x, y]),
        }
    }

    /// It applied `count` times over, for copy `count` of a row: the offset, the angle or the
    /// height difference that many times. A mirroring has at most one copy and stays as it is.
    fn times(&self, count: u32) -> Self {
        let count = f64::from(count);
        match *self {
            Self::Move { offset: [dx, dy] } => Self::Move {
                offset: [dx * count, dy * count],
            },
            Self::Rotate { centre, angle } => Self::Rotate {
                centre,
                angle: angle * count,
            },
            Self::Raise { difference } => Self::Raise {
                difference: difference * count,
            },
            Self::Mirror { axis } => Self::Mirror { axis },
        }
    }
}

/// The IDs `transform` gives out and the records it writes. Without copies, those of its
/// components transformed, then those of the walls that lose a connection to a transformed
/// wall because they stay where they are; none for a transformation that leaves everything
/// where it is. With `n` copies, those of the copies (see [`copy_components`]) and
/// `id-counters.json`, the originals as they were. An empty list, an ID that is no 3D
/// Object, a Subblock without its host, a component without an axis in the project's
/// coordinate frame and more than one mirrored copy are a
/// [`ProjectKernelError::InvalidChange`] naming the reason. A coordinate that is not finite
/// afterwards is written as `null`, which validation blocks.
pub(crate) fn transform_objects(
    snapshot: &ProjectSnapshot,
    transform: &ObjectTransform,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let ObjectTransform {
        entity_ids,
        transformation,
        copies,
    } = transform;
    let wording = transformation.wording();
    if entity_ids.is_empty() {
        return Err(ProjectKernelError::invalid_change(format!(
            "{} needs at least one 3D Object",
            wording.gerund
        )));
    }
    let listed = listed_components(snapshot, entity_ids, wording.third_person)?;
    if let Transformation::Mirror { axis: [from, to] } = transformation {
        if from == to {
            return Err(ProjectKernelError::invalid_change(
                "mirroring needs an axis through two different points",
            ));
        }
        if *copies > 1 {
            return Err(ProjectKernelError::invalid_change(
                "mirroring makes at most one copy",
            ));
        }
    }
    let components = components(snapshot, listed, transformation)?;

    if *copies > 0 {
        return Ok(copy_components(
            snapshot,
            transformation,
            &components,
            *copies,
        ));
    }
    if transformation.is_identity() {
        return Ok((Vec::new(), Vec::new()));
    }
    Ok((
        Vec::new(),
        transformed(snapshot, transformation, &components).into_changed_records(),
    ))
}

/// `listed` (see [`listed_components`]) as the components of `transformation`. A component
/// without an axis in the project's coordinate frame and, for „Erhöhen“, one without
/// `parameters` are a [`ProjectKernelError::InvalidChange`] naming it.
fn components<'a>(
    snapshot: &ProjectSnapshot,
    listed: Vec<&'a Object3d>,
    transformation: &Transformation,
) -> Result<Vec<&'a Object3d>, ProjectKernelError> {
    let wording = transformation.wording();
    for object in &listed {
        let json = snapshot
            .record(object.record_path())
            .and_then(ProjectRecord::json);
        let frame = json.and_then(CoordinateFrame::of);
        // The axis of a wall or the outline of a slab (#306).
        let on_plan = json.is_some_and(has_plan_points);
        // „Erhöhen“ changes `parameters.baseOffset` as well, so it needs them.
        let parameters = json
            .and_then(|json| json.get("parameters"))
            .and_then(Value::as_object);
        let raised = matches!(transformation, Transformation::Raise { .. });
        if frame != Some(CoordinateFrame::Project) || !on_plan || (raised && parameters.is_none()) {
            return Err(ProjectKernelError::invalid_change(format!(
                "{} has no axis in plan to {}",
                object.id(),
                wording.infinitive
            )));
        }
    }
    Ok(listed)
}

/// The records of `components` gone through `transformation`, and of the walls that lose a
/// connection to one of them because they stay where they are; nothing edited for a
/// transformation that leaves everything where it is.
fn transformed<'a>(
    snapshot: &'a ProjectSnapshot,
    transformation: &Transformation,
    components: &[&Object3d],
) -> RecordEdits<'a> {
    let mut edits = RecordEdits::new(snapshot);
    if transformation.is_identity() {
        return edits;
    }
    if let Transformation::Raise { difference } = *transformation {
        for component in components {
            if let Some(record) = edits.object_mut(component.id()) {
                raise_record(record, difference);
            }
        }
        // The plan stays as it was, and with it every connection.
        return edits;
    }
    for component in components {
        if let Some(record) = edits.object_mut(component.id()) {
            for point in plan_points_mut(record) {
                transform_point(transformation, point);
            }
            for direction in plan_directions_mut(record) {
                transform_direction(transformation, direction);
            }
        }
    }

    let transformed_ids = components
        .iter()
        .map(|component| component.id())
        .collect::<BTreeSet<_>>();
    edits.dissolve_connections(transformed_ids.iter().copied(), |_, partner| {
        !transformed_ids.contains(partner.wall_id.as_str())
    });
    edits.dissolve_tees(transformed_ids.iter().copied(), |end, through| {
        !(transformed_ids.contains(end.wall_id.as_str()) && transformed_ids.contains(through))
    });
    if let Transformation::Mirror { .. } = transformation {
        mirror_records(snapshot, &mut edits, &transformed_ids);
    }
    edits
}

/// `copies` rounds of copies of `components` (see `component_copies.rs`): the copies of
/// round `i` are the components as `transformation` applied `i` times leaves them, each
/// Block with its Subblocks and a new ID, connected among themselves as the originals are
/// and to nothing else. The IDs round by round in the order of `components`, each Block
/// before its Subblocks, and the records of the copies in that order, then
/// `id-counters.json`.
fn copy_components(
    snapshot: &ProjectSnapshot,
    transformation: &Transformation,
    components: &[&Object3d],
    copies: u32,
) -> (Vec<String>, Vec<ChangedRecord>) {
    let mut ids = IdAssignment::new(snapshot);
    let mut new_ids = Vec::new();
    let mut records = Vec::new();
    for round in 1..=copies {
        let edits = transformed(snapshot, &transformation.times(round), components);
        for copy in copy_round(snapshot, components, &mut ids, |object| {
            edits.object(object.id()).cloned()
        }) {
            records.push(ChangedRecord::new(
                snapshot,
                copy.path,
                Some(format_project_record(&copy.json)),
            ));
            new_ids.push(copy.id);
        }
    }
    records.extend(ids.changed_record());
    (new_ids, records)
}

/// Gives the axis point `point`, `[x, y, z]`, its new x and y, rounded; z stays. A point
/// without readable x and y stays as it is, for validation to report.
fn transform_point(transformation: &Transformation, point: &mut [Value]) {
    let (Some(x), Some(y)) = (
        point.first().and_then(Value::as_f64),
        point.get(1).and_then(Value::as_f64),
    ) else {
        return;
    };
    let [new_x, new_y] = transformation.plan_point([x, y]);
    point[0] = json_number(round_coordinate(new_x));
    point[1] = json_number(round_coordinate(new_y));
}

/// Turns the direction `direction`, `[dx, dy]` of a slope arrow (#314), as `transformation`
/// turns the plan, rounded: a rotation by its angle, a mirroring at its axis; a move leaves
/// it. A direction without readable dx and dy stays as it is, for validation to report.
fn transform_direction(transformation: &Transformation, direction: &mut [Value]) {
    let (Some(dx), Some(dy)) = (
        direction.first().and_then(Value::as_f64),
        direction.get(1).and_then(Value::as_f64),
    ) else {
        return;
    };
    let [origin_x, origin_y] = transformation.plan_point([0.0, 0.0]);
    let [x, y] = transformation.plan_point([dx, dy]);
    direction[0] = json_number(round_coordinate(x - origin_x));
    direction[1] = json_number(round_coordinate(y - origin_y));
}

/// Raises the record `json` of a component by `difference` metres: `parameters.baseOffset`
/// (0 when missing, then added at the end) and the z of every axis point change by it,
/// rounded to 1e-9 m, so z stays the elevation of the Base Storey plus the offset. A z or an
/// offset that is no number stays as it is, for validation to report. `None` without
/// `parameters` or an axis.
fn raise_record(json: &mut Value, difference: f64) -> Option<()> {
    let parameters = json.get_mut("parameters")?.as_object_mut()?;
    if let Some(offset) = parameters
        .get("baseOffset")
        .map_or(Some(0.0), Value::as_f64)
    {
        parameters.insert(
            "baseOffset".to_string(),
            json_number(round_coordinate(offset + difference)),
        );
    }
    let axis = json.pointer_mut("/placement/axis")?.as_array_mut()?;
    for z in axis.iter_mut().filter_map(|point| point.get_mut(2)) {
        if let Some(before) = z.as_f64() {
            *z = json_number(round_coordinate(before + difference));
        }
    }
    Some(())
}

/// Where `point` goes when mirrored at the line through the two points of `axis`, which
/// differ, not rounded.
fn mirrored_point([[from_x, from_y], [to_x, to_y]]: [[f64; 2]; 2], [x, y]: [f64; 2]) -> [f64; 2] {
    let (direction_x, direction_y) = (to_x - from_x, to_y - from_y);
    let along = ((x - from_x) * direction_x + (y - from_y) * direction_y)
        / (direction_x * direction_x + direction_y * direction_y);
    let (foot_x, foot_y) = (from_x + along * direction_x, from_y + along * direction_y);
    [2.0 * foot_x - x, 2.0 * foot_y - y]
}

/// What „Spiegeln“ does to the records of the mirrored components `mirrored` beyond their
/// axis points, once the connections to walls that stay have dissolved: start and end of
/// each axis swap places, so that the left side becomes the right one twice over and the
/// Reference Side, the order of the layers and the sign of the arc angle stay valid for the
/// mirror image; every connection swaps its ends along, in both walls, so it stays at the
/// same physical end; the Surfaces of the sides `start` and `end` swap along, while `left`
/// and `right` stay with their layers (#187); and each window or door hosted by a mirrored
/// wall counts `parameters.opening.centerDistanceAlongHost` from the new start, the length
/// of the axis minus the old distance, rounded to 1e-9 m. An opening without a readable
/// centre stays as it is, for validation to report.
fn mirror_records(snapshot: &ProjectSnapshot, edits: &mut RecordEdits, mirrored: &BTreeSet<&str>) {
    for id in mirrored {
        if let Some(axis) = edits
            .object_mut(id)
            .and_then(|record| record.pointer_mut("/placement/axis"))
            .and_then(Value::as_array_mut)
        {
            axis.reverse();
        }
        if let Some(record) = edits.object_mut(id) {
            swap_start_and_end(record);
            // A slab keeps the order of its points, so its pieces keep their numbers; its
            // arcs bulge to the other side.
            turn_bulges(record);
        }
    }
    edits.swap_ends(mirrored);

    for opening in snapshot.objects().iter().filter(|object| {
        object
            .host_reference()
            .is_some_and(|host| mirrored.contains(host))
    }) {
        let Some(length) = opening
            .host_reference()
            .and_then(|host| snapshot.first_object(host))
            .and_then(|host| snapshot.record(host.record_path()))
            .and_then(ProjectRecord::json)
            .and_then(wall_axis_length)
        else {
            continue;
        };
        let centre = "/parameters/opening/centerDistanceAlongHost";
        let Some(old) = snapshot
            .record(opening.record_path())
            .and_then(ProjectRecord::json)
            .and_then(|json| json.pointer(centre))
            .and_then(Value::as_f64)
        else {
            continue;
        };
        if let Some(distance) = edits
            .object_mut(opening.id())
            .and_then(|json| json.pointer_mut(centre))
        {
            *distance = json_number(round_coordinate(length - old));
        }
    }
}
