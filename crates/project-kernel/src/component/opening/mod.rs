//! What window and door share: an opening hosted by a wall, a Subblock in the coordinate
//! frame of its host, and the check that it touches its wall, beyond which it may reach (ADR
//! 0018, `protrusion.rs`). Where it sits in the wall is read typed, once, as
//! [`OpeningPlacement`]; the two kinds differ only in the field of the height above the floor
//! of the wall (`sillHeight`, `thresholdHeight`). The fields both kinds share stand in
//! `fields.rs`, their module in `module.rs` (#550), the typed opening parameters in `typed.rs`
//! (#331), the reveal and its check in `reveal.rs` (#343), the shape of a window, arched or
//! round, with its checks in `shape.rs` (#439).

pub(crate) mod corner;
pub(in crate::component) mod fields;
pub(crate) mod height;
pub(in crate::component) mod inputs;
pub(in crate::component) mod module;
mod protrusion;
mod quantities;
pub(crate) mod reveal;
pub(crate) mod shape;
mod slab_below;
pub(in crate::component) mod standard_types;
pub(crate) mod typed;

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::door::pocket;
use super::placement::CoordinateFrame;
use super::shape::{
    aabb_from_points, normalized_vector, offset_point, plan_point, round_length, round_quantity,
};
use super::types;
use super::wall::{plan_piece, wall_faces};
use crate::component_kind::{ComponentKind, ComponentRole};
use crate::derived_outputs::BoundingBox;
use crate::numerical_interpretation::{
    json_number, number_field, resolved_wall_height, round_coordinate, wall_axis, wall_axis_arc,
    wall_axis_length,
};
use crate::object_parameters::ParameterGroup;
use crate::plan_area::PlanPart;
use crate::representation::{EntityKind, object_host_reference, string_field};
use crate::slab_from_walls::enclosed_by_axes;
use crate::validation::ValidationDiagnostic;
use crate::{DerivedModel, ProjectRecord, ProjectSnapshot};

pub use protrusion::Protrusion;
pub(crate) use protrusion::protrudes;

/// The groups of the fields that stay with a window or door and are no value of its type
/// (#344): its position (with the installation position), its size (with the installation
/// gap), its height, its Layer and the corner of a corner window (M5.1).
pub(in crate::component) static OWN_GROUPS: [ParameterGroup; 5] = [
    ParameterGroup::Placement,
    ParameterGroup::Dimensions,
    ParameterGroup::Height,
    ParameterGroup::Display,
    ParameterGroup::Corner,
];

/// The code of the Validation Error „Öffnung berührt ihre Wand nicht“ (ADR 0018, #432): the
/// rough opening has no point in common with the area of its wall. Reaching beyond the wall is
/// allowed (`protrusion.rs`); Formwerk moves and shrinks nothing by itself, so the change that
/// detaches an opening is blocked.
const SUBBLOCK_DETACHED: &str = "subblockDetached";

/// The code of the Validation Error „Öffnungen überschneiden sich“ (#330): two openings of
/// one wall cover a common area of it.
const OPENINGS_OVERLAP: &str = "openingsOverlap";

/// Two openings count as overlapping only by more than this many metres, so that openings
/// which touch, also after rounding, do not.
const OVERLAP_TOLERANCE: f64 = 1e-9;

/// Where an opening sits in its host wall, `parameters.opening`: the distance of its centre
/// along the axis of the wall from its start, and its width and height (metres).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct OpeningPlacement {
    pub(super) center_distance: f64,
    pub(super) width: f64,
    pub(super) height: f64,
}

/// The field [`OpeningPlacement::read`] found missing first, in the order of the check.
enum MissingField {
    Opening,
    CenterDistance,
    Width,
    Height,
}

impl OpeningPlacement {
    /// The placement of the opening `json`; the first missing field if one is.
    fn read(json: &Value) -> Result<Self, MissingField> {
        let opening = json
            .get("parameters")
            .and_then(|parameters| parameters.get("opening"))
            .ok_or(MissingField::Opening)?;
        let center_distance =
            number_field(opening, "centerDistanceAlongHost").ok_or(MissingField::CenterDistance)?;
        let width = number_field(opening, "width").ok_or(MissingField::Width)?;
        let height = number_field(opening, "height").ok_or(MissingField::Height)?;
        Ok(Self {
            center_distance,
            width,
            height,
        })
    }

    /// The placement of the opening `json`; `None` if a field is missing.
    pub(super) fn of(json: &Value) -> Option<Self> {
        Self::read(json).ok()
    }

    /// Width and height of the opening `json`, also without the distance of its centre;
    /// `None` if one of them is missing.
    fn size(json: &Value) -> Option<[f64; 2]> {
        let opening = json.get("parameters")?.get("opening")?;
        Some([
            number_field(opening, "width")?,
            number_field(opening, "height")?,
        ])
    }
}

/// The opening `json` once its host wall `host` is mirrored: its centre counts from the new
/// start of the wall, the length of the axis minus the old distance, rounded to 1e-9 m.
/// `None` without a readable centre or axis, for validation to report.
pub(super) fn mirrored_in_host(json: &Value, host: &Value) -> Option<Value> {
    let length = wall_axis_length(host)?;
    let centre = "/parameters/opening/centerDistanceAlongHost";
    let old = json.pointer(centre)?.as_f64()?;
    let mut mirrored = json.clone();
    *mirrored.pointer_mut(centre)? = json_number(round_coordinate(length - old));
    Some(mirrored)
}

/// The check of `record`, an opening of the kind `kind` whose height above the floor of its
/// wall is `parameters.<vertical_offset>`: a Subblock of a wall, in the coordinate frame
/// `host`, with its opening declared, of a width and height greater than zero, touching the
/// area of the wall at least at a point (ADR 0018); it may reach beyond it.
pub(super) fn validate(
    snapshot: &ProjectSnapshot,
    record: &ProjectRecord,
    json: &Value,
    kind: &ComponentKind,
    vertical_offset: &str,
) -> Vec<ValidationDiagnostic> {
    let mut diagnostics = Vec::new();
    if string_field(json, "role") != Some(ComponentRole::Subblock.record_text()) {
        return diagnostics;
    }
    let object_type = kind.record_text();
    let error = |message: String| {
        ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
    };

    let id = string_field(json, "id").unwrap_or("<unknown>");
    let Some(host_ref) = object_host_reference(json) else {
        return diagnostics;
    };
    let Some(host) = snapshot.last_object(host_ref) else {
        return diagnostics;
    };
    if host.role() != ComponentRole::Block.record_text() {
        return diagnostics;
    }

    if host.kind() != &ComponentKind::Wall {
        diagnostics.push(error(format!(
            "{object_type} subblock {id} requires a wall host, got {} host {host_ref}",
            host.object_type()
        )));
        return diagnostics;
    }

    if CoordinateFrame::of(json) != Some(CoordinateFrame::Host) {
        diagnostics.push(error(format!(
            "subblock {id} placement.coordinateFrame must be host"
        )));
    }

    let placement = match OpeningPlacement::read(json) {
        Ok(placement) => placement,
        Err(missing) => {
            let field = match missing {
                MissingField::Opening => {
                    diagnostics.push(error(format!(
                        "{object_type} subblock {id} must declare parameters.opening"
                    )));
                    return diagnostics;
                }
                MissingField::CenterDistance => "centerDistanceAlongHost",
                MissingField::Width => "width",
                MissingField::Height => "height",
            };
            diagnostics.push(error(format!(
                "{object_type} opening {id} must declare parameters.opening.{field}"
            )));
            return diagnostics;
        }
    };
    let OpeningPlacement {
        center_distance,
        width,
        height,
    } = placement;

    if width <= 0.0 {
        diagnostics.push(error(format!(
            "{object_type} opening {id} width must be greater than zero"
        )));
    }
    if height <= 0.0 {
        diagnostics.push(error(format!(
            "{object_type} opening {id} height must be greater than zero"
        )));
    }

    let host_json = snapshot
        .record(host.record_path())
        .and_then(ProjectRecord::json);
    diagnostics.extend(reveal::reveal_errors(
        snapshot,
        record,
        json,
        host_json,
        typed::exterior_side(json),
    ));

    let Some(wall_height) = host_json.and_then(|host| resolved_wall_height(snapshot, host)) else {
        return diagnostics;
    };
    if host_json.and_then(wall_axis).is_none() {
        // The unreadable axis is a Validation Error of the wall itself.
        return diagnostics;
    }
    if height::HeightReference::of(json).is_none() {
        diagnostics.push(error(format!(
            "{object_type} opening {id} heightReference must be wallBase, storey, projectZero or slabTop"
        )));
    }
    let Some(offset) = host_json.and_then(|host_json| {
        height::bottom_above_floor(snapshot, host_json, json, height, &[vertical_offset])
    }) else {
        let missing = if json
            .pointer("/parameters/heightAnchor")
            .and_then(Value::as_str)
            == Some("top")
        {
            height::HEAD_HEIGHT
        } else {
            vertical_offset
        };
        diagnostics.push(error(format!(
            "{object_type} opening {id} must declare parameters.{missing}"
        )));
        return diagnostics;
    };

    // Without a length, the host's axis or arc angle is unreadable, which is a Validation
    // Error of the host wall itself (see `wall/validation.rs`), so the check is never skipped
    // silently.
    let area = host_json
        .and_then(wall_axis_length)
        .map(|length| protrusion::HostArea {
            length,
            height: wall_height,
        });
    let coverage = Coverage {
        along: [center_distance - width / 2.0, center_distance + width / 2.0],
        up: [offset, offset + height],
    };
    // An opening without a size greater than zero has an error of its own. A pocket door
    // touches its wall also with its pocket alone (#443).
    let sized = width > 0.0 && height > 0.0;
    let pocket = pocket::coverage(snapshot, json, &coverage);
    let touches = |area: protrusion::HostArea| {
        area.touches(&coverage) || pocket.as_ref().is_some_and(|pocket| area.touches(pocket))
    };
    // A corner window touches as a whole, by either leg (#440).
    if sized && area.is_some_and(|area| !touches(area)) && !corner::leg_touches(snapshot, json) {
        diagnostics.push(
            error(format!(
                "{object_type} opening {id} does not touch its host wall {host_ref}"
            ))
            .with_code(SUBBLOCK_DETACHED),
        );
    }
    diagnostics.extend(overlap_errors(snapshot, record, json, host_ref));
    diagnostics
}

/// The area an opening covers in the unrolled side of its wall: from and to along the axis,
/// from and to above the floor of the wall (metres). A part of it, e.g. the pocket of a pocket
/// door (`door/pocket.rs`, #443), covers an area of its own.
pub(in crate::component) struct Coverage {
    pub(in crate::component) along: [f64; 2],
    pub(in crate::component) up: [f64; 2],
}

impl Coverage {
    /// What the opening `json` covers; `None` if a field is missing or its size is not
    /// greater than zero (a Validation Error of its own).
    pub(in crate::component) fn of(
        snapshot: &ProjectSnapshot,
        host_json: &Value,
        json: &Value,
    ) -> Option<Self> {
        let OpeningPlacement {
            center_distance,
            width,
            height,
        } = OpeningPlacement::of(json)?;
        let offset =
            height::bottom_above_floor(snapshot, host_json, json, height, &height::BOTTOM_KEYS)?;
        (width > 0.0 && height > 0.0).then_some(Self {
            along: [center_distance - width / 2.0, center_distance + width / 2.0],
            up: [offset, offset + height],
        })
    }

    pub(in crate::component) fn overlaps(&self, other: &Self) -> bool {
        let overlap = |a: [f64; 2], b: [f64; 2]| {
            a[0] < b[1] - OVERLAP_TOLERANCE && b[0] < a[1] - OVERLAP_TOLERANCE
        };
        overlap(self.along, other.along) && overlap(self.up, other.up)
    }
}

/// „Öffnungen überschneiden sich“ for `record`, an opening of the wall `host_ref`: one
/// Validation Error for each other opening of the wall that covers a common area with it and
/// whose ID is smaller, so that a pair is reported once, on the opening with the larger ID;
/// the message names both. A corner window (#440) is checked by each leg in its wall, and
/// the second legs of the corner windows whose partner a wall is count among its openings.
fn overlap_errors(
    snapshot: &ProjectSnapshot,
    record: &ProjectRecord,
    json: &Value,
    host_ref: &str,
) -> Vec<ValidationDiagnostic> {
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let object_type = string_field(json, "type").unwrap_or("opening");
    let mut diagnostics = Vec::new();
    let leg = corner::leg_of(snapshot, json);
    let parts = std::iter::once((host_ref, json))
        .chain(leg.as_ref().map(|(wall, leg)| (wall.as_str(), leg)));
    for (wall_id, part) in parts {
        let Some(host_json) = snapshot
            .last_object(wall_id)
            .and_then(|host| snapshot.record(host.record_path()))
            .and_then(ProjectRecord::json)
        else {
            continue;
        };
        let Some(coverage) = Coverage::of(snapshot, host_json, part) else {
            continue;
        };
        let mut overlaps = |other_kind: &ComponentKind, other_id: &str, other: &Value| {
            if other_id < id
                && Coverage::of(snapshot, host_json, other)
                    .is_some_and(|other_coverage| coverage.overlaps(&other_coverage))
            {
                diagnostics.push(
                    ValidationDiagnostic::error(
                        Some(record.relative_path().to_path_buf()),
                        format!(
                            "{object_type} opening {id} overlaps {} opening {other_id}",
                            other_kind.record_text()
                        ),
                    )
                    .with_code(OPENINGS_OVERLAP),
                );
            }
        };
        // Only the 3D Objects of the same wall, told by their index, so that the records and
        // the coverage of the openings of the other walls are not read for each opening (#302).
        let others = snapshot
            .objects_hosted_by([wall_id])
            .filter_map(|object| snapshot.record(object.record_path()));
        for other_record in others {
            let Some(other) = other_record.json() else {
                continue;
            };
            let other_kind = ComponentKind::of_record(other);
            if !other_kind.is_subblock()
                || string_field(other, "role") != Some(ComponentRole::Subblock.record_text())
                || object_host_reference(other) != Some(wall_id)
                || other_record.relative_path() == record.relative_path()
            {
                continue;
            }
            overlaps(
                &other_kind,
                string_field(other, "id").unwrap_or("<unknown>"),
                other,
            );
        }
        for (object, other) in corner::legs_in(snapshot, wall_id) {
            overlaps(object.kind(), object.id(), &other);
        }
    }
    diagnostics
}

/// The bounding box of the opening `json` in its host wall: across the whole thickness of the
/// wall, from its height above the floor up by its height. The height above the floor is
/// `parameters.sillHeight`, else `parameters.thresholdHeight`, of a window as of a door.
pub(super) fn bounding_box(snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
    let host_ref = object_host_reference(json)?;
    let host = snapshot.first_object(host_ref)?;
    let host_json = snapshot.record(host.record_path())?.json()?;
    let [start, end] = wall_axis(host_json)?;
    let [right_face, left_face] = wall_faces(snapshot, host_json)?;
    let OpeningPlacement {
        center_distance,
        width,
        height,
    } = OpeningPlacement::of(json)?;
    let vertical_offset =
        height::bottom_above_floor(snapshot, host_json, json, height, &height::BOTTOM_KEYS)?;
    if let Some(arc) = wall_axis_arc(host_json)? {
        // The opening follows the arc between its two ends along it.
        let [from, to] = [center_distance - width / 2.0, center_distance + width / 2.0];
        let (right_min, right_max) = arc.bounds_between(from, to, right_face);
        let (left_min, left_max) = arc.bounds_between(from, to, left_face);
        let z = start[2] + vertical_offset;
        return Some(BoundingBox {
            min: [
                right_min[0].min(left_min[0]),
                right_min[1].min(left_min[1]),
                z,
            ],
            max: [
                right_max[0].max(left_max[0]),
                right_max[1].max(left_max[1]),
                z + height,
            ],
        });
    }
    let direction = normalized_vector(start, end)?;
    let normal = [-direction[1], direction[0], 0.0];
    let center = [
        start[0] + direction[0] * center_distance,
        start[1] + direction[1] * center_distance,
        start[2] + direction[2] * center_distance,
    ];
    let half_width = width / 2.0;
    let mut points = Vec::new();
    for z_offset in [vertical_offset, vertical_offset + height] {
        for along in [-half_width, half_width] {
            for lateral in [right_face, left_face] {
                points.push(offset_point(
                    center, direction, normal, along, lateral, z_offset,
                ));
            }
        }
    }

    Some(aabb_from_points(&points))
}

/// Where the opening `json` lies in plan (#520): across the whole thickness of its wall, as
/// wide as it is and as far across as the wall leans between its bottom and its top; a corner
/// window with its second leg in the partner wall, each leg up to the crossing of the axes.
pub(super) fn plan_parts(snapshot: &ProjectSnapshot, json: &Value) -> Vec<PlanPart> {
    let part = |json: &Value| {
        let host = snapshot.first_object(object_host_reference(json)?)?;
        let host_json = snapshot.record(host.record_path())?.json()?;
        let OpeningPlacement {
            center_distance,
            width,
            height,
        } = OpeningPlacement::of(json)?;
        let bottom =
            height::bottom_above_floor(snapshot, host_json, json, height, &height::BOTTOM_KEYS)?;
        plan_piece(
            snapshot,
            host_json,
            [center_distance - width / 2.0, center_distance + width / 2.0],
            [bottom, bottom + height],
        )
    };
    let leg = corner::leg_of(snapshot, json).and_then(|(_, leg)| part(&leg));
    part(json).into_iter().chain(leg).collect()
}

/// Width, height, the distance of the centre of the opening `json` from the start of its
/// wall and the centre itself (`center` as `[x, y]`, on the arc of a curved wall), and the
/// height above the floor of the wall if the opening has one (`sillHeight`, a window), then
/// those from its type ([`type_key_values`]), for the overview of the AI; then `protrudes`,
/// the directions in which it reaches beyond its wall (ADR 0018), only if it does.
pub(super) fn key_values(snapshot: &ProjectSnapshot, json: &Value) -> Vec<(&'static str, Value)> {
    let Some(placement) = OpeningPlacement::of(json) else {
        return Vec::new();
    };
    let mut values = vec![
        ("width", json!(round_length(placement.width))),
        ("height", json!(round_length(placement.height))),
        (
            "centerDistanceFromWallStart",
            json!(round_length(placement.center_distance)),
        ),
    ];
    if let Some(point) = center(snapshot, json, placement.center_distance) {
        values.push(("center", plan_point(point)));
    }
    if let Some(sill_height) = json
        .get("parameters")
        .and_then(|parameters| number_field(parameters, "sillHeight"))
    {
        values.push(("sillHeight", json!(round_length(sill_height))));
    }
    values.extend(type_key_values(snapshot, json));
    let protrusions = protrudes(snapshot, json);
    if !protrusions.is_empty() {
        let directions: Vec<&str> = protrusions.into_iter().map(Protrusion::value).collect();
        values.push(("protrudes", json!(directions)));
    }
    values
}

/// The Kennwerte of the opening `json` from its type (#433): `type`, the ID and code of its
/// type if it has one; `overrides`, how many values of the type it overrides, if any; and
/// `shape`, as it resolves with the type, if it is not a rectangle.
fn type_key_values(snapshot: &ProjectSnapshot, json: &Value) -> Vec<(&'static str, Value)> {
    let mut values = Vec::new();
    if let Some(entry) = types::type_of(snapshot, json) {
        let code = entry.json().get("code").cloned().unwrap_or(Value::Null);
        values.push(("type", json!({ "id": entry.id(), "code": code })));
    }
    let overrides = string_field(json, "id")
        .and_then(|id| types::parameter_origins(snapshot, id).ok())
        .map_or(0, |origins| {
            origins
                .iter()
                .filter(|(_, origin)| *origin == types::ValueOrigin::Override)
                .count()
        });
    if overrides > 0 {
        values.push(("overrides", json!(overrides)));
    }
    let resolved = types::resolved(snapshot, json);
    if let Some(shape) = resolved
        .pointer("/parameters/shape")
        .and_then(Value::as_str)
        .filter(|shape| *shape != "rectangle")
    {
        values.push(("shape", json!(shape)));
    }
    values
}

/// The unit vector in plan from the wall of the opening `json` towards its side `side`, seen
/// from the start of the axis to its end, for the Kennwert `exteriorDirection` (#433): on an
/// arc wall at the centre of the opening; `None` if the opening or its host is unreadable.
pub(super) fn exterior_direction(
    snapshot: &ProjectSnapshot,
    json: &Value,
    side: typed::WallSide,
) -> Option<Value> {
    let placement = OpeningPlacement::of(json)?;
    let host = snapshot.first_object(object_host_reference(json)?)?;
    let host_json = snapshot.record(host.record_path())?.json()?;
    let left = left_of_axis(host_json, placement.center_distance)?;
    Some(plan_point(match side {
        typed::WallSide::Left => left,
        typed::WallSide::Right => left.map(|component| -component),
    }))
}

/// How far beside the axis of its wall [`wall_exterior_side`] looks for an enclosed area.
const EXTERIOR_PROBE: f64 = 0.01;

/// The exterior side of the wall of the opening `json` at its centre (#449): the side, seen
/// from the start of the axis to its end, that faces away from the area the axes of the walls
/// of its Storey enclose, as the rule of the wall says. `None` where both sides or neither
/// lie in such an area (an inner or a free-standing wall), or the opening or its host is
/// unreadable.
pub(super) fn wall_exterior_side(
    snapshot: &ProjectSnapshot,
    json: &Value,
) -> Option<typed::WallSide> {
    let placement = OpeningPlacement::of(json)?;
    let host = snapshot.first_object(object_host_reference(json)?)?;
    let host_json = snapshot.record(host.record_path())?.json()?;
    let base_storey = host_json
        .get("references")
        .and_then(|references| string_field(references, "baseStorey"))?;
    let centre = center(snapshot, json, placement.center_distance)?;
    let left = left_of_axis(host_json, placement.center_distance)?;
    let beside = |sign: f64| {
        [
            centre[0] + sign * EXTERIOR_PROBE * left[0],
            centre[1] + sign * EXTERIOR_PROBE * left[1],
        ]
    };
    match enclosed_by_axes(snapshot, base_storey, [beside(1.0), beside(-1.0)]) {
        [true, false] => Some(typed::WallSide::Right),
        [false, true] => Some(typed::WallSide::Left),
        _ => None,
    }
}

/// The unit vector in plan to the left of the axis of the wall `host_json`, seen from its
/// start to its end, `center_distance` metres along it; on an arc wall square to the arc.
fn left_of_axis(host_json: &Value, center_distance: f64) -> Option<[f64; 2]> {
    Some(match wall_axis_arc(host_json)? {
        Some(arc) => arc.left_at(center_distance),
        None => {
            let [start, end] = wall_axis(host_json)?;
            let direction = normalized_vector(start, end)?;
            [-direction[1], direction[0]]
        }
    })
}

/// The centre of the opening `json` in plan, `center_distance` metres along the axis of its
/// host wall: on the straight axis or on the arc; `None` if the host is unreadable.
fn center(snapshot: &ProjectSnapshot, json: &Value, center_distance: f64) -> Option<[f64; 2]> {
    let host = snapshot.first_object(object_host_reference(json)?)?;
    let host_json = snapshot.record(host.record_path())?.json()?;
    let [start, end] = wall_axis(host_json)?;
    if let Some(arc) = wall_axis_arc(host_json)? {
        return Some(arc.point(center_distance, 0.0));
    }
    let direction = normalized_vector(start, end)?;
    Some([
        start[0] + direction[0] * center_distance,
        start[1] + direction[1] * center_distance,
    ])
}

/// Width, height and area of the opening `json`, and `hostCount`: 1 if its host is a 3D
/// Object, 0 if it is another entity; without it if the host is missing. Then the quantities
/// of `quantities.rs` (#349), from the typed parameters in `derived`.
pub(super) fn quantities(
    snapshot: &ProjectSnapshot,
    json: &Value,
    derived: &DerivedModel,
) -> BTreeMap<String, f64> {
    let mut quantities = BTreeMap::new();
    if let Some([width, height]) = OpeningPlacement::size(json) {
        quantities.insert("width".to_string(), round_quantity(width));
        quantities.insert("height".to_string(), round_quantity(height));
        quantities.insert("openingArea".to_string(), round_quantity(width * height));
    }

    if let Some(host_ref) = object_host_reference(json) {
        if let Some(host) = snapshot.index().entity(host_ref) {
            quantities.insert(
                "hostCount".to_string(),
                if host.kind() == EntityKind::Object3d {
                    1.0
                } else {
                    0.0
                },
            );
        }
    }
    quantities::add_typed(snapshot, json, derived, &mut quantities);
    quantities
}
