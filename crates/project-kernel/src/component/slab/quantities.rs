//! Die Mengen der Decke (#318), Derived Outputs, nie gespeichert. Flache Schlüssel in Metern,
//! Quadrat- und Kubikmetern, auf 1e-6 gerundet:
//!
//! - `areaGross`: Grundrissfläche des Außenumrisses; `areaNet`: ohne die Aussparungen.
//! - `perimeter`: Länge des Außenumrisses (Bögen nach ihrer Länge), ohne Aussparungen.
//! - `edgeArea`: Fläche der Kanten des Außenumrisses, je Kante Länge mal Dicke an der Kante,
//!   geteilt durch den Kosinus des Kantenwinkels; die Dicke an der Kante ist bei einer Schicht
//!   im Gefälle ihr Mittel entlang der Kante.
//! - `volumeNet`: Volumen ohne Aussparungen, mit Gefälle (je Gefällefläche Fläche mal mittlere
//!   Dicke) und mit den Kantenwinkeln.
//! - je Schicht `layer<n>Area` und `layer<n>Volume`, `n` ab 1 von oben: Grundrissfläche netto
//!   der Oberseite der Schicht und ihr Volumen netto. Eine Schicht im Gefälle rechnet mit ihrer
//!   mittleren Dicke je Gefällefläche (Dicke im Schwerpunkt der Fläche ohne Aussparungen).
//!
//! Dazu bleiben `area` (= `areaNet`), `thickness` (Gesamtdicke ohne Gefälle) und `volume`
//! (= `volumeNet`) seit #303/#307 wie sie waren.

use std::collections::BTreeMap;

use serde_json::Value;

use super::cutouts::slab_cutouts;
use super::edge_angle::{leans, ring_at_depth};
use super::leaning_volume::{LeaningPart, layer_volume as leaning_layer_volume, part_shifts};
use super::outline::{OutlinePoint, slab_outline, vertices};
use super::slopes::{SlabSlope, typed_slopes};
use super::typed::slab_top;
use crate::ProjectSnapshot;
use crate::component::shape::round_quantity;
use crate::component::thickness::object_thickness;
use crate::derivation::wall_layers;
use crate::plane::{Point, dot};
use crate::polygon::{Piece, Vertex, difference, moments, perimeter, ring_pieces, signed_area};

/// `[area, ∫x, ∫y]` of a region, see [`moments`].
type Moments = [f64; 3];

fn counter_clockwise(moments: Moments) -> Moments {
    if moments[0] < 0.0 {
        moments.map(|m| -m)
    } else {
        moments
    }
}

/// The moments of `part`, a ring, without the cut-outs: what a cut-out takes of it is the
/// cut-out less what lies outside the part (`difference`, whose holes count negative).
fn net_moments(part: &[Vertex], cutouts: &[Vec<Vertex>]) -> Moments {
    let mut net = counter_clockwise(moments(part));
    for cutout in cutouts {
        let inside = counter_clockwise(moments(cutout));
        let outside = difference(cutout, part)
            .iter()
            .map(|ring| moments(ring))
            .fold([0.0; 3], |a, b| [a[0] + b[0], a[1] + b[1], a[2] + b[2]]);
        for index in 0..3 {
            net[index] -= inside[index] - outside[index];
        }
    }
    net
}

/// A slope area of the slab: the ring and the slope over it, none where it lies flat.
struct Part<'a> {
    ring: Vec<Vertex>,
    slope: Option<&'a SlabSlope>,
}

/// The integral over `moments` of the thickness of the layer `index` (thickness `thickness`):
/// the layer in slope has the thickness of the layer plus how far its top lies above or below
/// the top at the start of the arrow, a linear function of the plan; every other layer its
/// own thickness.
fn layer_volume(moments: Moments, index: usize, thickness: f64, slope: Option<&SlabSlope>) -> f64 {
    let mut volume = thickness * moments[0];
    if let Some(slope) = slope
        && slope
            .layer
            .and_then(|layer| (layer as usize).checked_sub(1))
            == Some(index)
    {
        let reach = dot(slope.direction, [moments[1], moments[2]])
            - dot(slope.direction, slope.start) * moments[0];
        volume -= slope.slope * reach;
    }
    volume
}

/// How much thicker the slab is at `point` than its layers say where a layer is in slope.
fn extra_thickness(slope: Option<&SlabSlope>, point: Point) -> f64 {
    match slope {
        Some(slope) if slope.layer.is_some() => slope.height_at(point) - slope.height,
        _ => 0.0,
    }
}

pub(super) fn slab_quantities(snapshot: &ProjectSnapshot, json: &Value) -> BTreeMap<String, f64> {
    let mut quantities = BTreeMap::new();
    let Some(outline) = slab_outline(json) else {
        return quantities;
    };
    let ring = vertices(&outline);
    let cutout_points = slab_cutouts(json).unwrap_or_default();
    let cutouts: Vec<Vec<Vertex>> = cutout_points
        .iter()
        .map(|cutout| vertices(cutout))
        .collect();
    let gross = counter_clockwise(moments(&ring))[0];
    let net = gross
        - cutouts
            .iter()
            .map(|cutout| counter_clockwise(moments(cutout))[0])
            .sum::<f64>();
    quantities.insert("areaGross".to_string(), round_quantity(gross));
    quantities.insert("areaNet".to_string(), round_quantity(net));
    quantities.insert("area".to_string(), round_quantity(net));
    quantities.insert("perimeter".to_string(), round_quantity(perimeter(&ring)));

    // Without a readable thickness there is no volume (and no layer).
    let (Some(_), Some(layers)) = (
        object_thickness(snapshot, json),
        wall_layers(snapshot, json),
    ) else {
        return quantities;
    };
    let thicknesses: Vec<f64> = layers.iter().map(|layer| layer.thickness()).collect();
    let thickness: f64 = thicknesses.iter().sum();
    quantities.insert("thickness".to_string(), round_quantity(thickness));

    let top = slab_top(snapshot, json);
    let (slopes, flat_areas) = typed_slopes(json, &ring, top, &thicknesses);
    let parts: Vec<Part> = slopes
        .iter()
        .filter_map(|slope| {
            Some(Part {
                ring: slope.area.clone()?,
                slope: Some(slope),
            })
        })
        .chain(
            flat_areas
                .into_iter()
                .map(|ring| Part { ring, slope: None }),
        )
        .collect();
    let part_moments: Vec<Moments> = parts
        .iter()
        .map(|part| net_moments(&part.ring, &cutouts))
        .collect();

    // Where an edge leans (#313) the layers are cut by the planes of the faces, which the
    // slices of `leaning_volume.rs` count; else the moments of the slope areas are exact.
    let leaning = leans(&outline) || cutout_points.iter().any(|cutout| leans(cutout));
    let leaning_parts: Vec<LeaningPart> = if leaning {
        parts
            .iter()
            .map(|part| LeaningPart {
                shifts: part_shifts(&part.ring, &outline),
                ring: part.ring.clone(),
                slope: part.slope,
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut volume = 0.0;
    let mut depth = 0.0;
    for (index, &layer) in thicknesses.iter().enumerate() {
        let layer_volume: f64 = if leaning {
            leaning_layer_volume(&leaning_parts, &cutout_points, index, &thicknesses, top)
        } else {
            parts
                .iter()
                .zip(&part_moments)
                .map(|(part, &moments)| layer_volume(moments, index, layer, part.slope))
                .sum()
        };
        volume += layer_volume;
        let n = index + 1;
        let layer_area = area_at_depth(&outline, &cutout_points, depth).unwrap_or(net);
        depth += layer;
        quantities.insert(format!("layer{n}Area"), round_quantity(layer_area));
        quantities.insert(format!("layer{n}Volume"), round_quantity(layer_volume));
    }
    quantities.insert("volumeNet".to_string(), round_quantity(volume));
    quantities.insert("volume".to_string(), round_quantity(volume));
    quantities.insert(
        "edgeArea".to_string(),
        round_quantity(edge_area(&outline, &parts, thickness)),
    );
    quantities
}

/// The plan area of the slab without its cut-outs at `depth` metres below its top face, where
/// the edges lean (#313); `None` where a ring cannot be offset.
fn area_at_depth(
    outline: &[OutlinePoint],
    cutouts: &[Vec<OutlinePoint>],
    depth: f64,
) -> Option<f64> {
    let area = signed_area(&ring_at_depth(outline, depth, false)?).abs();
    cutouts.iter().try_fold(area, |area, cutout| {
        Some(area - signed_area(&ring_at_depth(cutout, depth, true)?).abs())
    })
}

/// The area of the edges of the outline: each piece of a slope area that lies on a piece of
/// the outline, its length times the thickness of the slab along it over the cosine of the
/// edge angle of that piece of the outline.
fn edge_area(outline: &[OutlinePoint], parts: &[Part], thickness: f64) -> f64 {
    let outline_pieces = ring_pieces(&vertices(outline));
    let mut area = 0.0;
    for part in parts {
        for piece in ring_pieces(&part.ring) {
            let middle = match piece {
                Piece::Line { from, to } => [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0],
                Piece::Arc { arc, .. } => arc.point_at(arc.start_angle + arc.sweep / 2.0),
            };
            let Some(index) = outline_pieces
                .iter()
                .position(|other| other.runs_through(middle))
            else {
                continue;
            };
            let along = thickness + extra_thickness(part.slope, piece.mean_point());
            area += piece.length() * along / edge_cosine(&outline[index]);
        }
    }
    area
}

/// The cosine of the edge angle of the piece from `point`; 1 for an arc or without angle.
fn edge_cosine(point: &OutlinePoint) -> f64 {
    match point.edge_angle {
        Some(angle) if point.bulge == 0.0 => angle.to_radians().cos(),
        _ => 1.0,
    }
}
