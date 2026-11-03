//! Der Umriss der Decke (#303, ADR 0013): `placement.outline`, a closed ring of points in the
//! project's frame, each with the bulge of the piece to the next point (0 straight), the
//! last point joined back to the first. The old rectangle from `parameters.size` [width,
//! depth] still reads as an outline from the origin; a slab with both is a Validation Error.
//! Only straight pieces so far: arcs come with #304, cut-outs with #307.

use serde::Serialize;
use serde_json::Value;

use super::super::shape::profile_size;
use crate::ProjectRecord;
use crate::plane::Point;
use crate::polygon::{crosses_itself, encloses_area, signed_area};
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;

/// One point of the outline of a slab: where it lies in plan and the bulge of the piece from
/// it to the next point, the tangent of a quarter of the arc's central angle (0 straight).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct OutlinePoint {
    /// `[x, y]` in metres, in the project's frame.
    pub point: Point,
    /// The bulge of the piece to the next point, 0 for a straight one.
    pub bulge: f64,
}

/// The outline of the slab `json`: `placement.outline`, else the rectangle of
/// `parameters.size` from the origin, else 1 × 1 m (the prototype's). `None` if
/// `placement.outline` is there but no list of points with `point` [x, y] and `bulge`.
pub(crate) fn slab_outline(json: &Value) -> Option<Vec<OutlinePoint>> {
    match json.pointer("/placement/outline") {
        Some(outline) => read_outline(outline),
        None => {
            let [width, depth] = profile_size(json).unwrap_or([1.0, 1.0]);
            Some(
                [[0.0, 0.0], [width, 0.0], [width, depth], [0.0, depth]]
                    .map(|point| OutlinePoint { point, bulge: 0.0 })
                    .to_vec(),
            )
        }
    }
}

/// The points of `outline`; `None` unless every one has `point` of two numbers and a number
/// `bulge`.
fn read_outline(outline: &Value) -> Option<Vec<OutlinePoint>> {
    outline
        .as_array()?
        .iter()
        .map(|entry| {
            let point = entry.get("point")?.as_array()?;
            let [x, y] = point.as_slice() else {
                return None;
            };
            Some(OutlinePoint {
                point: [x.as_f64()?, y.as_f64()?],
                bulge: entry.get("bulge")?.as_f64()?,
            })
        })
        .collect()
}

/// The corners of `outline` in plan.
pub(crate) fn corners(outline: &[OutlinePoint]) -> Vec<Point> {
    outline.iter().map(|point| point.point).collect()
}

/// The area `outline` encloses, in square metres, whichever way it runs.
pub(crate) fn outline_area(outline: &[OutlinePoint]) -> f64 {
    signed_area(&corners(outline)).abs()
}

/// The Validation Errors of the outline of `record`, the slab `json`, in this order: outline
/// and size together; an outline that is no list of points with bulges, has fewer than three
/// points, encloses no area or crosses itself, each the last check if it fails; a bulge other
/// than 0, as long as the outline has no arcs (#304).
pub(super) fn validate_outline(
    record: &ProjectRecord,
    json: &Value,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let error = |message: String| {
        ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
    };
    let Some(outline) = json.pointer("/placement/outline") else {
        return;
    };
    if json.pointer("/parameters/size").is_some() {
        diagnostics.push(error(format!(
            "slab {id} must not declare both placement.outline and parameters.size"
        )));
    }
    let Some(outline) = read_outline(outline) else {
        diagnostics.push(error(format!(
            "slab {id} placement.outline must be a list of points, each with point [x, y] and bulge"
        )));
        return;
    };
    if outline.len() < 3 {
        diagnostics.push(error(format!(
            "slab {id} placement.outline must have at least 3 points"
        )));
        return;
    }
    for (index, point) in outline.iter().enumerate() {
        if point.bulge != 0.0 {
            diagnostics.push(error(format!(
                "slab {id} placement.outline point {} has a bulge other than 0: arcs in the outline come later",
                index + 1
            )));
        }
    }
    if !encloses_area(&corners(&outline)) {
        diagnostics.push(error(format!(
            "slab {id} placement.outline must enclose an area"
        )));
        return;
    }
    if crosses_itself(&corners(&outline)) {
        diagnostics.push(error(format!("slab {id} placement.outline crosses itself")));
    }
}
