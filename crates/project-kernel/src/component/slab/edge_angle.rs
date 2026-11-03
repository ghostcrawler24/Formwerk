//! Der Kantenwinkel der Decke (#313, ADR 0013): each piece of the outline and of a cut-out is
//! upright or leans by its own angle, `edgeAngle` in degrees at the point the piece starts
//! at, from -[`MAX_EDGE_ANGLE`] to [`MAX_EDGE_ANGLE`]; none is upright. The angle counts from
//! the slab's material: positive where the top of the face reaches farther out of the slab
//! than its bottom, so that the face goes into the material by `tan(angle)` per metre down
//! from the top face, whether it is an edge of the outline or of a cut-out. A cut-out that
//! becomes an indentation of the outline (`slab_cutout.rs`) thus keeps the face it had, and
//! moving, rotating or mirroring the slab keeps every angle as it is. The face of an arc
//! stays upright, whatever its angle (the plane through an arc would be a cone): the angle
//! stays with the piece and takes effect when it is straight again.
//!
//! The ring at a depth below the top face is the ring with each straight piece offset into
//! the material by that depth times the tangent of its angle ([`ring_at_depth`]); the
//! geometry builds the same faces with planes through the pieces on the top face
//! (`geometry::SlabBody`).

use serde_json::Value;

use super::cutouts::slab_cutouts;
use super::outline::{OutlinePoint, slab_outline, vertices};
use crate::ProjectRecord;
use crate::polygon::{
    Piece, Vertex, crosses_itself, encloses_area, offset_each, ring_pieces, signed_area,
};
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;

/// The largest edge angle either way, in degrees.
pub(crate) const MAX_EDGE_ANGLE: f64 = 80.0;

/// How far a piece of a ring may lie from the line or circle of another one and still lie
/// along it (metres): the plan math rounds corners to 1e-9 m, and a ring cut by a cut-out
/// keeps the lines and circles of both.
const ALONG_TOLERANCE: f64 = 1e-6;

/// The edge angles of the pieces of `ring`, a ring about to be written: of each, the angle of
/// the first piece among those of `sources` it lies along (on its line or circle, its middle
/// on it), `None` where it lies along none. A piece of the outline cut by a cut-out, an
/// indentation that a cut-out became or one part of a piece split at a new point thus keeps
/// the angle of the piece it is part of.
pub(crate) fn angles_along(ring: &[Vertex], sources: &[Vec<OutlinePoint>]) -> Vec<Option<f64>> {
    let sources: Vec<(Vec<Piece>, &[OutlinePoint])> = sources
        .iter()
        .map(|source| (ring_pieces(&vertices(source)), source.as_slice()))
        .collect();
    ring_pieces(ring)
        .iter()
        .map(|piece| {
            sources.iter().find_map(|(pieces, points)| {
                pieces
                    .iter()
                    .position(|other| piece.lies_along(other, ALONG_TOLERANCE))
                    .map(|index| points[index].edge_angle)
            })?
        })
        .collect()
}

/// `ring`, the outline (`cutout` false) or a cut-out of a slab, at `depth` metres below its
/// top face: each straight piece with an edge angle offset into the material by `depth`
/// times the tangent of its angle, its neighbours following along their lines or circles
/// ([`offset_each`]). `None` where an arc would vanish.
pub(crate) fn ring_at_depth(
    ring: &[OutlinePoint],
    depth: f64,
    cutout: bool,
) -> Option<Vec<Vertex>> {
    // Into the material is into the area of the outline and out of that of a cut-out.
    let outwards = if cutout { 1.0 } else { -1.0 };
    let distances: Vec<f64> = ring
        .iter()
        .map(|point| outwards * depth * lean(point))
        .collect();
    offset_each(&vertices(ring), &distances).map(|(ring, _)| ring)
}

/// How far the face of the piece from `point` goes into the material per metre down: the
/// tangent of its edge angle, 0 for an arc or without one.
pub(crate) fn lean(point: &OutlinePoint) -> f64 {
    match point.edge_angle {
        Some(angle) if point.bulge == 0.0 => angle.to_radians().tan(),
        _ => 0.0,
    }
}

/// Whether a piece of `ring` leans: a straight one with an edge angle other than 0.
pub(crate) fn leans(ring: &[OutlinePoint]) -> bool {
    ring.iter().any(|point| lean(point) != 0.0)
}

/// The volume of the prism of `ring`, the outline or a cut-out, from the top face down by
/// `thickness` with its faces leaning: the integral of its area over the depth. Exact for
/// straight pieces, whose area grows with the square of the depth (Simpson's rule); a ring
/// whose pieces cannot be offset counts as upright.
pub(crate) fn prism_volume(ring: &[OutlinePoint], thickness: f64, cutout: bool) -> f64 {
    let area = |depth: f64| {
        ring_at_depth(ring, depth, cutout)
            .map_or_else(|| signed_area(&vertices(ring)), |ring| signed_area(&ring))
            .abs()
    };
    if !leans(ring) {
        return area(0.0) * thickness;
    }
    thickness / 6.0 * (area(0.0) + 4.0 * area(thickness / 2.0) + area(thickness))
}

/// The Validation Errors of the edge angles of `record`, the slab `json` `thickness` metres
/// thick (if known): each angle that is no number between -[`MAX_EDGE_ANGLE`] and
/// [`MAX_EDGE_ANGLE`], in the order of the outline and then the cut-outs; then each ring that
/// leans so far that it would cross itself, turn round or lose an arc at the bottom face.
pub(super) fn validate_edge_angles(
    record: &ProjectRecord,
    json: &Value,
    thickness: Option<f64>,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let error = |message: String| {
        ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
    };
    let (Some(outline), Some(cutouts)) = (slab_outline(json), slab_cutouts(json)) else {
        return;
    };
    let rings: Vec<(String, &[OutlinePoint], bool)> =
        std::iter::once(("placement.outline".to_string(), outline.as_slice(), false))
            .chain(
                cutouts.iter().enumerate().map(|(index, cutout)| {
                    (format!("cut-out {}", index + 1), cutout.as_slice(), true)
                }),
            )
            .collect();
    let mut sound = true;
    for (what, ring, _) in &rings {
        for (index, point) in ring.iter().enumerate() {
            if let Some(angle) = point.edge_angle
                && !(-MAX_EDGE_ANGLE..=MAX_EDGE_ANGLE).contains(&angle)
            {
                sound = false;
                diagnostics.push(error(format!(
                    "slab {id} {what} edge {} edgeAngle must lie between -{MAX_EDGE_ANGLE}° and {MAX_EDGE_ANGLE}°, not {angle}°",
                    index + 1
                )));
            }
        }
    }
    let Some(thickness) = thickness.filter(|_| sound) else {
        return;
    };
    for (what, ring, cutout) in &rings {
        if !leans(ring) || ring.len() < 2 {
            continue;
        }
        let top = vertices(ring);
        let turned = |bottom: &[Vertex]| (signed_area(bottom) < 0.0) != (signed_area(&top) < 0.0);
        let sound = ring_at_depth(ring, thickness, *cutout).is_some_and(|bottom| {
            encloses_area(&bottom) && !turned(&bottom) && !crosses_itself(&bottom)
        });
        if !sound {
            diagnostics.push(error(format!(
                "slab {id} {what} leans so far at its edge angles that it would cross itself at the bottom face"
            )));
        }
    }
}
