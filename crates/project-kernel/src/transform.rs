//! „Transformieren“ (`TransformObjects`): components with an axis in the project's
//! coordinate frame go through one [`Transformation`] in plan, e.g. „Drehen“. Only x and y of
//! each axis point change, rounded to 1e-9 m; everything else in their records stays as it
//! was, fields the kernel does not know, their order and the arc angle included. Subblocks
//! lie in the coordinate frame of their host, so they go along without a change to their
//! records. As with „Verschieben“ (`moving.rs`), a wall that is transformed without a wall it
//! is connected to loses that connection, in both walls, an L corner and a T joint alike;
//! connections among the transformed walls stay.
//!
//! A new transformation is one more variant of [`Transformation`] with its wording, its
//! point mapping and whether it is the identity. The number of copies is part of the input
//! ([`ObjectTransform::copies`]); until copies come, only 0 is accepted.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::connection::RecordEdits;
use crate::numerical_interpretation::{json_number, round_coordinate};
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
        }
    }

    /// Whether it leaves every point where it is, so the change has no record.
    fn is_identity(&self) -> bool {
        match *self {
            Self::Rotate { angle, .. } => angle.rem_euclid(360.0) == 0.0,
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

    let transformed_ids = transformed_ids.into_iter().collect::<BTreeSet<_>>();
    edits.dissolve_connections(transformed_ids.iter().copied(), |_, partner| {
        !transformed_ids.contains(partner.wall_id.as_str())
    });
    edits.dissolve_tees(transformed_ids.iter().copied(), |end, through| {
        !(transformed_ids.contains(end.wall_id.as_str()) && transformed_ids.contains(through))
    });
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

/// Whether the host of the Subblock `object` is among `entity_ids`.
fn is_transformed_host(object: &Object3d, entity_ids: &[String]) -> bool {
    object
        .host_reference()
        .is_some_and(|host| entity_ids.iter().any(|id| id == host))
}
