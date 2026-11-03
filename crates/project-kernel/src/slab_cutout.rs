//! „Aussparung anlegen“ (#307, ADR 0013): a ring drawn over a slab becomes a hole through all
//! its layers, in `placement.cutouts` of its record and nowhere else. The kernel keeps the
//! cut-outs inside the outline and apart from each other: a ring that overlaps or touches a
//! cut-out merges with it, and one that touches the outline becomes part of it, an
//! indentation, instead of a cut-out. The method that drew the ring is not stored.

use serde_json::Value;

use crate::component::slab::cutouts::slab_cutouts;
use crate::component::slab::edge_angle::angles_along;
use crate::component::slab::outline::{OutlinePoint, slab_outline, vertices};
use crate::component_kind::ComponentKind;
use crate::connection::RecordEdits;
use crate::numerical_interpretation::round_coordinate;
use crate::plane::{TOLERANCE, distance};
use crate::polygon::{
    Vertex, crosses_itself, difference, encloses_area, relation, reversed, signed_area, union,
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
/// that touches itself in a point are a [`ProjectKernelError::InvalidChange`]. Rings with arcs
/// are cut exactly (#308): a circle is a cut-out like any other ring.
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
    let at = cutouts.len();
    let new_outline = place_cutout(slab_id, &outline, &mut cutouts, drawn, at, Beyond::Refused)?;
    write_rings(json, new_outline.as_deref(), &cutouts);
    Ok(edits.into_changed_records())
}

/// What becomes of a cut-out that reaches beyond the outline: „Aussparung anlegen“ refuses
/// it, „Umriss bearbeiten“ (`slab_edit.rs`) cuts it out of the outline like one that touches
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Beyond {
    Refused,
    Indents,
}

/// Places `ring` as the cut-out at `at` among `cutouts` (the others, `at` = their number for
/// a new one) of the slab `slab_id` with the outline `outline`: a ring that overlaps or
/// touches cut-outs merges with them into the place of the first of it and them, running like
/// the one there; one that touches the outline (merged or not), or reaches beyond it with
/// [`Beyond::Indents`], is cut out of it, and the cut-outs it merged with go. The new outline
/// in that case, else `None`.
///
/// A ring outside the outline, reaching beyond it with [`Beyond::Refused`], taking the slab
/// away, cutting it in pieces or leaving a cut-out or outline that touches itself in a point
/// is a [`ProjectKernelError::InvalidChange`]. Arcs are cut exactly (#308).
pub(crate) fn place_cutout(
    slab_id: &str,
    outline: &[Vertex],
    cutouts: &mut Vec<Vec<Vertex>>,
    ring: Vec<Vertex>,
    at: usize,
    beyond: Beyond,
) -> Result<Option<Vec<Vertex>>, ProjectKernelError> {
    let invalid = |reason: String| ProjectKernelError::invalid_change(reason);

    let mut merged = ring.clone();
    let mut absorbed = Vec::new();
    for (index, other) in cutouts.iter().enumerate() {
        let lying = relation(&merged, other);
        let around = relation(other, &merged);
        if lying.touches || lying.inside || around.inside {
            // The number the cut-out has in the record, the ring at `at` counted.
            let number = index + 1 + usize::from(index >= at);
            merged = one_ring(union(&merged, other)).ok_or_else(|| {
                invalid(format!(
                    "the cut-out and cut-out {number} of {slab_id} would not make one cut-out: \
                     they touch in a point or enclose part of the slab"
                ))
            })?;
            absorbed.push(index);
        }
    }

    let lying = relation(&merged, outline);
    if lying.outside && (!lying.inside || beyond == Beyond::Refused) {
        return Err(invalid(if lying.inside {
            format!("the cut-out reaches beyond the outline of {slab_id}")
        } else {
            format!("the cut-out lies outside {slab_id}")
        }));
    }
    if lying.touches || lying.outside {
        let indented = indentation(slab_id, outline, &merged)?;
        for index in absorbed.into_iter().rev() {
            cutouts.remove(index);
        }
        return Ok(Some(indented));
    }
    match absorbed.split_first() {
        Some((&first, others)) => {
            let place = first.min(at);
            let original = if first < at {
                cutouts[first].clone()
            } else {
                ring
            };
            for &index in std::iter::once(&first).chain(others).rev() {
                cutouts.remove(index);
            }
            cutouts.insert(place, like(merged, &original));
        }
        None => cutouts.insert(at, ring),
    }
    Ok(None)
}

/// The outline `outline` of the slab `slab_id` with `ring`, which touches it or reaches beyond
/// it, cut out of it: an indentation, running like the outline from its first point.
///
/// A ring that would take the slab away, cut it in pieces or touches the outline in a point
/// only is a [`ProjectKernelError::InvalidChange`].
pub(crate) fn indentation(
    slab_id: &str,
    outline: &[Vertex],
    ring: &[Vertex],
) -> Result<Vec<Vertex>, ProjectKernelError> {
    let invalid = |reason: String| ProjectKernelError::invalid_change(reason);
    let rest = difference(outline, ring);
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
    Ok(like(indented, outline))
}

/// Writes `outline`, if given, and `cutouts` into `placement` of the slab `json`; without
/// cut-outs the field goes, and so does the old rectangle `parameters.size` (US 78). Each piece keeps the edge angle (#313) of the piece of the
/// outline or a cut-out it lies along, see [`write_rings_after`].
pub(crate) fn write_rings(json: &mut Value, outline: Option<&[Vertex]>, cutouts: &[Vec<Vertex>]) {
    write_rings_after(json, outline, cutouts, &[]);
}

/// Writes `outline`, if given, and `cutouts` into `placement` of the slab `json` like
/// [`write_rings`]: each piece with the edge angle of the first piece it lies along among
/// those of `edited` (e.g. a ring just edited, whose pieces moved with their angles) and then
/// of the outline and the cut-outs `json` had (see `component/slab/edge_angle.rs`).
pub(crate) fn write_rings_after(
    json: &mut Value,
    outline: Option<&[Vertex]>,
    cutouts: &[Vec<Vertex>],
    edited: &[Vec<OutlinePoint>],
) {
    let sources: Vec<Vec<OutlinePoint>> = edited
        .iter()
        .cloned()
        .chain(slab_outline(json))
        .chain(slab_cutouts(json).unwrap_or_default())
        .collect();
    let angled = |ring: &[Vertex]| ring_json(ring, &angles_along(ring, &sources));
    let outline = outline.map(angled);
    let cutouts: Vec<Value> = cutouts.iter().map(|cutout| angled(cutout)).collect();
    let placement = json
        .get_mut("placement")
        .and_then(Value::as_object_mut)
        .expect("a slab with an outline has a placement");
    if let Some(outline) = outline {
        placement.insert("outline".into(), outline);
    }
    if cutouts.is_empty() {
        placement.shift_remove("cutouts");
    } else {
        placement.insert("cutouts".into(), Value::Array(cutouts));
    }
    // The outline takes the place of the old rectangle (US 78).
    if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) {
        parameters.shift_remove("size");
    }
}

/// The one ring of `rings` if it runs counter-clockwise round an area and does not touch
/// itself.
pub(crate) fn one_ring(mut rings: Vec<Vec<Vertex>>) -> Option<Vec<Vertex>> {
    let ring = rings.pop()?;
    (rings.is_empty() && signed_area(&ring) > 0.0 && !crosses_itself(&ring)).then_some(ring)
}

/// The ring `ring`, a result of the plan math, running the way `original` runs and starting
/// at its first point if it has that point, its coordinates rounded to 1e-9 m.
pub(crate) fn like(ring: Vec<Vertex>, original: &[Vertex]) -> Vec<Vertex> {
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

/// The ring `ring` as stored in a slab record with the edge angles `angles` of its pieces
/// (#313; none beyond the end of the list): `[{ point, bulge, edgeAngle? }]`.
fn ring_json(ring: &[Vertex], angles: &[Option<f64>]) -> Value {
    serde_json::to_value(
        ring.iter()
            .enumerate()
            .map(|(index, vertex)| OutlinePoint {
                point: vertex.point,
                bulge: vertex.bulge,
                edge_angle: angles.get(index).copied().flatten(),
            })
            .collect::<Vec<_>>(),
    )
    .expect("points of a ring serialize to JSON")
}
