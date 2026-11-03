//! Das Gefälle der Decke (#314, ADR 0013): `parameters.slopes`, a list of slope arrows, each
//! with its `start` [x, y], its `direction` [dx, dy] (of unit length, written so by the
//! kernel), its `slope` as a ratio (0.02 is 2 %) and an optional `layer`, the number of the
//! layer from the top (1 the topmost) whose top lies in slope; without one the whole slab
//! does. The arrow points the way the slab falls. At the start the slab lies where its
//! Base Storey, offset and Reference Side put it; from there its sloped face falls along the
//! direction and rises against it. The layers above a layer in slope follow it, those below
//! stay flat; for the whole slab every layer follows. Without slope dividers (#315) a slab
//! has at most one slope.

use serde_json::Value;

use crate::derivation::wall_layers;
use crate::plane::{Point, TOLERANCE, dot};
use crate::polygon::{Arc, Piece, Vertex, ring_pieces};
use crate::project_settings::project_settings;
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;
use crate::{ProjectRecord, ProjectSnapshot};

/// One slope arrow of `parameters.slopes` as the file has it, its direction of any length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SlopeEntry {
    pub(crate) start: Point,
    pub(crate) direction: Point,
    pub(crate) slope: f64,
    pub(crate) layer: Option<u32>,
}

impl SlopeEntry {
    /// The direction scaled to unit length; `None` for one shorter than [`TOLERANCE`].
    pub(crate) fn unit_direction(&self) -> Option<Point> {
        unit(self.direction)
    }
}

/// `direction` scaled to unit length; `None` for one shorter than [`TOLERANCE`] or not finite.
pub(crate) fn unit(direction: Point) -> Option<Point> {
    let length = direction[0].hypot(direction[1]);
    (length > TOLERANCE && length.is_finite())
        .then(|| [direction[0] / length, direction[1] / length])
}

/// A slope of a slab as the typed slab parameters resolve it (#314): its arrow and the
/// height of its sloped face at the start, the top of the slab or of its layer `layer`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlabSlope {
    /// Start of the arrow in plan, `[x, y]`.
    pub start: Point,
    /// The way the slab falls, of unit length.
    pub direction: Point,
    /// The slope as a ratio of height to length, 0 or more (0.02 is 2 %).
    pub slope: f64,
    /// The number of the layer in slope from the top (1 the topmost); `None` for the whole
    /// slab.
    pub layer: Option<u32>,
    /// Height of the sloped face at the start (metres): the top of the slab, or of the layer
    /// `layer`, where the slab lies without slope.
    pub height: f64,
}

impl SlabSlope {
    /// The height of the sloped face at `point` in plan: lower along the direction, higher
    /// against it.
    pub fn height_at(&self, point: Point) -> f64 {
        self.height - self.slope * along(self.direction, self.start, point)
    }

    /// The normal of the plane of the sloped face, pointing up: `[slope · dx, slope · dy, 1]`.
    pub fn normal(&self) -> [f64; 3] {
        [
            self.slope * self.direction[0],
            self.slope * self.direction[1],
            1.0,
        ]
    }
}

/// How far `point` lies from `start` along `direction`.
fn along(direction: Point, start: Point, point: Point) -> f64 {
    dot(direction, [point[0] - start[0], point[1] - start[1]])
}

/// The least and the greatest distance along `direction` (of unit length) from `start` of
/// the ring `vertices`: of its corners and of the points of its arcs farthest that way.
pub(crate) fn reach_along(vertices: &[Vertex], start: Point, direction: Point) -> [f64; 2] {
    let mut points: Vec<Point> = vertices.iter().map(|vertex| vertex.point).collect();
    for piece in ring_pieces(vertices) {
        if let Piece::Arc { arc, .. } = piece {
            points.extend(farthest_on(&arc, direction));
        }
    }
    points
        .iter()
        .fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], &point| {
            let distance = along(direction, start, point);
            [low.min(distance), high.max(distance)]
        })
}

/// The points of `arc` farthest along and against `direction`, where it has them.
fn farthest_on(arc: &Arc, direction: Point) -> Vec<Point> {
    [direction, [-direction[0], -direction[1]]]
        .into_iter()
        .map(|towards| {
            [
                arc.centre[0] + arc.radius * towards[0],
                arc.centre[1] + arc.radius * towards[1],
            ]
        })
        .filter(|&point| arc.contains(point))
        .collect()
}

/// The slope arrows of the slab `json`: none without `parameters.slopes`; `None` unless it is
/// a list of entries each with `start` and `direction` of two numbers, a number `slope` and,
/// if there, a whole number `layer` of 0 or more.
pub(crate) fn slab_slopes(json: &Value) -> Option<Vec<SlopeEntry>> {
    let Some(slopes) = json.pointer("/parameters/slopes") else {
        return Some(Vec::new());
    };
    let pair = |value: &Value| -> Option<Point> {
        let [x, y] = value.as_array()?.as_slice() else {
            return None;
        };
        Some([x.as_f64()?, y.as_f64()?])
    };
    slopes
        .as_array()?
        .iter()
        .map(|entry| {
            let layer = match entry.get("layer") {
                None => None,
                Some(layer) => Some(u32::try_from(layer.as_u64()?).ok()?),
            };
            Some(SlopeEntry {
                start: pair(entry.get("start")?)?,
                direction: pair(entry.get("direction")?)?,
                slope: entry.get("slope")?.as_f64()?,
                layer,
            })
        })
        .collect()
}

/// The slopes of the slab `json` as the typed slab parameters have them, with `top`, the
/// height of its top face where it lies without slope, and the thicknesses of its layers
/// from the top: each with a direction of length, a slope of 0 or more and a layer the slab
/// has; the others are left out, for validation to report.
pub(crate) fn typed_slopes(json: &Value, top: f64, thicknesses: &[f64]) -> Vec<SlabSlope> {
    slab_slopes(json)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|entry| {
            let direction = entry.unit_direction()?;
            if !(entry.slope >= 0.0 && entry.slope.is_finite()) {
                return None;
            }
            let above = match entry.layer {
                None => 0.0,
                Some(layer) => {
                    let index = usize::try_from(layer).ok()?.checked_sub(1)?;
                    if index >= thicknesses.len() {
                        return None;
                    }
                    thicknesses[..index].iter().sum()
                }
            };
            Some(SlabSlope {
                start: entry.start,
                direction,
                slope: entry.slope,
                layer: entry.layer,
                height: top - above,
            })
        })
        .collect()
}

/// The lowest and the highest point of the slab whose top face lies at `top` without slope,
/// `thickness` thick and with the outline `vertices`, in `slope`: the face in slope reaches
/// from its height at the far end to that at the near end, and so do the layers that follow
/// it; for a layer in slope the bottom stays where it is.
pub(crate) fn z_extent(
    slope: &SlabSlope,
    vertices: &[Vertex],
    top: f64,
    thickness: f64,
) -> [f64; 2] {
    let [near, far] = reach_along(vertices, slope.start, slope.direction);
    let rise = top - slope.height;
    let high = slope.height - slope.slope * near + rise;
    let low = match slope.layer {
        None => slope.height - slope.slope * far - thickness,
        Some(_) => top - thickness,
    };
    [low, high]
}

/// The Validation Errors and Warnings of the slopes of `record`, the slab `json`: no list of
/// slopes; per slope, in this order, a direction without length, a negative slope, a layer
/// the slab lacks; more than one slope (there are no slope dividers yet, #315). A slope of a
/// flat roof (`function` `flatRoof`) below `minimumSlope` of the Project Settings is a
/// warning.
pub(super) fn validate_slopes(
    record: &ProjectRecord,
    json: &Value,
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let path = || Some(record.relative_path().to_path_buf());
    let Some(slopes) = slab_slopes(json) else {
        diagnostics.push(ValidationDiagnostic::error(
            path(),
            format!(
                "slab {id} parameters.slopes must be a list of slopes, each with start [x, y], \
                 direction [dx, dy], slope and an optional layer"
            ),
        ));
        return;
    };
    let layers = wall_layers(snapshot, json).map(|layers| layers.len());
    let flat_roof = json
        .get("parameters")
        .and_then(|parameters| string_field(parameters, "function"))
        == Some("flatRoof");
    let minimum = project_settings(snapshot).minimum_slope;
    for (index, slope) in slopes.iter().enumerate() {
        let number = index + 1;
        if slope.unit_direction().is_none() {
            diagnostics.push(ValidationDiagnostic::error(
                path(),
                format!("slab {id} slope {number} must have a direction of some length"),
            ));
        }
        if !(slope.slope >= 0.0 && slope.slope.is_finite()) {
            diagnostics.push(ValidationDiagnostic::error(
                path(),
                format!("slab {id} slope {number} must not be negative"),
            ));
        } else if flat_roof && slope.slope * 100.0 < minimum - TOLERANCE {
            diagnostics.push(ValidationDiagnostic::warning(
                path(),
                format!(
                    "slab {id} slope {number} of {} % is below the minimum slope of {} % \
                     for flat roofs",
                    per_cent(slope.slope * 100.0),
                    per_cent(minimum)
                ),
            ));
        }
        if let (Some(layer), Some(count)) = (slope.layer, layers)
            && !(1..=count).contains(&(layer as usize))
        {
            diagnostics.push(ValidationDiagnostic::error(
                path(),
                format!(
                    "slab {id} slope {number} names layer {layer}, but the slab has {count} {}",
                    if count == 1 { "layer" } else { "layers" }
                ),
            ));
        }
    }
    if slopes.len() > 1 {
        diagnostics.push(ValidationDiagnostic::error(
            path(),
            format!(
                "slab {id} has {} slopes, but without slope dividers it may have one",
                slopes.len()
            ),
        ));
    }
}

/// `value` per cent as text, rounded to 1e-6 and without trailing zeros, e.g. „1.5“.
fn per_cent(value: f64) -> String {
    let rounded = (value * 1e6).round() / 1e6 + 0.0;
    format!("{rounded}")
}
