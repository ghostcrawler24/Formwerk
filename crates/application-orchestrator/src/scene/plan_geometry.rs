//! The triangles of the floor plan of a component (#662, ADR 0024): its cut areas and its
//! outlines cut into triangles once, under the Plan-Geometrie-Schlüssel, and in the Mesh-Store
//! beside the bodies. The key names the form alone: pens, Hatch Patterns, Line Types, colours and
//! what is hidden leave it and the triangles as they are.

use serde::{Deserialize, Serialize};

use super::plan_cache::{KEY_LENGTH, hash_of};
use super::source::PlanPieces;
use crate::profile::Profiler;

/// Rises with every change to how polygons become triangles, so that no key names other triangles
/// than it did before, also on disk later (M28).
const VERSION: u32 = 1;

/// The triangles of the polygons of a component in the floor plan: what a Plan-Geometrie-Schlüssel
/// names.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlanGeometry {
    /// Where the positions count from, `[x, y]` in project coordinates (metres): the first point
    /// of its first outline, so that they stay exact as f32 however far the component lies from
    /// the origin.
    pub anchor: [f64; 2],
    /// Vertex positions as consecutive x, y, from the anchor on: the points of every polygon, one
    /// polygon after the other, first those of `fills`, then those of `outlines` and `areas`.
    pub positions: Vec<f32>,
    /// Every three indices into the vertices form one triangle, counter-clockwise.
    pub indices: Vec<u32>,
    /// The cut areas, as many as the component has in `StoreyScene::cut_polygons` and in their
    /// order, without the holes in them.
    pub fills: Vec<PlanPolygon>,
    /// The outlines, as many as it has in `StoreyScene::outlines` and in their order; those of a
    /// slab with its cut-outs filled.
    pub outlines: Vec<PlanPolygon>,
    /// The outlines without the cut-outs in them, for a view that fills the component itself, as
    /// many as `outlines` and in their order; empty if none has a cut-out, then they are the
    /// `outlines`. One that is also a cut area is that of `fills`.
    pub areas: Vec<PlanPolygon>,
}

/// Where the vertices and triangles of a polygon lie in a [`PlanGeometry`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanPolygon {
    /// Its first vertex; the others follow in the order of its points.
    pub first_vertex: u32,
    /// Number of its vertices, one per point.
    pub vertex_count: u32,
    /// Position of its first index in `indices`.
    pub start: u32,
    /// Number of its indices, three per triangle.
    pub count: u32,
}

impl PlanGeometry {
    /// The triangles of `pieces`, reported to `profiler` if there are polygons to cut.
    pub(super) fn of(pieces: &PlanPieces, profiler: &Profiler) -> Self {
        let mut geometry = Self::default();
        let outlines = || pieces.outlines.iter().map(|outline| &outline.points);
        let fills = || pieces.cut_polygons.iter().map(|polygon| &polygon.points);
        let Some(&anchor) = outlines().chain(fills()).flatten().next() else {
            return geometry;
        };
        profiler.triangulated();
        geometry.anchor = anchor;
        geometry.fills = fills().map(|points| geometry.add(points)).collect();
        geometry.outlines = outlines().map(|points| geometry.add(points)).collect();
        geometry.areas = pieces
            .areas
            .iter()
            .map(|points| match fills().position(|fill| fill == points) {
                Some(index) => geometry.fills[index],
                None => geometry.add(points),
            })
            .collect();
        geometry
    }

    /// Adds the polygon `points`.
    fn add(&mut self, points: &[[f64; 2]]) -> PlanPolygon {
        let place = |length: usize| u32::try_from(length).expect("a floor plan has fewer points");
        let polygon = PlanPolygon {
            first_vertex: place(self.positions.len() / 2),
            vertex_count: place(points.len()),
            start: place(self.indices.len()),
            count: 0,
        };
        let [x, y] = self.anchor;
        self.positions.extend(
            points
                .iter()
                .flat_map(|point| [point[0] - x, point[1] - y])
                .map(|value| value as f32),
        );
        let triangles = geometry::triangulated(points);
        self.indices
            .extend(triangles.iter().map(|index| polygon.first_vertex + index));
        PlanPolygon {
            count: place(triangles.len()),
            ..polygon
        }
    }
}

/// The Plan-Geometrie-Schlüssel of the component `entity_id` with `pieces` as they are drawn:
/// blake3 over its ID, the points of its cut areas, outlines, lines and areas without cut-outs,
/// the kinds of outlines and lines and the orientation of its hatches, 128 bits as hex. A hole its
/// view closes and cut areas it leaves out make another form.
pub(super) fn geometry_key(entity_id: &str, pieces: &PlanPieces) -> String {
    let PlanPieces {
        cut_polygons,
        outlines,
        lines,
        // As they are drawn, these are among the lines (`PieceLook::drawn`).
        symbols: _,
        areas,
    } = pieces;
    let hash = hash_of(&(
        VERSION,
        entity_id,
        cut_polygons
            .iter()
            .map(|polygon| (&polygon.points, &polygon.hatch_orientation))
            .collect::<Vec<_>>(),
        outlines
            .iter()
            .map(|outline| (&outline.points, outline.kind))
            .collect::<Vec<_>>(),
        lines
            .iter()
            .map(|line| (&line.points, line.kind))
            .collect::<Vec<_>>(),
        areas,
    ));
    hash.to_hex()[..KEY_LENGTH].to_string()
}
