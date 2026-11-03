//! Das Gefälle der Decke (#314, ADR 0013): `parameters.slopes`, a list of slope arrows, each
//! with its `start` [x, y], its `direction` [dx, dy] (of unit length, written so by the
//! kernel), its `slope` as a ratio (0.02 is 2 %) and an optional `layer`, the number of the
//! layer from the top (1 the topmost) whose top lies in slope; without one the whole slab
//! does. The arrow points the way the slab falls. At the start the slab lies where its
//! Base Storey, offset and Reference Side put it; from there its sloped face falls along the
//! direction and rises against it. The layers above a layer in slope follow it, those below
//! stay flat; for the whole slab every layer follows.
//!
//! Slope dividers (#315): `parameters.slopeDividers`, a list of straight lines `{ from, to }`
//! inside the outline (ridges and valleys), each from a point of the outline or of another
//! slope divider to another such point. They divide the outline into slope areas
//! (Gefälleflächen); each slope arrow slopes the slope area its start lies in, and a slope
//! area without an arrow lies flat. Without slope dividers the outline is the one slope area,
//! and a slab has at most one slope. Neighbouring slope areas meet at the same height along
//! their slope divider.

use serde_json::Value;

use super::outline::{slab_outline, vertices};
use super::typed::slab_top;
use crate::derivation::wall_layers;
use crate::numerical_interpretation::round_coordinate;
use crate::plane::{Point, TOLERANCE, add, distance, dot, scale, sub};
use crate::polygon::{
    Arc, Piece, Vertex, crosses_itself, crossings, encloses_area, holds, line_inside, ring_pieces,
    split,
};
use crate::project_settings::project_settings;
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;
use crate::{ProjectRecord, ProjectSnapshot};

/// How far beside a slope divider, or ahead of the start of an arrow on one, a point lies
/// that tells which slope area is on which side (metres).
const ASIDE: f64 = 1e-6;

/// How far apart two slope areas may lie at their slope divider and still meet (metres).
const HEIGHT_TOLERANCE: f64 = 1e-6;

/// The least thickness a layer in slope keeps over its slope area (metres).
const LEAST_THICKNESS: f64 = 1e-6;

/// The code of the warning of a slope of a flat roof below the minimum slope, by which the UI
/// tells it apart (its switch under Arbeitsumgebung › Hinweise).
const SMALL_SLOPE: &str = "smallSlope";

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

/// A slope of a slab as the typed slab parameters resolve it (#314): its arrow, the height of
/// its sloped face at the start, the top of the slab or of its layer `layer`, and the slope
/// area it slopes (#315).
#[derive(Debug, Clone, PartialEq)]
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
    /// The slope area (Gefällefläche) the arrow slopes (#315), the one its start lies in: a
    /// ring counter-clockwise, without slope dividers the outline itself. `None` for an arrow
    /// that slopes none, one outside the slab or after another in its slope area, which
    /// validation reports.
    pub area: Option<Vec<Vertex>>,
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

/// `[x, y]` of two numbers.
fn pair(value: &Value) -> Option<Point> {
    let [x, y] = value.as_array()?.as_slice() else {
        return None;
    };
    Some([x.as_f64()?, y.as_f64()?])
}

/// The slope arrows of the slab `json`: none without `parameters.slopes`; `None` unless it is
/// a list of entries each with `start` and `direction` of two numbers, a number `slope` and,
/// if there, a whole number `layer` of 0 or more.
pub(crate) fn slab_slopes(json: &Value) -> Option<Vec<SlopeEntry>> {
    let Some(slopes) = json.pointer("/parameters/slopes") else {
        return Some(Vec::new());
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

/// The slope dividers of the slab `json` (#315), each `[from, to]`: none without
/// `parameters.slopeDividers`; `None` unless it is a list of entries each with `from` and `to`
/// of two numbers.
pub(crate) fn slab_dividers(json: &Value) -> Option<Vec<[Point; 2]>> {
    let Some(dividers) = json.pointer("/parameters/slopeDividers") else {
        return Some(Vec::new());
    };
    dividers
        .as_array()?
        .iter()
        .map(|entry| Some([pair(entry.get("from")?)?, pair(entry.get("to")?)?]))
        .collect()
}

/// What is wrong with a slope divider (#315).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DividerDefect {
    /// Its ends are one point.
    NoLength,
    /// Part of it lies outside the outline or along it.
    Outside,
    /// One of its ends lies neither on the outline nor on another slope divider.
    OpenEnd,
}

/// What is wrong with each of `dividers`, the slope dividers of a slab with the outline
/// `outline` (a ring that does not cross itself), in their order: the first of no length,
/// outside the outline and an end in the open; `None` for a slope divider that divides.
fn divider_defects(outline: &[Vertex], dividers: &[[Point; 2]]) -> Vec<Option<DividerDefect>> {
    let boundary = ring_pieces(outline);
    let long = |[from, to]: [Point; 2]| distance(from, to) > TOLERANCE;
    dividers
        .iter()
        .enumerate()
        .map(|(index, &[from, to])| {
            if !long([from, to]) {
                return Some(DividerDefect::NoLength);
            }
            if !line_inside(outline, from, to) {
                return Some(DividerDefect::Outside);
            }
            let ends_on = |end: Point| {
                boundary.iter().any(|piece| piece.runs_through(end))
                    || dividers.iter().enumerate().any(|(other, &divider)| {
                        let [a, b] = divider;
                        other != index
                            && long(divider)
                            && Piece::Line { from: a, to: b }.runs_through(end)
                    })
            };
            (!(ends_on(from) && ends_on(to))).then_some(DividerDefect::OpenEnd)
        })
        .collect()
}

/// Whether slope dividers can divide the outline `outline`: it encloses an area and does not
/// cross itself; validation reports any other.
fn divides(outline: &[Vertex]) -> bool {
    encloses_area(outline) && !crosses_itself(outline)
}

/// The slope areas of a slab with the outline `outline` and the slope dividers `dividers`
/// (#315): the outline itself without slope dividers, or with slope dividers that cannot
/// divide it (validation reports them); else the areas they divide it into,
/// counter-clockwise, their corners rounded to 1e-9 so that neighbours share them exactly.
fn slope_areas(outline: &[Vertex], dividers: &[[Point; 2]]) -> Vec<Vec<Vertex>> {
    if dividers.is_empty()
        || !divides(outline)
        || divider_defects(outline, dividers)
            .iter()
            .any(Option::is_some)
    {
        return vec![outline.to_vec()];
    }
    split(outline, dividers)
        .into_iter()
        .map(|ring| {
            ring.into_iter()
                .map(|Vertex { point, bulge }| Vertex {
                    point: point.map(round_coordinate),
                    bulge,
                })
                .collect()
        })
        .collect()
}

/// Where an arrow lies among the slope areas of its slab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Placed {
    /// It slopes the slope area of this index.
    Area(usize),
    /// Its start lies in no slope area.
    Outside,
    /// Its slope area is sloped by the arrow of this index before it.
    Taken(usize),
}

/// Where each of `arrows`, each a start and a direction of unit length, lies among `areas`:
/// in the slope area that holds its start or, of several that have it on their common
/// boundary, the one its direction points into; an arrow whose slope area an arrow before it
/// slopes is [`Placed::Taken`].
fn placed(areas: &[Vec<Vertex>], arrows: &[(Point, Point)]) -> Vec<Placed> {
    let mut sloped_by: Vec<Option<usize>> = vec![None; areas.len()];
    arrows
        .iter()
        .enumerate()
        .map(|(index, &(start, direction))| {
            let holding: Vec<usize> = (0..areas.len())
                .filter(|&area| holds(&areas[area], start))
                .collect();
            let ahead = add(start, scale(direction, ASIDE));
            let area = holding
                .iter()
                .copied()
                .find(|&area| holding.len() > 1 && holds(&areas[area], ahead))
                .or(holding.first().copied());
            match area {
                None => Placed::Outside,
                Some(area) => match sloped_by[area] {
                    Some(before) => Placed::Taken(before),
                    None => {
                        sloped_by[area] = Some(index);
                        Placed::Area(area)
                    }
                },
            }
        })
        .collect()
}

/// The slopes of the slab `json` with the outline `outline` as the typed slab parameters have
/// them, with `top`, the height of its top face where it lies without slope, and the
/// thicknesses of its layers from the top: each with a direction of length, a slope of 0 or
/// more and a layer the slab has (the others are left out, for validation to report) and with
/// the slope area it slopes (#315); then the slope areas no slope slopes, which lie flat.
pub(crate) fn typed_slopes(
    json: &Value,
    outline: &[Vertex],
    top: f64,
    thicknesses: &[f64],
) -> (Vec<SlabSlope>, Vec<Vec<Vertex>>) {
    let mut slopes: Vec<SlabSlope> = slab_slopes(json)
        .unwrap_or_default()
        .iter()
        .filter_map(|entry| resolved(entry, top, thicknesses))
        .collect();
    let areas = slope_areas(outline, &slab_dividers(json).unwrap_or_default());
    let arrows: Vec<(Point, Point)> = slopes
        .iter()
        .map(|slope| (slope.start, slope.direction))
        .collect();
    let mut sloped = vec![false; areas.len()];
    for (slope, place) in slopes.iter_mut().zip(placed(&areas, &arrows)) {
        if let Placed::Area(area) = place {
            sloped[area] = true;
            slope.area = Some(areas[area].clone());
        }
    }
    let flat = areas
        .into_iter()
        .zip(sloped)
        .filter_map(|(area, sloped)| (!sloped).then_some(area))
        .collect();
    (slopes, flat)
}

/// The slope `entry` of a slab whose top face lies at `top` without slope, with the
/// thicknesses of its layers from the top, as the typed slab parameters have it, without its
/// slope area; `None` for a direction without length, a negative slope or a layer the slab
/// lacks.
fn resolved(entry: &SlopeEntry, top: f64, thicknesses: &[f64]) -> Option<SlabSlope> {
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
        area: None,
    })
}

/// The lowest and the highest point of the slab whose top face lies at `top` without slope,
/// `thickness` thick, over the ring `vertices` (its outline, or the slope area of the slope),
/// in `slope`: the face in slope reaches from its height at the far end to that at the near
/// end, and so do the layers that follow it; for a layer in slope the bottom stays where it
/// is.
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

/// The Validation Errors and Warnings of the slopes and the slope dividers of `record`, the
/// slab `json`: no list of slopes; per slope, in this order, a direction without length, a
/// negative slope, a layer the slab lacks; no list of slope dividers; per slope divider no
/// length, a part outside the outline and an end in the open (#315); a slope that starts
/// outside the slab; a slope of a layer that lets it run out to no thickness in its slope
/// area; without slope dividers more than one slope, with them two slopes in one slope area
/// and neighbouring slope areas that do not meet at the same height at their slope divider.
/// A slope of a flat roof (`function` `flatRoof`) below `minimumSlope` of the Project
/// Settings is a warning.
pub(super) fn validate_slopes(
    record: &ProjectRecord,
    json: &Value,
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let path = || Some(record.relative_path().to_path_buf());
    let mut error = |message: String| {
        diagnostics.push(ValidationDiagnostic::error(path(), message));
    };
    let Some(slopes) = slab_slopes(json) else {
        error(format!(
            "slab {id} parameters.slopes must be a list of slopes, each with start [x, y], \
             direction [dx, dy], slope and an optional layer"
        ));
        return;
    };
    let layers = wall_layers(snapshot, json).map(|layers| layers.len());
    let flat_roof = json
        .get("parameters")
        .and_then(|parameters| string_field(parameters, "function"))
        == Some("flatRoof");
    let minimum = project_settings(snapshot).minimum_slope;
    let mut warnings = Vec::new();
    for (index, slope) in slopes.iter().enumerate() {
        let number = index + 1;
        if slope.unit_direction().is_none() {
            error(format!(
                "slab {id} slope {number} must have a direction of some length"
            ));
        }
        if !(slope.slope >= 0.0 && slope.slope.is_finite()) {
            error(format!("slab {id} slope {number} must not be negative"));
        } else if flat_roof && per_cent_of(slope.slope) < minimum - TOLERANCE {
            warnings.push(
                ValidationDiagnostic::warning(
                    path(),
                    format!(
                        "slab {id} slope {number} of {} % is below the minimum slope of {} % \
                         for flat roofs",
                        per_cent(per_cent_of(slope.slope)),
                        per_cent(minimum)
                    ),
                )
                .with_code(SMALL_SLOPE),
            );
        }
        if let (Some(layer), Some(count)) = (slope.layer, layers)
            && !(1..=count).contains(&(layer as usize))
        {
            error(format!(
                "slab {id} slope {number} names layer {layer}, but the slab has {count} {}",
                if count == 1 { "layer" } else { "layers" }
            ));
        }
    }

    let Some(dividers) = slab_dividers(json) else {
        error(format!(
            "slab {id} parameters.slopeDividers must be a list of slope dividers, each with \
             from [x, y] and to [x, y]"
        ));
        diagnostics.extend(warnings);
        return;
    };
    // The slope areas need an outline that encloses an area without crossing itself;
    // validation of the outline reports any other.
    let outline = slab_outline(json)
        .map(|outline| vertices(&outline))
        .filter(|outline| divides(outline));
    let mut divided = true;
    if let Some(outline) = &outline {
        for (index, defect) in divider_defects(outline, &dividers).iter().enumerate() {
            let number = index + 1;
            let Some(defect) = defect else {
                continue;
            };
            divided = false;
            error(match defect {
                DividerDefect::NoLength => {
                    format!("slab {id} slope divider {number} must have some length")
                }
                DividerDefect::Outside => {
                    format!("slab {id} slope divider {number} must lie inside the outline")
                }
                DividerDefect::OpenEnd => format!(
                    "slab {id} slope divider {number} must end on the outline or on another \
                     slope divider"
                ),
            });
        }
    }

    if let Some(outline) = outline.filter(|_| divided) {
        let areas = slope_areas(&outline, &dividers);
        let numbered: Vec<(usize, Point, Point)> = slopes
            .iter()
            .enumerate()
            .filter_map(|(index, slope)| Some((index, slope.start, slope.unit_direction()?)))
            .collect();
        let arrows: Vec<(Point, Point)> = numbered
            .iter()
            .map(|&(_, start, direction)| (start, direction))
            .collect();
        let places = placed(&areas, &arrows);
        for (&(index, ..), place) in numbered.iter().zip(&places) {
            match *place {
                Placed::Outside => error(format!(
                    "slab {id} slope {} starts outside the slab",
                    index + 1
                )),
                Placed::Taken(before) if !dividers.is_empty() => error(format!(
                    "slab {id} slope {} and slope {} lie in one slope area, which may have \
                     one slope",
                    numbered[before].0 + 1,
                    index + 1
                )),
                Placed::Area(_) | Placed::Taken(_) => {}
            }
        }
        let thicknesses: Vec<f64> = wall_layers(snapshot, json)
            .unwrap_or_default()
            .iter()
            .map(|layer| layer.thickness())
            .collect();
        // A layer in slope keeps some thickness over its slope area; the whole slab in slope
        // keeps its own everywhere.
        for (&(index, start, direction), place) in numbered.iter().zip(&places) {
            let (Placed::Area(area), Some(layer)) = (*place, slopes[index].layer) else {
                continue;
            };
            let ratio = slopes[index].slope;
            let Some(&thickness) = (layer as usize)
                .checked_sub(1)
                .and_then(|layer| thicknesses.get(layer))
            else {
                continue;
            };
            if !(ratio > 0.0 && ratio.is_finite()) {
                continue;
            }
            let [_, far] = reach_along(&areas[area], start, direction);
            if ratio * far >= thickness - LEAST_THICKNESS {
                error(format!(
                    "slab {id} slope {} lets layer {layer} of {} m run out to no thickness {} m \
                     from its start",
                    index + 1,
                    number(thickness),
                    number(thickness / ratio)
                ));
            }
        }
        if !dividers.is_empty() {
            let top = slab_top(snapshot, json);
            // The number of the slope that slopes each slope area and the slope as the typed
            // parameters resolve it; `None` for a flat slope area.
            let mut slope_of: Vec<Option<(usize, SlabSlope)>> = vec![None; areas.len()];
            for (&(index, ..), place) in numbered.iter().zip(&places) {
                if let Placed::Area(area) = *place
                    && let Some(slope) = resolved(&slopes[index], top, &thicknesses)
                {
                    slope_of[area] = Some((index + 1, slope));
                }
            }
            check_heights(&outline, &dividers, &areas, &slope_of, top, |message| {
                error(format!("slab {id} {message}"));
            });
        }
    }

    if dividers.is_empty() && slopes.len() > 1 {
        error(format!(
            "slab {id} has {} slopes, but without slope dividers it may have one",
            slopes.len()
        ));
    }
    diagnostics.extend(warnings);
}

/// Reports to `report` each slope divider of `dividers` along which two of `areas`, the slope
/// areas of a slab with the outline `outline` and the top `top` without slope, both sloped by
/// a slope of `slope_of` (with its number), do not meet at the same height: the height of the
/// top of the slab over each at the ends of each part of the slope divider between the points
/// where others meet it. A slope area without a slope lies flat until it gets its arrow and
/// is not compared, so that the arrows can be set one after the other. One message per slope
/// divider, at its first point apart, the slope of the lower number first.
fn check_heights(
    outline: &[Vertex],
    dividers: &[[Point; 2]],
    areas: &[Vec<Vertex>],
    slope_of: &[Option<(usize, SlabSlope)>],
    top: f64,
    mut report: impl FnMut(String),
) {
    let mut reported = vec![false; dividers.len()];
    for (index, part) in divider_parts(outline, dividers) {
        if reported[index] {
            continue;
        }
        let Some([Some(first), Some(second)]) =
            beside(areas, &part).map(|sides| sides.map(|area| slope_of[area].as_ref()))
        else {
            continue;
        };
        let [(first, a), (second, b)] = if first.0 <= second.0 {
            [first, second]
        } else {
            [second, first]
        };
        // The top of the slab follows the face in slope with the layers above it.
        let height = |slope: &SlabSlope, point: Point| slope.height_at(point) + top - slope.height;
        let Some(point) = [part.from(), part.to()]
            .into_iter()
            .find(|&point| (height(a, point) - height(b, point)).abs() > HEIGHT_TOLERANCE)
        else {
            continue;
        };
        reported[index] = true;
        report(format!(
            "slope areas of slope {first} and slope {second} do not meet at the same height at \
             slope divider {} ({} m and {} m at [{}, {}])",
            index + 1,
            number(height(a, point)),
            number(height(b, point)),
            number(point[0]),
            number(point[1]),
        ));
    }
}

/// The parts of each of `dividers` between the points where the outline `outline` or another
/// slope divider meets it, each with the index of its slope divider, in their order.
fn divider_parts(outline: &[Vertex], dividers: &[[Point; 2]]) -> Vec<(usize, Piece)> {
    let boundary = ring_pieces(outline);
    let lines: Vec<Piece> = dividers
        .iter()
        .map(|&[from, to]| Piece::Line { from, to })
        .collect();
    let mut parts = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let (from, to) = (line.from(), line.to());
        let along = sub(to, from);
        let squared = dot(along, along);
        let mut shares: Vec<f64> = boundary
            .iter()
            .chain(
                lines
                    .iter()
                    .enumerate()
                    .filter(|&(other, _)| other != index)
                    .map(|(_, other)| other),
            )
            .flat_map(|other| crossings(line, other))
            .map(|point| dot(sub(point, from), along) / squared)
            .filter(|&share| share > 0.0 && share < 1.0)
            .chain([0.0, 1.0])
            .collect();
        shares.sort_by(f64::total_cmp);
        shares.dedup_by(|a, b| (*a - *b).abs() * squared.sqrt() <= TOLERANCE);
        parts.extend(shares.windows(2).map(|ends| {
            (
                index,
                Piece::Line {
                    from: add(from, scale(along, ends[0])),
                    to: add(from, scale(along, ends[1])),
                },
            )
        }));
    }
    parts
}

/// The indices of the slope areas among `areas` left and right of the straight `part` of a
/// slope divider, found [`ASIDE`] of its middle; `None` where a side has none or both the
/// same.
fn beside(areas: &[Vec<Vertex>], part: &Piece) -> Option<[usize; 2]> {
    let (from, to) = (part.from(), part.to());
    let along = sub(to, from);
    let middle = scale(add(from, to), 0.5);
    let left = scale([-along[1], along[0]], ASIDE / distance(from, to));
    let area_at = |point: Point| (0..areas.len()).find(|&area| holds(&areas[area], point));
    let sides = [area_at(add(middle, left))?, area_at(sub(middle, left))?];
    (sides[0] != sides[1]).then_some(sides)
}

/// `value` as text, rounded to 1e-6 and without trailing zeros, e.g. „-0.04“ or „2“.
fn number(value: f64) -> String {
    let rounded = (value * 1e6).round() / 1e6 + 0.0;
    format!("{rounded}")
}

/// `value` per cent as text, rounded to 1e-6 and without trailing zeros, e.g. „1.5“.
fn per_cent(value: f64) -> String {
    number(value)
}

/// The slope `ratio` (0.02) in per cent (2), as `minimumSlope` of the Project Settings has it.
fn per_cent_of(ratio: f64) -> f64 {
    ratio * 100.0
}
