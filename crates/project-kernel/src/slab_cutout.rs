//! „Aussparung anlegen“ (#307, ADR 0013): a ring drawn over a slab becomes a hole through all
//! its layers, in `placement.cutouts` of its record and nowhere else. The kernel keeps the
//! cut-outs inside the outline and apart from each other: a ring that overlaps or touches a
//! cut-out merges with it, and one that touches the outline becomes part of it, an
//! indentation, instead of a cut-out. The method that drew the ring is not stored.

use serde_json::Value;

use crate::component::slab::cutouts::slab_cutouts;
use crate::component::slab::outline::{OutlinePoint, slab_outline, vertices};
use crate::component_kind::ComponentKind;
use crate::connection::RecordEdits;
use crate::numerical_interpretation::round_coordinate;
use crate::plane::{TOLERANCE, distance};
use crate::polygon::{
    HasArcs, Vertex, crosses_itself, difference, encloses_area, relation, reversed, signed_area,
    union,
};
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// Input of „Aussparung anlegen“, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct NewSlabCutout {
    /// ID of the slab.
    pub slab_id: String,
    /// The ring of the cut-out in plan, in the format of the outline: each point with the
    /// bulge of the piece to the next one, the last joined back to the first.
    pub ring: Vec<OutlinePoint>,
}

/// The record of „Aussparung anlegen“ `cutout`: the slab with its new cut-out, appended to
/// `placement.cutouts` as drawn. A ring that overlaps or touches cut-outs merges with them
/// into the place of the first; one that touches the outline (merged or not) is cut out of
/// it, and the cut-outs it merged with go.
///
/// An ID that is no slab, a ring with fewer than three points (two joined by an arc are
/// enough, as for the outline), without area, crossing
/// itself or with a point that is not finite, a ring outside the outline or reaching beyond
/// it, and one that would take the slab away, cut it in pieces or leave a cut-out or outline
/// that touches itself in a point are a [`ProjectKernelError::InvalidChange`]; so is an arc in
/// the ring, the outline or a cut-out until #308 cuts arcs.
pub(crate) fn create_slab_cutout(
    snapshot: &ProjectSnapshot,
    cutout: &NewSlabCutout,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let NewSlabCutout { slab_id, ring } = cutout;
    let invalid = |reason: String| ProjectKernelError::invalid_change(reason);
    if snapshot
        .first_object(slab_id)
        .is_none_or(|object| object.kind() != &ComponentKind::Slab)
    {
        return Err(invalid(format!("{slab_id} is no slab")));
    }
    if ring.iter().any(|point| {
        !(point.point.iter().all(|value| value.is_finite()) && point.bulge.is_finite())
    }) {
        return Err(invalid(
            "the points of the cut-out must be finite".to_string(),
        ));
    }
    let drawn = vertices(ring);
    let arc = drawn.iter().any(|vertex| vertex.bulge != 0.0);
    if drawn.len() < 3 && !(drawn.len() == 2 && arc) {
        return Err(invalid(
            "the cut-out must have at least 3 points".to_string(),
        ));
    }
    if !encloses_area(&drawn) {
        return Err(invalid("the cut-out must enclose an area".to_string()));
    }
    if crosses_itself(&drawn) {
        return Err(invalid("the cut-out crosses itself".to_string()));
    }

    let mut edits = RecordEdits::new(snapshot);
    let json = edits
        .object_mut(slab_id)
        .expect("a slab of the snapshot has a JSON record");
    let (Some(outline), Some(cutouts)) = (slab_outline(json), slab_cutouts(json)) else {
        return Err(invalid(format!(
            "the outline or the cut-outs of {slab_id} cannot be read"
        )));
    };
    let outline = vertices(&outline);
    let mut cutouts: Vec<Vec<Vertex>> = cutouts.iter().map(|cutout| vertices(cutout)).collect();
    let arcs = |_: HasArcs| {
        invalid(format!(
            "the cut-out or {slab_id} has an arc, and cut-outs with arcs cannot be made yet"
        ))
    };

    let mut merged = drawn.clone();
    let mut absorbed = Vec::new();
    for (index, other) in cutouts.iter().enumerate() {
        let lying = relation(&merged, other).map_err(arcs)?;
        let around = relation(other, &merged).map_err(arcs)?;
        if lying.touches || lying.inside || around.inside {
            merged = one_ring(union(&merged, other).map_err(arcs)?).ok_or_else(|| {
                invalid(format!(
                    "the cut-out and cut-out {} of {slab_id} would not make one cut-out: they \
                     touch in a point or enclose part of the slab",
                    index + 1
                ))
            })?;
            absorbed.push(index);
        }
    }

    let lying = relation(&merged, &outline).map_err(arcs)?;
    if lying.outside {
        return Err(invalid(if lying.inside {
            format!("the cut-out reaches beyond the outline of {slab_id}")
        } else {
            format!("the cut-out lies outside {slab_id}")
        }));
    }
    let mut new_outline = None;
    if lying.touches {
        let rest = difference(&outline, &merged).map_err(arcs)?;
        let pieces = rest.iter().filter(|ring| signed_area(ring) > 0.0).count();
        let indented = match pieces {
            0 => {
                return Err(invalid(format!(
                    "the cut-out would take away all of {slab_id}"
                )));
            }
            1 => one_ring(rest),
            _ => {
                return Err(invalid(format!(
                    "the cut-out would cut {slab_id} in pieces"
                )));
            }
        }
        .ok_or_else(|| {
            invalid(format!(
                "the cut-out touches the outline of {slab_id} in a point only"
            ))
        })?;
        new_outline = Some(like(indented, &outline));
        for index in absorbed.into_iter().rev() {
            cutouts.remove(index);
        }
    } else if let Some((&first, others)) = absorbed.split_first() {
        cutouts[first] = like(merged, &cutouts[first]);
        for &index in others.iter().rev() {
            cutouts.remove(index);
        }
    } else {
        cutouts.push(drawn);
    }

    let placement = json
        .get_mut("placement")
        .and_then(Value::as_object_mut)
        .expect("a slab with an outline has a placement");
    if let Some(outline) = new_outline {
        placement.insert("outline".into(), ring_json(&outline));
    }
    if cutouts.is_empty() {
        placement.shift_remove("cutouts");
    } else {
        placement.insert(
            "cutouts".into(),
            Value::Array(cutouts.iter().map(|cutout| ring_json(cutout)).collect()),
        );
    }
    Ok(edits.into_changed_records())
}

/// The one ring of `rings` if it runs counter-clockwise round an area and does not touch
/// itself.
fn one_ring(mut rings: Vec<Vec<Vertex>>) -> Option<Vec<Vertex>> {
    let ring = rings.pop()?;
    (rings.is_empty() && signed_area(&ring) > 0.0 && !crosses_itself(&ring)).then_some(ring)
}

/// The ring `ring`, a result of the plan math, running the way `original` runs and starting
/// at its first point if it has that point, its coordinates rounded to 1e-9 m.
fn like(ring: Vec<Vertex>, original: &[Vertex]) -> Vec<Vertex> {
    let mut ring = if (signed_area(&ring) < 0.0) == (signed_area(original) < 0.0) {
        ring
    } else {
        reversed(&ring)
    };
    if let Some(first) = original.first()
        && let Some(start) = ring
            .iter()
            .position(|vertex| distance(vertex.point, first.point) <= TOLERANCE)
    {
        ring.rotate_left(start);
    }
    ring.into_iter()
        .map(|vertex| Vertex {
            point: vertex.point.map(round_coordinate),
            bulge: vertex.bulge,
        })
        .collect()
}

/// The ring `ring` as stored in a slab record: `[{ point, bulge }]`.
fn ring_json(ring: &[Vertex]) -> Value {
    serde_json::to_value(
        ring.iter()
            .map(|vertex| OutlinePoint {
                point: vertex.point,
                bulge: vertex.bulge,
            })
            .collect::<Vec<_>>(),
    )
    .expect("points of a ring serialize to JSON")
}
