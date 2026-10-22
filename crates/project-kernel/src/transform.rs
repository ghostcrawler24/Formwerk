//! „Transformieren“ (`TransformObjects`): components with an axis in the project's
//! coordinate frame go through one [`Transformation`] in plan, e.g. „Drehen“. Only x and y of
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
//! point mapping and whether it is the identity. The number of copies is part of the input
//! ([`ObjectTransform::copies`]); until copies come, only 0 is accepted.
//!
//! „Spiegeln“ (#145) changes more than x and y: it also reverses each axis, swaps the ends
//! of the connections and counts the openings of a mirrored wall from its new start.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::connection::RecordEdits;
use crate::numerical_interpretation::{json_number, round_coordinate, wall_axis_length};
use crate::{ChangedRecord, Object3d, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// Input of `TransformObjects`: which components, how, and into how many copies.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectTransform {
    /// The 3D Objects to transform, at least one; a Subblock listed with its host drops out.
    pub entity_ids: Vec<String>,
    /// What happens to them in plan.
    pub transformation: Transformation,
    /// 0 transforms the components themselves; copies (`n` ≥ 1) come later, and until then
    /// are an invalid change.
    pub copies: u32,
}

/// A transformation of `TransformObjects` in plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Transformation {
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
    /// e.g. „a rotation“.
    noun: &'static str,
}

impl Transformation {
    fn wording(&self) -> Wording {
        match self {
            Self::Rotate { .. } => Wording {
                gerund: "rotating",
                third_person: "rotates",
                infinitive: "rotate",
                noun: "a rotation",
            },
            Self::Raise { .. } => Wording {
                gerund: "raising",
                third_person: "is raised",
                infinitive: "raise",
                noun: "raising",
            },
            Self::Mirror { .. } => Wording {
                gerund: "mirroring",
                third_person: "mirrors",
                infinitive: "mirror",
                noun: "a mirroring",
            },
        }
    }

    /// Whether it leaves every point where it is, so the change has no record.
    fn is_identity(&self) -> bool {
        match *self {
            Self::Rotate { angle, .. } => angle.rem_euclid(360.0) == 0.0,
            Self::Raise { difference } => difference == 0.0,
            Self::Mirror { .. } => false,
        }
    }

    /// Where the point `[x, y]` in plan goes, not rounded.
    fn plan_point(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        match *self {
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
}

/// The IDs `transform` gives out (none without copies) and the records of `transform`
/// applied to its components, then those of the walls that lose
/// a connection to a transformed wall because they stay where they are; none for a
/// transformation that leaves everything where it is. An empty list, an ID that is no 3D
/// Object, a Subblock without its host, a component without an axis in the project's
/// coordinate frame and copies are a [`ProjectKernelError::InvalidChange`] naming the ID. A
/// coordinate that is not finite afterwards is written as `null`, which validation blocks.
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
    let objects = entity_ids
        .iter()
        .map(|id| {
            snapshot.first_object(id).ok_or_else(|| {
                ProjectKernelError::invalid_change(format!("{id} is no 3D Object of the project"))
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if matches!(transformation, Transformation::Mirror { axis: [from, to] } if from == to) {
        return Err(ProjectKernelError::invalid_change(
            "mirroring needs an axis through two different points",
        ));
    }
    if *copies != 0 {
        return Err(ProjectKernelError::invalid_change(format!(
            "copies of {} come later",
            wording.noun
        )));
    }

    let mut edits = RecordEdits::new(snapshot);
    let mut transformed_ids = Vec::<&str>::new();
    for object in objects {
        if transformed_ids.contains(&object.id()) {
            continue;
        }
        let json = snapshot.record(object.record_path()).and_then(ProjectRecord::json);
        let frame = json
            .and_then(|json| json.pointer("/placement/coordinateFrame"))
            .and_then(Value::as_str);
        if frame == Some("host") {
            if is_transformed_host(object, entity_ids) {
                continue;
            }
            let what = match object.host_reference() {
                Some(host) => format!("{} is a Subblock of {host}", object.id()),
                None => format!("{} is a Subblock", object.id()),
            };
            return Err(ProjectKernelError::invalid_change(format!(
                "{what} and {} only with its host",
                wording.third_person
            )));
        }
        let no_axis = || {
            ProjectKernelError::invalid_change(format!(
                "{} has no axis in plan to {}",
                object.id(),
                wording.infinitive
            ))
        };
        if frame != Some("project") {
            return Err(no_axis());
        }
        if transformation.is_identity() {
            transformed_ids.push(object.id());
            continue;
        }
        if let Transformation::Raise { difference } = *transformation {
            let record = edits.object_mut(object.id()).ok_or_else(no_axis)?;
            raise_record(record, difference).ok_or_else(no_axis)?;
            transformed_ids.push(object.id());
            continue;
        }
        let Some(axis) = edits
            .object_mut(object.id())
            .and_then(|record| record.pointer_mut("/placement/axis"))
            .and_then(Value::as_array_mut)
        else {
            return Err(no_axis());
        };
        for point in axis.iter_mut().filter_map(Value::as_array_mut) {
            transform_point(transformation, point);
        }
        transformed_ids.push(object.id());
    }
    if transformation.is_identity() {
        return Ok((Vec::new(), Vec::new()));
    }
    if let Transformation::Raise { .. } = transformation {
        // The plan stays as it was, and with it every connection.
        return Ok((Vec::new(), edits.into_changed_records()));
    }

    let transformed_ids = transformed_ids.into_iter().collect::<BTreeSet<_>>();
    edits.dissolve_connections(transformed_ids.iter().copied(), |_, partner| {
        !transformed_ids.contains(partner.wall_id.as_str())
    });
    edits.dissolve_tees(transformed_ids.iter().copied(), |end, through| {
        !(transformed_ids.contains(end.wall_id.as_str()) && transformed_ids.contains(through))
    });
    if let Transformation::Mirror { .. } = transformation {
        mirror_records(snapshot, &mut edits, &transformed_ids);
    }
    // Copies will give out new IDs here.
    Ok((Vec::new(), edits.into_changed_records()))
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

/// Raises the record `json` of a component by `difference` metres: `parameters.baseOffset`
/// (0 when missing, then added at the end) and the z of every axis point change by it,
/// rounded to 1e-9 m, so z stays the elevation of the Base Storey plus the offset. A z or an
/// offset that is no number stays as it is, for validation to report. `None` without
/// `parameters` or an axis.
fn raise_record(json: &mut Value, difference: f64) -> Option<()> {
    let parameters = json.get_mut("parameters")?.as_object_mut()?;
    if let Some(offset) = parameters.get("baseOffset").map_or(Some(0.0), Value::as_f64) {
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

/// Whether the host of the Subblock `object` is among `entity_ids`.
fn is_transformed_host(object: &Object3d, entity_ids: &[String]) -> bool {
    object
        .host_reference()
        .is_some_and(|host| entity_ids.iter().any(|id| id == host))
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
/// same physical end; and each window or door hosted by a mirrored wall counts
/// `parameters.opening.centerDistanceAlongHost` from the new start, the length of the axis
/// minus the old distance, rounded to 1e-9 m. An opening without a readable centre stays as
/// it is, for validation to report.
fn mirror_records(snapshot: &ProjectSnapshot, edits: &mut RecordEdits, mirrored: &BTreeSet<&str>) {
    for id in mirrored {
        if let Some(axis) = edits
            .object_mut(id)
            .and_then(|record| record.pointer_mut("/placement/axis"))
            .and_then(Value::as_array_mut)
        {
            axis.reverse();
        }
    }
    edits.swap_ends(mirrored);

    for opening in snapshot
        .objects()
        .iter()
        .filter(|object| object.host_reference().is_some_and(|host| mirrored.contains(host)))
    {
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
