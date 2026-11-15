//! Verschneidungsgruppe (#173): every Layer has an intersection group, `intersectionGroup`
//! in `cad/layers.json`, a whole number of at least 0 and 1 without the field. Two
//! connected walls are cut against each other at their L corner or T joint only if their
//! Layers are both shown and in the same group above 0; group 0 never intersects. The
//! connection stays stored either way, and a wall whose connection is not intersected keeps
//! a square end.
//!
//! Wand trifft Decke (#316): a wall and a slab are cut against each other where the wall's
//! foot or head lies in the slab (from its bottom to its top), their bounding boxes overlap
//! with volume and the wall stands on the area of the slab in plan, its outline less its
//! cut-outs, if their Layers intersect like those of two walls. Nothing about it is stored; a
//! wall standing on the top of a slab, one passing through it from below its bottom to above
//! its top, one beside the inner corner of an L-shaped slab and one in a cut-out do not meet
//! it.

use serde_json::Value;

use crate::ProjectSnapshot;
use crate::cad_attributes::CadAttributeKind;
use crate::component::component_module;
use crate::component::slab::cutouts::slab_cutouts;
use crate::component::slab::outline::{slab_outline, vertices};
use crate::component::wall::plan_footprint;
use crate::component_kind::ComponentKind;
use crate::connection::{WallConnections, WallEndRef};
use crate::derived_outputs::BoundingBox;
use crate::plane::TOLERANCE;
use crate::polygon::{Vertex, difference, signed_area};
use crate::representation::string_field;

/// Intersection group of a Layer without `intersectionGroup`.
pub(crate) const DEFAULT_INTERSECTION_GROUP: u64 = 1;

/// The values of a 3D Object's Layer that decide its intersections.
#[derive(Debug, Clone, Copy)]
struct LayerJoin {
    group: u64,
    visible: bool,
}

impl LayerJoin {
    /// Of the Layer of the 3D Object `json`: group 1 without `intersectionGroup` or with one
    /// that is no whole number of at least 0 (a Validation Error), shown unless `visible` is
    /// false. A Layer that does not exist counts as one with neither field.
    fn of(snapshot: &ProjectSnapshot, json: &Value) -> Self {
        let layer = string_field(json, "layerRef").and_then(|id| {
            snapshot
                .cad_attributes()
                .iter()
                .find(|entry| entry.kind() == CadAttributeKind::Layer && entry.id() == id)
        });
        let field = |key| layer.and_then(|layer| layer.json().get(key));
        Self {
            group: field("intersectionGroup")
                .and_then(Value::as_u64)
                .unwrap_or(DEFAULT_INTERSECTION_GROUP),
            visible: field("visible").and_then(Value::as_bool) != Some(false),
        }
    }

    fn intersects(self, other: Self) -> bool {
        self.visible && other.visible && self.group > 0 && self.group == other.group
    }
}

/// The connections among `connections` of the wall `json` that are intersected: those to a
/// wall of the project whose Layer intersects with the wall's own (see the module), in their
/// order.
pub(crate) fn intersected_connections(
    snapshot: &ProjectSnapshot,
    json: &Value,
    connections: &WallConnections,
) -> WallConnections {
    let own = LayerJoin::of(snapshot, json);
    let intersects = |id: &str| {
        object_json(snapshot, id)
            .is_some_and(|partner| own.intersects(LayerJoin::of(snapshot, partner)))
    };
    let ends = |ends: &[WallEndRef]| {
        ends.iter()
            .filter(|partner| intersects(&partner.wall_id))
            .cloned()
            .collect()
    };
    let bodies = |walls: &[String]| {
        walls
            .iter()
            .filter(|through| intersects(through))
            .cloned()
            .collect()
    };
    WallConnections {
        start: ends(&connections.start),
        end: ends(&connections.end),
        start_on_body: bodies(&connections.start_on_body),
        end_on_body: bodies(&connections.end_on_body),
        body: ends(&connections.body),
    }
}

/// The derivation input of the Layer of the 3D Object `json`: its intersection group and
/// whether it is shown, the only values of a Layer that change the shape of a wall or of its
/// partners. Locking a Layer or showing it as wireframe changes neither.
pub(crate) fn layer_derivation_input(snapshot: &ProjectSnapshot, json: &Value) -> String {
    let layer = LayerJoin::of(snapshot, json);
    format!(
        "\n# layer intersectionGroup {} visible {}\n",
        layer.group, layer.visible
    )
}

/// The least area in plan a wall and a slab share where they meet (square metres).
const AREA_TOLERANCE: f64 = 1e-6;

/// A wall or a slab with what decides whether the other kind meets it (#316): its ID, its
/// Layer, its bounding box and where it lies in plan: the footprint of a wall, the outline of
/// a slab and then its cut-outs; empty where they cannot be read.
pub(crate) struct JoinBody {
    id: String,
    layer: LayerJoin,
    bounds: BoundingBox,
    plan: Vec<Vec<Vertex>>,
}

impl JoinBody {
    /// The 3D Object `json` of the kind `kind`; `None` without a bounding box.
    fn of(snapshot: &ProjectSnapshot, kind: &ComponentKind, json: &Value) -> Option<Self> {
        let plan = match kind {
            ComponentKind::Wall => plan_footprint(snapshot, json).into_iter().collect(),
            ComponentKind::Slab => match slab_outline(json) {
                Some(outline) => std::iter::once(outline)
                    .chain(slab_cutouts(json).unwrap_or_default())
                    .map(|ring| vertices(&ring))
                    .collect(),
                None => Vec::new(),
            },
            _ => Vec::new(),
        };
        Some(Self {
            id: string_field(json, "id")?.to_string(),
            layer: LayerJoin::of(snapshot, json),
            bounds: component_module(kind)?.bounding_box(snapshot, json)?,
            plan,
        })
    }
}

/// Every 3D Object of the kind `kind` (wall or slab) with a bounding box, in the snapshot's
/// order.
pub(crate) fn join_bodies(snapshot: &ProjectSnapshot, kind: &ComponentKind) -> Vec<JoinBody> {
    snapshot
        .objects()
        .iter()
        .filter(|object| object.kind() == kind)
        .filter_map(|object| {
            let json = snapshot.record(object.record_path())?.json()?;
            JoinBody::of(snapshot, kind, json)
        })
        .collect()
}

/// IDs of the slabs among `slabs` the wall `json` is cut against (see the module), in their
/// order.
pub(crate) fn intersected_slabs(
    snapshot: &ProjectSnapshot,
    json: &Value,
    slabs: &[JoinBody],
) -> Vec<String> {
    let Some(wall) = JoinBody::of(snapshot, &ComponentKind::Wall, json) else {
        return Vec::new();
    };
    slabs
        .iter()
        .filter(|slab| meets(&wall, slab))
        .map(|slab| slab.id.clone())
        .collect()
}

/// IDs of the walls among `walls` the slab `json` is cut against (see the module), in their
/// order.
pub(crate) fn intersected_walls(
    snapshot: &ProjectSnapshot,
    json: &Value,
    walls: &[JoinBody],
) -> Vec<String> {
    let Some(slab) = JoinBody::of(snapshot, &ComponentKind::Slab, json) else {
        return Vec::new();
    };
    walls
        .iter()
        .filter(|wall| meets(wall, &slab))
        .map(|wall| wall.id.clone())
        .collect()
}

/// Whether `wall` and `slab` are cut against each other: their Layers intersect, their
/// bounding boxes overlap by more than [`TOLERANCE`] in every direction, the wall's foot or
/// head lies from the slab's bottom to its top, and the footprint of the wall shares more than
/// [`AREA_TOLERANCE`] with the outline of the slab less its cut-outs (where both can be read).
fn meets(wall: &JoinBody, slab: &JoinBody) -> bool {
    let (wall_min, wall_max) = (wall.bounds.min, wall.bounds.max);
    let (slab_min, slab_max) = (slab.bounds.min, slab.bounds.max);
    let overlaps = (0..3).all(|axis| {
        wall_max[axis].min(slab_max[axis]) - wall_min[axis].max(slab_min[axis]) > TOLERANCE
    });
    let in_slab = |z: f64| slab_min[2] - TOLERANCE <= z && z <= slab_max[2] + TOLERANCE;
    wall.layer.intersects(slab.layer)
        && overlaps
        && (in_slab(wall_min[2]) || in_slab(wall_max[2]))
        && stands_on(&wall.plan, &slab.plan)
}

/// Whether the footprint `wall` (one ring) shares more than [`AREA_TOLERANCE`] with the area of
/// `slab`, its outline less its cut-outs; true where either cannot be read, so that the
/// bounding boxes decide.
fn stands_on(wall: &[Vec<Vertex>], slab: &[Vec<Vertex>]) -> bool {
    let ([footprint], [outline, cutouts @ ..]) = (wall, slab) else {
        return true;
    };
    let shared = |ring: &[Vertex]| {
        signed_area(footprint).abs()
            - difference(footprint, ring)
                .iter()
                .map(|part| signed_area(part))
                .sum::<f64>()
    };
    let area = shared(outline) - cutouts.iter().map(|cutout| shared(cutout)).sum::<f64>();
    area > AREA_TOLERANCE
}

/// The Project Record of the 3D Object `id`, if it exists and is readable.
fn object_json<'s>(snapshot: &'s ProjectSnapshot, id: &str) -> Option<&'s Value> {
    let object = snapshot.objects().iter().find(|object| object.id() == id)?;
    snapshot.record(object.record_path())?.json()
}
