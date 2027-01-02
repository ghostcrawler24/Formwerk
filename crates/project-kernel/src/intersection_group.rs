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

use std::sync::Arc;

use serde_json::Value;

use crate::ProjectSnapshot;
use crate::cad_attributes::CadAttributeKind;
use crate::component::component_module;
use crate::component_kind::ComponentKind;
use crate::connection::{WallConnections, WallEndRef};
use crate::derived_outputs::BoundingBox;
use crate::plane::TOLERANCE;
use crate::polygon::{Vertex, difference, signed_area};
use crate::representation::string_field;

/// Intersection group of a Layer without `intersectionGroup`.
pub(crate) const DEFAULT_INTERSECTION_GROUP: u64 = 1;

/// The values of a 3D Object's Layer that decide its intersections.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LayerJoin {
    group: u64,
    visible: bool,
}

impl LayerJoin {
    /// Of the Layer of the 3D Object `json`: group 1 without `intersectionGroup` or with one
    /// that is no whole number of at least 0 (a Validation Error), shown unless `visible` is
    /// false. A Layer that does not exist counts as one with neither field.
    fn of(snapshot: &ProjectSnapshot, json: &Value) -> Self {
        let layer = string_field(json, "layerRef")
            .and_then(|id| snapshot.cad_attribute_of(CadAttributeKind::Layer, id));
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

/// A component with what decides whether it is cut against one of another kind (#316): its ID,
/// its Layer, its bounding box and where it lies in plan
/// ([`ComponentModule::join_plan`](crate::component::ComponentModule::join_plan)), and the
/// partners it is cut against.
#[derive(Debug, Clone, PartialEq)]
pub struct JoinBody {
    id: String,
    kind: ComponentKind,
    layer: LayerJoin,
    bounds: BoundingBox,
    /// Shared with the body of the state after a change (#631).
    plan: Arc<Vec<Vec<Vertex>>>,
    partners: Vec<(ComponentKind, String)>,
}

impl JoinBody {
    /// The body of the 3D Object `json` of the kind `kind`, still without partners; `None`
    /// for a kind that is cut against no other and without a bounding box.
    fn of(snapshot: &ProjectSnapshot, kind: &ComponentKind, json: &Value) -> Option<Self> {
        let module = component_module(kind)?;
        Some(Self {
            plan: Arc::new(module.join_plan(snapshot, json)?),
            id: string_field(json, "id")?.to_string(),
            kind: kind.clone(),
            layer: LayerJoin::of(snapshot, json),
            bounds: module.bounding_box(snapshot, json)?,
            partners: Vec::new(),
        })
    }

    /// The body without its partners.
    fn alone(&self) -> Self {
        Self {
            id: self.id.clone(),
            kind: self.kind.clone(),
            layer: self.layer,
            bounds: self.bounds.clone(),
            plan: Arc::clone(&self.plan),
            partners: Vec::new(),
        }
    }

    pub fn entity_id(&self) -> &str {
        &self.id
    }

    pub fn kind(&self) -> &ComponentKind {
        &self.kind
    }

    /// IDs of the components of the kind `kind` it is cut against (see the module), in the
    /// order of the snapshot's 3D Objects. Each of them names it too.
    pub fn partners(&self, kind: &ComponentKind) -> impl Iterator<Item = &str> {
        self.partners
            .iter()
            .filter(move |(partner, _)| partner == kind)
            .map(|(_, id)| id.as_str())
    }
}

/// The [`JoinBody`] of every 3D Object of a snapshot that has one, each made once and with its
/// partners.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct JoinBodies {
    /// By the position of the 3D Object in the snapshot, so that two with the same ID stay
    /// apart.
    bodies: Vec<Option<JoinBody>>,
    /// For each of the [`joined_kinds`] the positions of every two bodies cut against each
    /// other, in their order.
    pairs: Vec<Vec<[usize; 2]>>,
}

/// The kinds cut against each other, those of the first with a foot and a head.
fn joined_kinds() -> Vec<(ComponentKind, ComponentKind)> {
    let mut joined = Vec::new();
    for kind in ComponentKind::KNOWN {
        for other in component_module(&kind).map_or(&[][..], |module| module.cut_against()) {
            joined.push((kind.clone(), other.clone()));
        }
    }
    joined
}

impl JoinBodies {
    pub(crate) fn of(snapshot: &ProjectSnapshot) -> Self {
        Self::after(
            snapshot,
            &Self::default(),
            &vec![None; snapshot.objects().len()],
        )
    }

    /// Those of `snapshot`, made from the bodies `before` of another state (#631): `kept` has for
    /// each 3D Object its position in that state, if its body is as it was there, else `None`.
    /// Only the other bodies are made, and only pairs with one of them are looked at.
    pub(crate) fn after(snapshot: &ProjectSnapshot, before: &Self, kept: &[Option<usize>]) -> Self {
        let bodies = snapshot
            .objects()
            .iter()
            .zip(kept)
            .map(|(object, kept)| match kept {
                Some(position) => before.bodies[*position].as_ref().map(JoinBody::alone),
                None => {
                    let (_, json) = snapshot.object_record(object)?;
                    JoinBody::of(snapshot, object.kind(), json)
                }
            })
            .collect();
        let mut positions = vec![None; before.bodies.len()];
        for (position, kept) in kept.iter().enumerate() {
            if let Some(kept) = kept {
                positions[*kept] = Some(position);
            }
        }
        let mut after = Self {
            bodies,
            pairs: Vec::new(),
        };
        for (index, (first, second)) in joined_kinds().iter().enumerate() {
            let mut pairs: Vec<[usize; 2]> = before
                .pairs
                .get(index)
                .into_iter()
                .flatten()
                .filter_map(|[one, other]| Some([positions[*one]?, positions[*other]?]))
                .collect();
            pairs.extend(after.pairs_with_new(first, second, kept));
            pairs.sort_unstable();
            for &[one, other] in &pairs {
                after.add_partner(one, other);
                after.add_partner(other, one);
            }
            after.pairs.push(pairs);
        }
        after
    }

    /// Every two bodies of the kinds `first` and `second` that [`meets`] holds for, of which
    /// at least one is new, not `kept`.
    fn pairs_with_new(
        &self,
        first: &ComponentKind,
        second: &ComponentKind,
        kept: &[Option<usize>],
    ) -> Vec<[usize; 2]> {
        let of_kind = |kind: &ComponentKind| -> Vec<(usize, &JoinBody)> {
            self.bodies
                .iter()
                .enumerate()
                .filter_map(|(position, body)| Some((position, body.as_ref()?)))
                .filter(|(_, body)| body.kind == *kind)
                .collect()
        };
        let seconds = of_kind(second);
        let new_seconds: Vec<_> = seconds
            .iter()
            .copied()
            .filter(|(position, _)| kept[*position].is_none())
            .collect();
        let mut pairs = Vec::new();
        for (position, body) in of_kind(first) {
            let others = if kept[position].is_none() {
                &seconds
            } else {
                &new_seconds
            };
            pairs.extend(
                others
                    .iter()
                    .filter(|(_, other)| meets(body, other))
                    .map(|(other, _)| [position, *other]),
            );
        }
        pairs
    }

    /// Whether the 3D Object at `position` is cut against the same components as the one at
    /// `other_position` of `other`.
    pub(crate) fn has_partners_of(
        &self,
        position: usize,
        other: &Self,
        other_position: usize,
    ) -> bool {
        self.partners_at(position) == other.partners_at(other_position)
    }

    /// The partners of the 3D Object at `position`; `None` without a body.
    fn partners_at(&self, position: usize) -> Option<&[(ComponentKind, String)]> {
        Some(&self.bodies[position].as_ref()?.partners)
    }

    /// Adds the body at `other` to the partners of the one at `position`.
    fn add_partner(&mut self, position: usize, other: usize) {
        let partner = self.bodies[other]
            .as_ref()
            .map(|body| (body.kind.clone(), body.id.clone()));
        if let Some(body) = &mut self.bodies[position] {
            body.partners.extend(partner);
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &JoinBody> {
        self.bodies.iter().flatten()
    }

    /// The IDs of all components the 3D Object at `position` in the snapshot is cut against,
    /// of whatever kind; none without a body.
    pub(crate) fn all_partners(&self, position: usize) -> Vec<String> {
        self.bodies[position]
            .iter()
            .flat_map(|body| &body.partners)
            .map(|(_, id)| id.clone())
            .collect()
    }

    /// The [`JoinBody::partners`] of the kind `kind` of the 3D Object at `position` in the
    /// snapshot; none without a body.
    pub(crate) fn partners(&self, position: usize, kind: &ComponentKind) -> Vec<String> {
        self.bodies[position]
            .iter()
            .flat_map(|body| body.partners(kind))
            .map(str::to_string)
            .collect()
    }
}

/// Whether `wall` and `slab`, or another two components whose kinds are cut against each other
/// ([`ComponentModule::cut_against`](crate::component::ComponentModule::cut_against)), the one
/// with a foot and a head first, are cut against each other: their Layers intersect, their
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
    let object = snapshot.first_object(id)?;
    snapshot.record(object.record_path())?.json()
}
