//! Verschneidungsgruppe (#173): every Layer has an intersection group, `intersectionGroup`
//! in `cad/layers.json`, a whole number of at least 0 and 1 without the field. Two
//! connected walls are cut against each other at their L corner or T joint only if their
//! Layers are both shown and in the same group above 0; group 0 never intersects. The
//! connection stays stored either way, and a wall whose connection is not intersected keeps
//! a square end.
//!
//! Wand trifft Decke (#316): a wall and a slab are cut against each other where the wall's
//! foot or head lies in the slab (from its bottom to its top) and their bounding boxes
//! overlap with volume, if their Layers intersect like those of two walls. Nothing about it
//! is stored; a wall standing on the top of a slab, or one passing through it from below its
//! bottom to above its top, does not meet it.

use serde_json::Value;

use crate::ProjectSnapshot;
use crate::cad_attributes::CadAttributeKind;
use crate::component::component_module;
use crate::component_kind::ComponentKind;
use crate::connection::{WallConnections, WallEndRef};
use crate::derived_outputs::BoundingBox;
use crate::plane::TOLERANCE;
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

/// A wall or a slab with what decides whether the other kind meets it (#316): its ID, its
/// Layer and its bounding box.
pub(crate) struct JoinBody {
    id: String,
    layer: LayerJoin,
    bounds: BoundingBox,
}

impl JoinBody {
    /// The 3D Object `json` of the kind `kind`; `None` without a bounding box.
    fn of(snapshot: &ProjectSnapshot, kind: &ComponentKind, json: &Value) -> Option<Self> {
        Some(Self {
            id: string_field(json, "id")?.to_string(),
            layer: LayerJoin::of(snapshot, json),
            bounds: component_module(kind)?.bounding_box(snapshot, json)?,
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
/// bounding boxes overlap by more than [`TOLERANCE`] in every direction, and the wall's foot
/// or head lies from the slab's bottom to its top.
fn meets(wall: &JoinBody, slab: &JoinBody) -> bool {
    let (wall_min, wall_max) = (wall.bounds.min, wall.bounds.max);
    let (slab_min, slab_max) = (slab.bounds.min, slab.bounds.max);
    let overlaps = (0..3).all(|axis| {
        wall_max[axis].min(slab_max[axis]) - wall_min[axis].max(slab_min[axis]) > TOLERANCE
    });
    let in_slab = |z: f64| slab_min[2] - TOLERANCE <= z && z <= slab_max[2] + TOLERANCE;
    wall.layer.intersects(slab.layer) && overlaps && (in_slab(wall_min[2]) || in_slab(wall_max[2]))
}

/// The Project Record of the 3D Object `id`, if it exists and is readable.
fn object_json<'s>(snapshot: &'s ProjectSnapshot, id: &str) -> Option<&'s Value> {
    let object = snapshot.objects().iter().find(|object| object.id() == id)?;
    snapshot.record(object.record_path())?.json()
}
