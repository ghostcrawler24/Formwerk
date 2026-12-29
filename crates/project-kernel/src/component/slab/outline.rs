//! Der Umriss der Decke (#303, ADR 0013): `placement.outline`, a closed ring of points in the
//! project's frame, each with the bulge of the piece to the next point (0 straight), the
//! last point joined back to the first. The old rectangle from `parameters.size` [width,
//! depth] still reads as an outline from the origin, and every change that edits such a slab
//! writes it as an outline (US 78); a slab with both is a Validation Error.
//! A piece with a bulge other than 0 is an arc (#304); a circle is two points with bulge 1.
//! The cut-outs (`cutouts.rs`, #307) are rings in the same format.

use serde::Serialize;
use serde_json::Value;

use crate::ProjectRecord;
use crate::derivation::number_array2_field;
use crate::plane::Point;
use crate::polygon::{Vertex, crosses_itself, encloses_area, outer_points, signed_area};
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;

/// One point of the outline of a slab: where it lies in plan and the bulge of the piece from
/// it to the next point, the tangent of a quarter of the arc's central angle (0 straight),
/// and the edge angle of that piece (#313).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct OutlinePoint {
    /// `[x, y]` in metres, in the project's frame.
    pub point: Point,
    /// The bulge of the piece to the next point, 0 for a straight one.
    pub bulge: f64,
    /// The edge angle of the piece to the next point, `edgeAngle` (#313): how far its face
    /// leans from upright in degrees, positive where its top reaches farther out of the slab
    /// than its bottom (see `edge_angle.rs`); `None` upright.
    #[serde(rename = "edgeAngle", skip_serializing_if = "Option::is_none")]
    pub edge_angle: Option<f64>,
}

/// The outline of the slab `json`: `placement.outline`, else the rectangle of
/// `parameters.size` from the origin, else 1 × 1 m (the prototype's). `None` if
/// `placement.outline` is there but no list of points with `point` [x, y] and `bulge`.
pub(crate) fn slab_outline(json: &Value) -> Option<Vec<OutlinePoint>> {
    match json.pointer("/placement/outline") {
        Some(outline) => read_outline(outline),
        None => {
            let [width, depth] = json
                .get("parameters")
                .and_then(|parameters| number_array2_field(parameters, "size"))
                .unwrap_or([1.0, 1.0]);
            Some(
                [[0.0, 0.0], [width, 0.0], [width, depth], [0.0, depth]]
                    .map(|point| OutlinePoint {
                        point,
                        bulge: 0.0,
                        edge_angle: None,
                    })
                    .to_vec(),
            )
        }
    }
}

/// Whether the 3D Object record `json` is a slab in the old format (US 78): one with
/// `parameters.size` and without `placement.outline`, read as the rectangle of the size (see
/// [`slab_outline`]). A slab with neither stays the prototype's, without points in plan.
pub(crate) fn has_old_outline(json: &Value) -> bool {
    string_field(json, "type") == Some("slab")
        && json.pointer("/placement/outline").is_none()
        && json.pointer("/parameters/size").is_some()
}

/// Writes the slab `json` in the old format (see [`has_old_outline`]) as an outline: its
/// rectangle from the origin, as it reads, into `placement.outline`, and `parameters.size`
/// goes. Every change that edits a slab does so first (`connection.rs`, `component_copies.rs`),
/// „CAD-Attribute ergänzen“ for every slab at once. Whether it did; any other record, and one
/// without a `placement`, stays as it is.
pub(crate) fn write_old_outline(json: &mut Value) -> bool {
    if !has_old_outline(json) {
        return false;
    }
    let Some(outline) = slab_outline(json) else {
        return false;
    };
    let Some(placement) = json.get_mut("placement").and_then(Value::as_object_mut) else {
        return false;
    };
    placement.insert(
        "outline".into(),
        serde_json::to_value(outline).expect("an outline is JSON"),
    );
    if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) {
        parameters.shift_remove("size");
    }
    true
}

/// The points of `outline`, the outline or a cut-out; `None` unless every one has `point` of
/// two numbers and a number `bulge`, and a number `edgeAngle` where it has one.
pub(super) fn read_outline(outline: &Value) -> Option<Vec<OutlinePoint>> {
    outline
        .as_array()?
        .iter()
        .map(|entry| {
            let point = entry.get("point")?.as_array()?;
            let [x, y] = point.as_slice() else {
                return None;
            };
            let edge_angle = match entry.get("edgeAngle") {
                Some(angle) => Some(angle.as_f64()?),
                None => None,
            };
            Some(OutlinePoint {
                point: [x.as_f64()?, y.as_f64()?],
                bulge: entry.get("bulge")?.as_f64()?,
                edge_angle,
            })
        })
        .collect()
}

/// `outline` as a ring of the plan math, its corners with their bulges; for the geometry as
/// `project_kernel::outline_vertices`.
pub fn vertices(outline: &[OutlinePoint]) -> Vec<Vertex> {
    outline
        .iter()
        .map(|point| Vertex {
            point: point.point,
            bulge: point.bulge,
        })
        .collect()
}

/// The area `outline` encloses, in square metres, whichever way it runs, its arcs counted
/// exactly.
pub(crate) fn outline_area(outline: &[OutlinePoint]) -> f64 {
    signed_area(&vertices(outline)).abs()
}

/// The points of `outline` farthest out: its corners and the outermost points of its arcs.
pub(crate) fn outline_extent(outline: &[OutlinePoint]) -> Vec<Point> {
    outer_points(&vertices(outline))
}

/// The Validation Errors of the outline of `record`, the slab `json`, in this order: outline
/// and size together; an outline that is no list of points with bulges, has fewer than three
/// points (two joined by an arc are enough, e.g. a circle), encloses no area or crosses
/// itself, each the last check if it fails.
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
    validate_ring(record, json, "placement.outline", &outline, diagnostics);
}

/// The Validation Errors of `ring`, the outline or a cut-out of the slab `json` called `what`
/// in the messages: fewer than three points (two joined by an arc are enough, e.g. a
/// circle), no area or crossing itself, each the last check if it fails.
pub(super) fn validate_ring(
    record: &ProjectRecord,
    json: &Value,
    what: &str,
    ring: &[OutlinePoint],
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let error = |message: String| {
        ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
    };
    let arc = ring.iter().any(|point| point.bulge != 0.0);
    if ring.len() < 3 && !(ring.len() == 2 && arc) {
        diagnostics.push(error(format!(
            "slab {id} {what} must have at least 3 points"
        )));
        return;
    }
    let vertices = vertices(ring);
    if !encloses_area(&vertices) {
        diagnostics.push(error(format!("slab {id} {what} must enclose an area")));
        return;
    }
    if crosses_itself(&vertices) {
        diagnostics.push(error(format!("slab {id} {what} crosses itself")));
    }
}
