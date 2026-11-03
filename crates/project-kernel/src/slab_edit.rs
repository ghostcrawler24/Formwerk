//! „Umriss bearbeiten“ (#309, ADR 0013): one change for every edit of a ring of a slab, the
//! outline or a cut-out, with the operation as data ([`OutlineOperation`]); its Undo Step is
//! named after the operation. Only the slab's record changes. The result is normalised like a
//! new cut-out (`slab_cutout.rs`): a cut-out that overlaps or touches another merges with it,
//! one that touches the outline or reaches beyond it becomes an indentation of it, and so
//! does one the edited outline touches or crosses.
//!
//! Each operation is one function here, of the plan math (`polygon.rs`) or of
//! `slab_polygon.rs` (Polygon addieren/abziehen, #310). The operations at the edges (#311)
//! keep the points of the ring in their order, point `i` of the result being point `i` of the
//! ring (but for the straight pieces an offset edge may need to reach its neighbour), so that
//! what a point carries can stay with it: the edge angle (#313), which „Kantenwinkel setzen“
//! sets. A new point takes the angle of the edge it splits, and a deleted point leaves the
//! angle of the edge before it to the joined edge; after the normalisation each piece keeps
//! the angle of the piece it lies along (`component/slab/edge_angle.rs`), also after a
//! polygon is added or subtracted.

use crate::component::slab::cutouts::slab_cutouts;
use crate::component::slab::edge_angle::MAX_EDGE_ANGLE;
use crate::component::slab::outline::{OutlinePoint, slab_outline, vertices};
use crate::component_kind::ComponentKind;
use crate::connection::RecordEdits;
use crate::plane::{Point, TOLERANCE, cross, dot, sub};
use crate::polygon::{Vertex, crosses_itself, encloses_area, offset_each, relation, signed_area};
use crate::slab_cutout::{Beyond, indentation, place_cutout, write_rings_after};
use crate::slab_polygon::{Combine, combine_polygon, drawn_polygon};
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// Input of „Umriss bearbeiten“: which ring of which slab, and what is done to it.
#[derive(Debug, Clone, PartialEq)]
pub struct SlabOutlineEdit {
    /// ID of the slab.
    pub slab_id: String,
    /// The ring edited: the outline or a cut-out.
    pub ring: OutlineRing,
    /// What is done to the ring.
    pub operation: OutlineOperation,
}

/// A ring of a slab: its outline (`placement.outline`) or a cut-out (`placement.cutouts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutlineRing {
    Outline,
    /// The cut-out at this index of `placement.cutouts`, from 0: cut-out `k` = index + 1, with
    /// the faces `cutout-<k>-edge-<n>`.
    Cutout(usize),
}

/// What „Umriss bearbeiten“ does to a ring. Points and edges are counted from 0 in the order
/// of the ring: edge `i` runs from point `i` to the next one, the last back to the first (the
/// face `edge-<i + 1>`). Lengths in metres.
#[derive(Debug, Clone, PartialEq)]
pub enum OutlineOperation {
    /// „Punkt einfügen“: a new point after point `edge`, at `point`. A straight edge becomes two
    /// straight ones; an arc becomes two arcs of the circle through its ends and the point.
    InsertPoint { edge: usize, point: Point },
    /// „Punkt verschieben“: point `index` goes to `to`; the edges at it keep their bulges.
    MovePoint { index: usize, to: Point },
    /// „Punkt löschen“: point `index` goes, while at least three stay; the edges at it become
    /// one whose arc spans both their central angles (straight for two straight ones).
    DeletePoint { index: usize },
    /// „Polygon addieren“ (#310): the polygon `ring`, drawn over the slab, is united with the
    /// ring, arcs included. On the outline it widens it and closes the cut-outs it covers; on
    /// a cut-out it makes it bigger.
    AddPolygon { ring: Vec<OutlinePoint> },
    /// „Polygon abziehen“ (#310): the polygon `ring` is taken from the ring. On the outline it
    /// makes a recess, or a new cut-out where it lies wholly inside; on a cut-out it makes it
    /// smaller.
    SubtractPolygon { ring: Vec<OutlinePoint> },
    /// „Kante versetzen“ (#311): edge `edge` goes `distance` across itself, away from the area
    /// the ring encloses for a positive distance (a cut-out grows), straight in parallel and an
    /// arc concentrically; its neighbours follow along their own line or circle to the new
    /// corners (see [`crate::polygon::offset_edge`]).
    OffsetEdge { edge: usize, distance: f64 },
    /// „Alle Kanten versetzen“ (#311): every edge of the ring goes `distance` across itself as
    /// with [`Self::OffsetEdge`], so that the ring grows (positive) or shrinks (negative).
    OffsetAll { distance: f64 },
    /// „Kante krümmen“ (#311): edge `edge` becomes the arc through its ends and `through`, or
    /// straight for a point on the chord between them; its ends stay.
    CurveEdge { edge: usize, through: Point },
    /// „Kantenwinkel setzen“ (#313): the face of edge `edge`, a straight one, leans by `angle`
    /// degrees from upright, positive where its top reaches farther out of the slab than its
    /// bottom; 0 makes it upright (the point keeps no `edgeAngle`).
    SetEdgeAngle { edge: usize, angle: f64 },
    /// „Kantenwinkel setzen“ for several edges of the outline and the cut-outs at once, as the
    /// settings dialog of the slab does (#322): every setting is checked like
    /// [`Self::SetEdgeAngle`] and all are done or none. The `ring` of the edit is not read;
    /// each setting names its own.
    SetEdgeAngles { angles: Vec<EdgeAngleSetting> },
}

/// One edge angle of [`OutlineOperation::SetEdgeAngles`]: edge `edge` of `ring` leans by
/// `angle` degrees, upright for `None` (or 0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeAngleSetting {
    pub ring: OutlineRing,
    pub edge: usize,
    pub angle: Option<f64>,
}

impl OutlineOperation {
    /// The title of its Undo Step and the start of its message when blocked.
    pub(crate) fn title_and_failure(&self) -> (&'static str, &'static str) {
        match self {
            Self::InsertPoint { .. } => ("Punkt einfügen", "Der Punkt wurde nicht eingefügt"),
            Self::MovePoint { .. } => ("Punkt verschieben", "Der Punkt wurde nicht verschoben"),
            Self::DeletePoint { .. } => ("Punkt löschen", "Der Punkt wurde nicht gelöscht"),
            Self::AddPolygon { .. } => ("Polygon addieren", "Das Polygon wurde nicht addiert"),
            Self::SubtractPolygon { .. } => {
                ("Polygon abziehen", "Das Polygon wurde nicht abgezogen")
            }
            Self::OffsetEdge { .. } => ("Kante versetzen", "Die Kante wurde nicht versetzt"),
            Self::OffsetAll { .. } => ("Alle Kanten versetzen", "Die Kanten wurden nicht versetzt"),
            Self::CurveEdge { .. } => ("Kante krümmen", "Die Kante wurde nicht gekrümmt"),
            Self::SetEdgeAngle { .. } | Self::SetEdgeAngles { .. } => (
                "Kantenwinkel setzen",
                "Der Kantenwinkel wurde nicht gesetzt",
            ),
        }
    }
}

/// The record of „Umriss bearbeiten“ `edit`: the slab with the operation done to its ring,
/// then normalised (see the module).
///
/// An ID that is no slab, a ring, point or edge the slab lacks, a point that is not finite, a
/// ring that would have fewer than three points (two joined by an arc are enough), enclose no
/// area or cross itself, a cut-out that would lie outside the outline, and a normalisation
/// that would take the slab away, cut it in pieces or leave rings touching in a point are a
/// [`ProjectKernelError::InvalidChange`], and so is an edge angle beyond ±80° or at an arc.
/// Arcs are cut exactly (#308).
pub(crate) fn edit_slab_outline(
    snapshot: &ProjectSnapshot,
    edit: &SlabOutlineEdit,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let SlabOutlineEdit {
        slab_id,
        ring,
        operation,
    } = edit;
    let invalid = |reason: String| ProjectKernelError::invalid_change(reason);
    if snapshot
        .first_object(slab_id)
        .is_none_or(|object| object.kind() != &ComponentKind::Slab)
    {
        return Err(invalid(format!("{slab_id} is no slab")));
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
    if let OutlineOperation::SetEdgeAngles { angles } = operation {
        let (mut outline, mut cutouts) = (outline, cutouts);
        for &EdgeAngleSetting { ring, edge, angle } in angles {
            let (points, where_, what) = match ring {
                OutlineRing::Outline => (
                    &mut outline,
                    "its outline".to_string(),
                    format!("the outline of {slab_id}"),
                ),
                OutlineRing::Cutout(index) => (
                    cutouts.get_mut(index).ok_or_else(|| {
                        invalid(format!("{slab_id} has no cut-out {}", index + 1))
                    })?,
                    format!("its cut-out {}", index + 1),
                    format!("cut-out {} of {slab_id}", index + 1),
                ),
            };
            let angle = angle.unwrap_or(0.0);
            let point = points
                .get_mut(edge)
                .ok_or_else(|| invalid(format!("{slab_id} has no edge {edge} in {where_}")))?;
            check_edge_angle(angle, point.bulge, &what, edge)?;
            point.edge_angle = (angle != 0.0).then_some(angle);
        }
        write_rings_after(
            json,
            Some(&vertices(&outline)),
            &cutouts
                .iter()
                .map(|cutout| vertices(cutout))
                .collect::<Vec<_>>(),
            &[outline.clone()]
                .into_iter()
                .chain(cutouts)
                .collect::<Vec<_>>(),
        );
        return Ok(edits.into_changed_records());
    }
    let points = match ring {
        OutlineRing::Outline => outline.clone(),
        OutlineRing::Cutout(index) => cutouts
            .get(*index)
            .cloned()
            .ok_or_else(|| invalid(format!("{slab_id} has no cut-out {}", index + 1)))?,
    };
    // The edge angles of the edited ring's pieces, kept along with them by the operation.
    let mut angles: Vec<Option<f64>> = points.iter().map(|point| point.edge_angle).collect();
    let outline = vertices(&outline);
    let mut cutouts: Vec<Vec<Vertex>> = cutouts.iter().map(|cutout| vertices(cutout)).collect();
    if let OutlineOperation::AddPolygon { ring: polygon }
    | OutlineOperation::SubtractPolygon { ring: polygon } = operation
    {
        let how = match operation {
            OutlineOperation::AddPolygon { .. } => Combine::Add,
            _ => Combine::Subtract,
        };
        let drawn = drawn_polygon(polygon)?;
        let new_outline = combine_polygon(slab_id, *ring, &outline, &mut cutouts, drawn, how)?;
        // The rings of the result carry no edge angles: each piece takes the angle of the
        // piece of the old rings it lies along (#313), one of the drawn polygon is upright.
        write_rings_after(json, new_outline.as_deref(), &cutouts, &[]);
        return Ok(edits.into_changed_records());
    }
    let edited = &vertices(&points);
    let what = match ring {
        OutlineRing::Outline => format!("the outline of {slab_id}"),
        OutlineRing::Cutout(index) => format!("cut-out {} of {slab_id}", index + 1),
    };
    let where_ = match ring {
        OutlineRing::Outline => "its outline".to_string(),
        OutlineRing::Cutout(index) => format!("its cut-out {}", index + 1),
    };
    let changed = match *operation {
        OutlineOperation::InsertPoint { edge, point } => {
            finite(point)?;
            let changed = insert_point(edited, edge, point)
                .ok_or_else(|| invalid(format!("{slab_id} has no edge {edge} in {where_}")))?;
            // Both parts of the edge keep its angle.
            angles.insert(edge + 1, angles[edge]);
            changed
        }
        OutlineOperation::MovePoint { index, to } => {
            finite(to)?;
            move_point(edited, index, to)
                .ok_or_else(|| invalid(format!("{slab_id} has no point {index} in {where_}")))?
        }
        OutlineOperation::DeletePoint { index } => {
            if index >= edited.len() {
                return Err(invalid(format!(
                    "{slab_id} has no point {index} in {where_}"
                )));
            }
            if edited.len() <= 3 {
                return Err(invalid(format!("at least 3 points must stay in {what}")));
            }
            angles.remove(index);
            delete_point(edited, index)
        }
        OutlineOperation::AddPolygon { .. } | OutlineOperation::SubtractPolygon { .. } => {
            unreachable!("polygons are combined above")
        }
        OutlineOperation::SetEdgeAngles { .. } => unreachable!("angles are set above"),
        OutlineOperation::OffsetEdge { edge, distance } => {
            finite_distance(distance)?;
            if edge >= edited.len() {
                return Err(invalid(format!("{slab_id} has no edge {edge} in {where_}")));
            }
            let mut distances = vec![0.0; edited.len()];
            distances[edge] = distance;
            offset_keeping(edited, &distances, &mut angles).ok_or_else(|| {
                invalid(format!(
                    "{what} cannot be offset by {distance} m: an arc would shrink to nothing"
                ))
            })?
        }
        OutlineOperation::OffsetAll { distance } => {
            finite_distance(distance)?;
            offset_keeping(edited, &vec![distance; edited.len()], &mut angles).ok_or_else(|| {
                invalid(format!(
                    "{what} cannot be offset by {distance} m: an arc would shrink to nothing"
                ))
            })?
        }
        OutlineOperation::CurveEdge { edge, through } => {
            finite(through)?;
            if edge >= edited.len() {
                return Err(invalid(format!("{slab_id} has no edge {edge} in {where_}")));
            }
            curve_edge(edited, edge, through).ok_or_else(|| {
                invalid(format!(
                    "no arc of edge {edge} in {what} runs through ({}, {}): it lies on the line \
                     of the edge, but not between its ends",
                    through[0], through[1]
                ))
            })?
        }
        OutlineOperation::SetEdgeAngle { edge, angle } => {
            if edge >= edited.len() {
                return Err(invalid(format!("{slab_id} has no edge {edge} in {where_}")));
            }
            check_edge_angle(angle, edited[edge].bulge, &what, edge)?;
            angles[edge] = (angle != 0.0).then_some(angle);
            edited.clone()
        }
    };
    if !encloses_area(&changed) {
        return Err(invalid(format!("{what} would enclose no area")));
    }
    // An offset that pulls a ring through itself turns it round without its pieces meeting.
    let turned = matches!(
        operation,
        OutlineOperation::OffsetEdge { .. } | OutlineOperation::OffsetAll { .. }
    ) && (signed_area(&changed) < 0.0) != (signed_area(edited) < 0.0);
    if turned || crosses_itself(&changed) {
        return Err(invalid(format!("{what} would cross itself")));
    }

    // The edited ring with its edge angles, which the normalised rings take before those the
    // record had.
    let angled: Vec<OutlinePoint> = changed
        .iter()
        .zip(&angles)
        .map(|(vertex, &edge_angle)| OutlinePoint {
            point: vertex.point,
            bulge: vertex.bulge,
            edge_angle,
        })
        .collect();
    let new_outline = match ring {
        OutlineRing::Outline => Some(fit_cutouts(slab_id, changed, &mut cutouts)?),
        OutlineRing::Cutout(index) => {
            cutouts.remove(*index);
            place_cutout(
                slab_id,
                &outline,
                &mut cutouts,
                changed,
                *index,
                Beyond::Indents,
            )?
        }
    };
    write_rings_after(json, new_outline.as_deref(), &cutouts, &[angled]);
    Ok(edits.into_changed_records())
}

/// An error unless `angle` lies within ±[`MAX_EDGE_ANGLE`] and the edge `edge` of `what`, whose
/// first point has `bulge`, is straight.
fn check_edge_angle(
    angle: f64,
    bulge: f64,
    what: &str,
    edge: usize,
) -> Result<(), ProjectKernelError> {
    if !(-MAX_EDGE_ANGLE..=MAX_EDGE_ANGLE).contains(&angle) {
        return Err(ProjectKernelError::invalid_change(format!(
            "the edge angle must lie between -{MAX_EDGE_ANGLE}° and {MAX_EDGE_ANGLE}°, not {angle}°"
        )));
    }
    if bulge != 0.0 {
        return Err(ProjectKernelError::invalid_change(format!(
            "edge {edge} of {what} is an arc: only a straight edge leans"
        )));
    }
    Ok(())
}

/// `ring` with each piece `i` offset by `distances[i]` (see [`offset_each`]), and `angles`,
/// the edge angles of its pieces, those of the result: a joining piece is upright. `None`
/// where an arc would shrink to nothing.
fn offset_keeping(
    ring: &[Vertex],
    distances: &[f64],
    angles: &mut Vec<Option<f64>>,
) -> Option<Vec<Vertex>> {
    let (offset, origins) = offset_each(ring, distances)?;
    *angles = origins
        .iter()
        .map(|origin| origin.and_then(|index| angles[index]))
        .collect();
    Some(offset)
}

/// An error unless both coordinates of `point` are finite.
fn finite(point: Point) -> Result<(), ProjectKernelError> {
    if point.iter().all(|value| value.is_finite()) {
        Ok(())
    } else {
        Err(ProjectKernelError::invalid_change(format!(
            "the point must be finite, not ({}, {})",
            point[0], point[1]
        )))
    }
}

/// An error unless `distance` is finite.
fn finite_distance(distance: f64) -> Result<(), ProjectKernelError> {
    if distance.is_finite() {
        Ok(())
    } else {
        Err(ProjectKernelError::invalid_change(format!(
            "the distance must be finite, not {distance}"
        )))
    }
}

/// The new outline `outline` of the slab `slab_id` with the cut-outs `cutouts` fitted in: a
/// cut-out that the outline touches or crosses is cut out of it, an indentation, and goes from
/// the list. A cut-out that would lie wholly outside is a [`ProjectKernelError::InvalidChange`].
pub(crate) fn fit_cutouts(
    slab_id: &str,
    mut outline: Vec<Vertex>,
    cutouts: &mut Vec<Vec<Vertex>>,
) -> Result<Vec<Vertex>, ProjectKernelError> {
    let mut index = 0;
    let mut number = 1;
    while index < cutouts.len() {
        let lying = relation(&cutouts[index], &outline);
        if lying.outside && !lying.inside {
            return Err(ProjectKernelError::invalid_change(format!(
                "cut-out {number} would lie outside the outline of {slab_id}"
            )));
        }
        if lying.touches || lying.outside {
            outline = indentation(slab_id, &outline, &cutouts[index])?;
            cutouts.remove(index);
        } else {
            index += 1;
        }
        number += 1;
    }
    Ok(outline)
}

/// `ring` with a new point after point `edge`, at `point`; `None` without that edge.
fn insert_point(ring: &[Vertex], edge: usize, point: Point) -> Option<Vec<Vertex>> {
    let from = *ring.get(edge)?;
    let to = ring[(edge + 1) % ring.len()];
    let (before, after) = if from.bulge == 0.0 {
        (0.0, 0.0)
    } else {
        // The arc through both ends and the point: the bulge of each part is the tangent of
        // half the inscribed angle at the other end (a quarter of its central angle).
        (
            round_bulge(
                (angle_between(sub(from.point, to.point), sub(point, to.point)) / 2.0).tan(),
            ),
            round_bulge(
                (angle_between(sub(point, from.point), sub(to.point, from.point)) / 2.0).tan(),
            ),
        )
    };
    let mut changed = ring.to_vec();
    changed[edge].bulge = before;
    changed.insert(
        edge + 1,
        Vertex {
            point,
            bulge: after,
        },
    );
    Some(changed)
}

/// `ring` with point `index` at `to`; `None` without that point.
fn move_point(ring: &[Vertex], index: usize, to: Point) -> Option<Vec<Vertex>> {
    let mut changed = ring.to_vec();
    changed.get_mut(index)?.point = to;
    Some(changed)
}

/// `ring` without point `index`, which it has: the edge before it runs on to the next point,
/// its central angle the sum of both.
fn delete_point(ring: &[Vertex], index: usize) -> Vec<Vertex> {
    let mut changed = ring.to_vec();
    let removed = changed.remove(index);
    let before = (index + changed.len() - 1) % changed.len();
    let joined = changed[before].bulge.atan() + removed.bulge.atan();
    changed[before].bulge = if joined == 0.0 {
        0.0
    } else {
        round_bulge(joined.tan())
    };
    changed
}

/// `ring` with edge `edge`, which it has, on the arc through its ends and `through`, or
/// straight for a point on the chord between them, within [`TOLERANCE`]; `None` for a point on
/// the line of the edge but not between its ends, through which no arc runs. Only the bulge
/// of the edge's first point changes.
fn curve_edge(ring: &[Vertex], edge: usize, through: Point) -> Option<Vec<Vertex>> {
    let from = ring[edge].point;
    let to = ring[(edge + 1) % ring.len()].point;
    let chord = sub(to, from);
    let length = chord[0].hypot(chord[1]);
    let towards = sub(through, from);
    let across = cross(chord, towards) / length;
    let along = dot(chord, towards) / length;
    let bulge = if across.abs() > TOLERANCE {
        // A quarter of the central angle is half the sum of the inscribed angles at both ends.
        round_bulge(
            ((angle_between(sub(from, to), sub(through, to))
                + angle_between(sub(through, from), chord))
                / 2.0)
                .tan(),
        )
    } else if along > TOLERANCE && along < length - TOLERANCE {
        0.0
    } else {
        return None;
    };
    let mut changed = ring.to_vec();
    changed[edge].bulge = bulge;
    Some(changed)
}

/// The angle from `a` to `b`, counter-clockwise positive, in (−π, π].
fn angle_between(a: Point, b: Point) -> f64 {
    (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1])
}

/// `bulge` rounded to 12 places, like the UI (`bulgeOfArcAngle` in `app/src/plan/Polygon.ts`).
fn round_bulge(bulge: f64) -> f64 {
    (bulge * 1e12).round() / 1e12 + 0.0
}
