//! Das Volumen einer Schicht der Decke mit geneigten Kanten und Gefälle (#318), so wie
//! `geometry::SlabBody` sie baut: die Fläche einer Kante ist die Ebene durch die Kante auf der
//! Höhe `top` der Oberkante (am Startpunkt des Gefälles, #313), je Gefällefläche eigener Körper,
//! an Teilungslinien senkrecht. Auf der Höhe `z` liegt die Schicht daher im Ring der
//! Gefällefläche, dessen geneigte Abschnitte um `Neigung · (top − z)` verschoben sind
//! ([`offset_each`]), zwischen den Ebenen ihrer Unterseite und ihrer Oberseite; Aussparungen
//! sind ebenso verschoben. Die Fläche dieses Schnitts ist stückweise quadratisch in `z`; das
//! Volumen ist ihr Integral nach `z` (Simpson mit [`STEPS`] Schritten je Schicht, der Fehler
//! an den Knicken bleibt unter 1e-7 m³).

use super::edge_angle::lean;
use super::outline::{OutlinePoint, vertices};
use super::slopes::SlabSlope;
use crate::plane::{Point, dot};
use crate::polygon::{
    Piece, Vertex, arc_middle, difference, offset_each, outer_points, ring_pieces, signed_area,
};

/// The number of steps (even) the area of the slices of a layer is integrated in.
const STEPS: usize = 256;

/// A plane over the plan: the height `c + g · p`.
#[derive(Clone, Copy)]
struct Face {
    c: f64,
    g: Point,
}

impl Face {
    fn flat(z: f64) -> Self {
        Self { c: z, g: [0.0; 2] }
    }

    fn at(&self, point: Point) -> f64 {
        self.c + dot(self.g, point)
    }

    fn lifted(self, by: f64) -> Self {
        Self {
            c: self.c + by,
            ..self
        }
    }
}

/// The plane of the sloped face of `slope`, through its start at its height.
fn plane_of(slope: &SlabSlope) -> Face {
    let g = [
        -slope.slope * slope.direction[0],
        -slope.slope * slope.direction[1],
    ];
    Face {
        c: slope.height - dot(g, slope.start),
        g,
    }
}

/// The underside and the top of the layer `index` over a slope area with `slope`, as
/// `SlabBody` cuts them: `depths[k]` is how far the top of layer `k` lies below the top of the
/// slab, `top` the height of the top of the slab without slope.
fn faces(slope: Option<&SlabSlope>, index: usize, depths: &[f64], top: f64) -> (Face, Face) {
    let flat = (
        Face::flat(top - depths[index + 1]),
        Face::flat(top - depths[index]),
    );
    let Some(slope) = slope else {
        return flat;
    };
    let layer = slope
        .layer
        .and_then(|layer| (layer as usize).checked_sub(1));
    let shifted = |face_depth: f64| {
        plane_of(slope).lifted(depths[layer.unwrap_or(0).min(depths.len() - 1)] - face_depth)
    };
    match layer {
        Some(layer) if index > layer => flat,
        Some(layer) if index == layer => (flat.0, shifted(depths[index])),
        _ => (shifted(depths[index + 1]), shifted(depths[index])),
    }
}

/// The part of the plane beyond the line `n · p = k` (`n` of unit length) as a big rectangle,
/// the side where `n · p < k`.
fn below_line(normal: Point, k: f64, reach: f64) -> Vec<Vertex> {
    let along = [-normal[1], normal[0]];
    let base = [normal[0] * k, normal[1] * k];
    let corner = |a: f64, n: f64| Vertex {
        point: [
            base[0] + along[0] * a + normal[0] * n,
            base[1] + along[1] * a + normal[1] * n,
        ],
        bulge: 0.0,
    };
    vec![
        corner(-reach, 0.0),
        corner(reach, 0.0),
        corner(reach, -reach),
        corner(-reach, -reach),
    ]
}

/// The rings of `rings` where `z` lies at most at the top `face` (`up`), or at least at the
/// underside `face`: the rings cut by the plane's height line.
fn cut(rings: Vec<Vec<Vertex>>, face: &Face, z: f64, up: bool, reach: f64) -> Vec<Vec<Vertex>> {
    let length = face.g[0].hypot(face.g[1]);
    if length < 1e-12 {
        return rings;
    }
    // Top: keep where c + g·p >= z, i.e. remove g·p < z - c. Underside: keep where
    // c + g·p <= z, i.e. remove -g·p < c - z.
    let (normal, k) = if up {
        (
            [face.g[0] / length, face.g[1] / length],
            (z - face.c) / length,
        )
    } else {
        (
            [-face.g[0] / length, -face.g[1] / length],
            (face.c - z) / length,
        )
    };
    let removed = below_line(normal, k, reach);
    rings
        .iter()
        .flat_map(|ring| difference(ring, &removed))
        .collect()
}

/// `ring` with each piece moved by `shift · rise` metres out of its area (`rise` is how far
/// the slice lies below the reference height).
fn moved(ring: &[Vertex], shifts: &[f64], rise: f64) -> Vec<Vertex> {
    let distances: Vec<f64> = shifts.iter().map(|shift| shift * rise).collect();
    offset_each(ring, &distances).map_or_else(|| ring.to_vec(), |(moved, _)| moved)
}

/// A slope area of the slab for the volume: its ring, the slope over it and how far each piece
/// moves out per metre down.
pub(super) struct LeaningPart<'a> {
    pub(super) ring: Vec<Vertex>,
    pub(super) slope: Option<&'a SlabSlope>,
    pub(super) shifts: Vec<f64>,
}

/// How far each piece of `ring`, a part of `outline`, moves out per metre down: that of the
/// piece of the outline it lies on, 0 along a slope divider.
pub(super) fn part_shifts(ring: &[Vertex], outline: &[OutlinePoint]) -> Vec<f64> {
    let pieces = ring_pieces(&vertices(outline));
    let shifts: Vec<f64> = outline.iter().map(|point| -lean(point)).collect();
    (0..ring.len())
        .map(|index| {
            let Vertex { point: from, bulge } = ring[index];
            let middle = arc_middle(from, ring[(index + 1) % ring.len()].point, bulge);
            pieces
                .iter()
                .position(|piece: &Piece| piece.runs_through(middle))
                .map_or(0.0, |piece| shifts[piece])
        })
        .collect()
}

/// The volume of the layer `index` (thicknesses `thicknesses`, the slab's top at `top`) over
/// `parts`, less the cut-outs `cutouts`.
pub(super) fn layer_volume(
    parts: &[LeaningPart],
    cutouts: &[Vec<OutlinePoint>],
    index: usize,
    thicknesses: &[f64],
    top: f64,
) -> f64 {
    let mut depths = vec![0.0];
    for thickness in thicknesses {
        depths.push(depths[depths.len() - 1] + thickness);
    }
    let layer_faces: Vec<(Face, Face)> = parts
        .iter()
        .map(|part| faces(part.slope, index, &depths, top))
        .collect();
    let cutout_rings: Vec<(Vec<Vertex>, Vec<f64>)> = cutouts
        .iter()
        .map(|cutout| {
            (
                vertices(cutout),
                cutout.iter().map(lean).collect::<Vec<f64>>(),
            )
        })
        .collect();

    // The heights the layer reaches over the points of the parts, and how far the leaning
    // pieces may take it beyond them.
    let mut points: Vec<Point> = Vec::new();
    for part in parts {
        points.extend(outer_points(&part.ring));
    }
    let reach = points
        .iter()
        .flat_map(|point| point.iter())
        .fold(1.0_f64, |reach, value| reach.max(value.abs()))
        * 4.0
        + 10.0;
    let [mut low, mut high] = [f64::INFINITY, f64::NEG_INFINITY];
    for (part, (bottom, upper)) in parts.iter().zip(&layer_faces) {
        for &point in &outer_points(&part.ring) {
            low = low.min(bottom.at(point));
            high = high.max(upper.at(point));
        }
    }
    let steepest = layer_faces
        .iter()
        .flat_map(|(a, b)| [a.g, b.g])
        .map(|g| g[0].hypot(g[1]))
        .fold(0.0_f64, f64::max);
    let leaning = parts
        .iter()
        .flat_map(|part| part.shifts.iter())
        .chain(cutout_rings.iter().flat_map(|(_, leans)| leans.iter()))
        .fold(0.0_f64, |most, shift| most.max(shift.abs()));
    let margin = steepest * leaning * ((top - low).abs().max((top - high).abs()) + 1.0) + 1e-6;
    let (low, high) = (low - margin, high + margin);

    let slice = |z: f64| -> f64 {
        let rise = top - z;
        let mut area = 0.0;
        for (part, (bottom, upper)) in parts.iter().zip(&layer_faces) {
            if bottom.g == [0.0; 2] && z < bottom.c || upper.g == [0.0; 2] && z > upper.c {
                continue;
            }
            let ring = moved(&part.ring, &part.shifts, rise);
            let kept = cut(
                cut(vec![ring], upper, z, true, reach),
                bottom,
                z,
                false,
                reach,
            );
            let whole: f64 = kept.iter().map(|ring| signed_area(ring)).sum();
            area += whole;
            for (cutout, leans) in &cutout_rings {
                let shifts: Vec<f64> = leans.to_vec();
                let hole = moved(cutout, &shifts, rise);
                let rest: f64 = kept
                    .iter()
                    .flat_map(|ring| difference(ring, &hole))
                    .map(|ring| signed_area(&ring))
                    .sum();
                area -= whole - rest;
            }
        }
        area
    };
    // The area of the slices jumps at the height of a flat face, so each stretch between two
    // of them is integrated on its own, from just inside its ends.
    let mut breaks = vec![low, high];
    for (bottom, upper) in &layer_faces {
        for face in [bottom, upper] {
            if face.g == [0.0; 2] && face.c > low && face.c < high {
                breaks.push(face.c);
            }
        }
    }
    // The area of the slices bends where the height line of a sloped face passes a corner of
    // a ring (the corner of a leaning ring moves linearly with the depth): integrating from
    // bend to bend, the area is quadratic and Simpson's rule exact.
    let rings = parts
        .iter()
        .map(|part| (&part.ring, &part.shifts))
        .chain(cutout_rings.iter().map(|(ring, leans)| (ring, leans)));
    for (ring, shifts) in rings {
        let (at_top, one_below) = (moved(ring, shifts, 0.0), moved(ring, shifts, 1.0));
        for (index, corner) in at_top.iter().enumerate() {
            let velocity = one_below
                .get(index)
                .filter(|_| at_top.len() == one_below.len())
                .map_or([0.0; 2], |below| {
                    [
                        below.point[0] - corner.point[0],
                        below.point[1] - corner.point[1],
                    ]
                });
            for face in layer_faces.iter().flat_map(|(a, b)| [a, b]) {
                if face.g == [0.0; 2] {
                    continue;
                }
                // c + g · (corner + velocity · (top - z)) = z
                let along = dot(face.g, velocity);
                let z = (face.c + dot(face.g, corner.point) + along * top) / (1.0 + along);
                if z.is_finite() && z > low && z < high {
                    breaks.push(z);
                }
            }
        }
    }
    breaks.sort_by(f64::total_cmp);
    breaks.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
    let mut volume = 0.0;
    for stretch in breaks.windows(2) {
        let (from, to) = (stretch[0], stretch[1]);
        let steps =
            (((STEPS as f64 * (to - from) / (high - low)) / 2.0).ceil() as usize).max(4) * 2;
        let step = (to - from) / steps as f64;
        let inside = 1e-9_f64.min(step / 4.0);
        let mut sum = slice(from + inside) + slice(to - inside);
        for number in 1..steps {
            let weight = if number % 2 == 1 { 4.0 } else { 2.0 };
            sum += weight * slice(from + step * number as f64);
        }
        volume += sum * step / 3.0;
    }
    volume
}
