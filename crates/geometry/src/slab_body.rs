//! Neutral slab code (ADR 0006, #303): a slab in neutral types becomes one extrusion per
//! layer, each its outline straight up by the layer's thickness, the layers from the top face
//! down. The faces are named after the Element Sides of the slab (ADR 0007, ADR 0013): `top`
//! and `bottom`, `edge-<n>` for the piece of the outline from its point `n` to the next one,
//! counted from 1, and `boundary-<n>` between layer `n` and the next one, as at a wall. A
//! piece of the outline with a bulge is an arc of the profile (#304). Each cut-out is taken
//! out of every layer (#307), its faces named `cutout-<k>-edge-<n>`, both counted from 1.
//!
//! A slope (#314) tilts the faces of the slab that follow it: each such layer is extruded
//! from below its lowest to above its highest point and cut with the plane of its sloped
//! faces ([`Solid::Trim`]), once at its top and, if its underside follows too, once at its
//! underside; the cut faces keep the names of the faces they replace. With slope dividers
//! (#315) every slope area is such a part of each layer, cut with the plane of its own slope
//! or flat, and the layer is the union of its parts ([`Solid::Union`]); the faces of a part
//! along the outline are named after the piece of the outline they lie on, those along a
//! slope divider [`SLOPE_DIVIDER`], and lie inside the union where its neighbours meet.
//!
//! A straight piece with an edge angle (#313) leans: its face is the plane through the piece
//! on the top face of the slab, tilted into the slab's material by the angle (see
//! `project_kernel`'s `component/slab/edge_angle.rs`). Each part of a layer is then the
//! extrusion of its ring with every leaning piece as far out as its face reaches within the
//! layer, less a wedge per leaning piece: the strip its face sweeps, cut with [`Solid::Trim`]
//! at the plane of the face so that what lies outside it goes. Where two pieces meet at an
//! inner corner, the wedge of one is cut at the face of the other as well. The face of the
//! cut keeps the name of the piece, `edge-<n>` or `cutout-<k>-edge-<n>`. A piece of a slope
//! area on the outline leans like the piece of the outline it lies on, one along a slope
//! divider is upright. With a slope the leaning faces stay planes through their pieces at the
//! height of the top face where the slope starts, and the extrusion with its wedges reaches
//! from below the lowest to above the highest point of the part before the slope cuts it.

use project_kernel::SlabParameters;
use project_kernel::polygon::{
    Piece, Vertex, arc_middle, crosses_itself, difference, encloses_area, offset_each, ring_pieces,
    signed_area,
};

use crate::solid::{FaceNames, Plane, Profile, Segment, Solid};
use crate::{CHORD_TOLERANCE, DisplayMesh, GeometryEngine, GeometryError, LayerKind, SolidDefect};

/// How far the body of a cut-out reaches beyond the layer it is taken out of, above and
/// below (metres), so that no face of the two coincides. The wedges of leaning faces reach
/// as far beyond the strip they take away.
const CUTOUT_MARGIN: f64 = 0.01;

/// How far the extrusion of a layer in slope reaches beyond the plane that cuts it (metres),
/// so that no face of the extrusion lies on the plane.
const SLOPE_MARGIN: f64 = 0.01;

/// How far a piece of a wedge may lie off a piece of the ring and still be named after it
/// (metres).
const ALONG_TOLERANCE: f64 = 1e-6;

/// The name of the faces of a part of a layer along a slope divider (#315): inside the layer,
/// where the part of the neighbouring slope area meets it.
pub const SLOPE_DIVIDER: &str = "slope-divider";

/// The least thickness a layer in slope keeps over its slope area (metres), as the Project
/// Kernel checks it.
const LEAST_THICKNESS: f64 = 1e-6;

/// A slab as the geometry builds it: its outline in plan, the height of its top face and the
/// thicknesses of its layers from the top down.
#[derive(Debug, Clone, PartialEq)]
pub struct SlabBody {
    /// ID of the slab's 3D Object.
    pub entity_id: String,
    /// The outline in plan, a closed ring of corners, each with the bulge of the piece to the
    /// next one (0 straight, else an arc).
    pub outline: Vec<Vertex>,
    /// Height of the top face (metres).
    pub top: f64,
    /// Thickness of each layer, from the top down (metres).
    pub layer_thicknesses: Vec<f64>,
    /// The cut-outs in plan, rings like the outline inside it, each a hole through all
    /// layers.
    pub cutouts: Vec<Vec<Vertex>>,
    /// Intersection priority of each layer's Building Material (0–999), in the order of
    /// `layer_thicknesses`; 0 for a layer beyond the end of the list. Where a wall meets the
    /// slab it decides which layer is cut (#316).
    pub layer_priorities: Vec<u32>,
    /// Schichtart of each layer, in the order of `layer_thicknesses`; [`LayerKind::Other`]
    /// for a layer beyond the end of the list. It decides before the priority (#179, #316).
    pub layer_kinds: Vec<LayerKind>,
    /// The edge angle of each piece of the outline in degrees, in its order (#313): positive
    /// where the top of its face reaches farther out of the slab than its bottom; 0 upright,
    /// also beyond the end of the list and for an arc.
    pub edge_angles: Vec<f64>,
    /// The edge angles of the pieces of each cut-out, like [`edge_angles`](Self::edge_angles)
    /// in the order of `cutouts`.
    pub cutout_edge_angles: Vec<Vec<f64>>,
    /// The slopes of the slab or of its layers (#314), each over its slope area (#315); none
    /// for a flat slab.
    pub slopes: Vec<SlabSlope>,
    /// The slope areas of a slab in slope that no slope slopes (#315), rings like the outline
    /// that lie flat; with `slopes` they make up the outline. None for a flat slab.
    pub flat_areas: Vec<Vec<Vertex>>,
}

/// A slope of a slab as the geometry builds it (#314): the plane of the face in slope, the
/// layer whose top it is and the slope area it slopes (#315).
#[derive(Debug, Clone, PartialEq)]
pub struct SlabSlope {
    /// The slope area in plan (#315), a ring like the outline inside it: without slope
    /// dividers the outline itself.
    pub area: Vec<Vertex>,
    /// The plane of the face in slope, its normal pointing up: the top face of the slab, or
    /// of the layer `layer`, as the Project Kernel resolves it.
    pub plane: Plane,
    /// Index of the layer in slope from the top, counted from 0: its top lies on `plane`,
    /// its underside stays where it is, and the layers above follow it. `None` for the whole
    /// slab, whose every face follows the plane.
    pub layer: Option<usize>,
}

impl SlabBody {
    /// Total thickness: the sum of the layers' thicknesses.
    pub fn thickness(&self) -> f64 {
        self.layer_thicknesses.iter().sum()
    }

    /// Intersection priority of the layer `index`; 0 beyond the end of `layer_priorities`.
    pub fn layer_priority(&self, index: usize) -> u32 {
        self.layer_priorities.get(index).copied().unwrap_or(0)
    }

    /// Schichtart of the layer `index`; [`LayerKind::Other`] beyond the end of `layer_kinds`.
    pub fn layer_kind(&self, index: usize) -> LayerKind {
        self.layer_kinds
            .get(index)
            .copied()
            .unwrap_or(LayerKind::Other)
    }

    /// One extrusion per layer, from the top down: the outline at the layer's underside,
    /// straight up by its thickness. The topmost layer's upper face is `top`, the lowest
    /// one's underside `bottom`; between two layers the faces are `boundary-<n>`, after the
    /// upper one counted from 1. A layer of a slab with cut-outs is the difference of its
    /// extrusion and of each cut-out's, which reaches [`CUTOUT_MARGIN`] beyond it above and
    /// below and whose caps are named like the layer's. A face that follows the slope is the
    /// cut with the plane of the slope, shifted up or down by the layers in between, the
    /// extrusion reaching beyond it (#314). A slab with several slope areas has one such
    /// extrusion per slope area and layer, cut with the plane of its slope or flat, and each
    /// layer is their union before the cut-outs are taken out (#315). Leaning pieces (#313)
    /// take their wedges away from these extrusions before a slope cuts them (see the module).
    pub fn layer_solids(&self) -> Vec<Solid> {
        let count = self.layer_thicknesses.len();
        let parts = self.parts();
        let slab_top = self.top;
        let outline_shifts = outward_per_depth(&self.outline, &self.edge_angles, false);
        let mut upper = self.top;
        (0..count)
            .map(|index| {
                let thickness = self.layer_thicknesses[index];
                let lower = upper - thickness;
                let bottom = if index + 1 == count {
                    "bottom".to_string()
                } else {
                    format!("boundary-{}", index + 1)
                };
                let top = if index == 0 {
                    "top".to_string()
                } else {
                    format!("boundary-{index}")
                };
                let pieces: Vec<(Solid, [f64; 2])> = parts
                    .iter()
                    .map(|&(ring, slope)| {
                        let (top_plane, bottom_plane) = self.sloped_faces(slope, index);
                        // A face in slope: the extrusion reaches beyond the plane that cuts it.
                        let low = match bottom_plane {
                            Some(plane) => heights_on(ring, &plane)[0] - SLOPE_MARGIN,
                            None => lower,
                        };
                        let high = match top_plane {
                            Some(plane) => heights_on(ring, &plane)[1] + SLOPE_MARGIN,
                            None => upper,
                        };
                        let height = if top_plane.is_none() && bottom_plane.is_none() {
                            thickness
                        } else {
                            high - low
                        };
                        let mut piece = leaning_prism(
                            ring,
                            &self.shifts_of(ring, &outline_shifts),
                            [slab_top, low, height],
                            &FaceNames {
                                edges: self.edge_names_of(ring),
                                bottom: bottom.clone(),
                                top: top.clone(),
                            },
                        );
                        if let Some(plane) = top_plane {
                            piece = Solid::Trim {
                                solid: Box::new(piece),
                                plane,
                                name: top.clone(),
                            };
                        }
                        if let Some(Plane { point, normal }) = bottom_plane {
                            piece = Solid::Trim {
                                solid: Box::new(piece),
                                plane: Plane {
                                    point,
                                    normal: normal.map(|value| -value),
                                },
                                name: bottom.clone(),
                            };
                        }
                        (piece, [low, low + height])
                    })
                    .collect();
                upper = lower;
                let [low, high] = pieces
                    .iter()
                    .map(|&(_, extent)| extent)
                    .reduce(|[low, high], [l, h]| [low.min(l), high.max(h)])
                    .expect("a slab has at least one part");
                let layer = pieces
                    .into_iter()
                    .map(|(piece, _)| piece)
                    .reduce(|union, piece| Solid::Union(Box::new(union), Box::new(piece)))
                    .expect("a slab has at least one part");
                self.cutouts
                    .iter()
                    .enumerate()
                    .fold(layer, |kept, (index, ring)| {
                        let angles = self.cutout_edge_angles.get(index);
                        let cutout = leaning_prism(
                            ring,
                            &outward_per_depth(ring, angles.map_or(&[], Vec::as_slice), true),
                            [
                                slab_top,
                                low - CUTOUT_MARGIN,
                                high - low + 2.0 * CUTOUT_MARGIN,
                            ],
                            &FaceNames {
                                edges: edge_names(
                                    &format!("cutout-{}-edge", index + 1),
                                    ring.len(),
                                ),
                                bottom: bottom.clone(),
                                top: top.clone(),
                            },
                        );
                        Solid::Difference(Box::new(kept), Box::new(cutout))
                    })
            })
            .collect()
    }

    /// The parts every layer is built of, each a ring in plan and the slope over it: the
    /// outline of a flat slab; else each slope over its slope area, then the flat slope areas
    /// (#315).
    fn parts(&self) -> Vec<(&[Vertex], Option<&SlabSlope>)> {
        if self.slopes.is_empty() {
            return vec![(&self.outline, None)];
        }
        self.slopes
            .iter()
            .map(|slope| (slope.area.as_slice(), Some(slope)))
            .chain(self.flat_areas.iter().map(|area| (area.as_slice(), None)))
            .collect()
    }

    /// The names of the faces along the pieces of `ring`, a part of the outline: those of
    /// the outline itself; else `edge-<n>` after the piece of the outline that a piece lies
    /// on, and [`SLOPE_DIVIDER`] for one inside the outline (#315).
    fn edge_names_of(&self, ring: &[Vertex]) -> Vec<String> {
        if ring == self.outline.as_slice() {
            return edge_names("edge", ring.len());
        }
        self.outline_pieces_of(ring)
            .into_iter()
            .map(|piece| {
                piece.map_or_else(
                    || SLOPE_DIVIDER.to_string(),
                    |piece| format!("edge-{}", piece + 1),
                )
            })
            .collect()
    }

    /// How far each piece of `ring`, a part of the outline, moves out of it per metre down
    /// (#313): like the piece of the outline it lies on among `outline_shifts`, 0 along a
    /// slope divider.
    fn shifts_of(&self, ring: &[Vertex], outline_shifts: &[f64]) -> Vec<f64> {
        if ring == self.outline.as_slice() {
            return outline_shifts.to_vec();
        }
        self.outline_pieces_of(ring)
            .into_iter()
            .map(|piece| piece.map_or(0.0, |piece| outline_shifts[piece]))
            .collect()
    }

    /// For each piece of `ring`, a part of the outline, the index of the piece of the outline
    /// it lies on; `None` for a piece inside the outline (#315).
    fn outline_pieces_of(&self, ring: &[Vertex]) -> Vec<Option<usize>> {
        let outline = ring_pieces(&self.outline);
        (0..ring.len())
            .map(|index| {
                let Vertex { point: from, bulge } = ring[index];
                let middle = arc_middle(from, ring[(index + 1) % ring.len()].point, bulge);
                outline.iter().position(|piece| piece.runs_through(middle))
            })
            .collect()
    }

    /// The lowest and the highest point of each layer, from the top down: its underside and
    /// its top, or, where a face follows a slope, how low and how high it reaches over the
    /// slope area (#314, #315).
    pub(crate) fn layer_extents(&self) -> Vec<[f64; 2]> {
        let parts = self.parts();
        let mut upper = self.top;
        (0..self.layer_thicknesses.len())
            .map(|index| {
                let lower = upper - self.layer_thicknesses[index];
                let extent = parts
                    .iter()
                    .map(|&(ring, slope)| {
                        let (top_plane, bottom_plane) = self.sloped_faces(slope, index);
                        [
                            bottom_plane.map_or(lower, |plane| heights_on(ring, &plane)[0]),
                            top_plane.map_or(upper, |plane| heights_on(ring, &plane)[1]),
                        ]
                    })
                    .reduce(|[low, high], [l, h]| [low.min(l), high.max(h)])
                    .expect("a slab has at least one part");
                upper = lower;
                extent
            })
            .collect()
    }

    /// The planes of the top and of the underside of the layer `index` where they follow
    /// `slope`: the plane of the slope shifted up or down to where the face lies at the
    /// slope's start. `None` for a flat face.
    fn sloped_faces(
        &self,
        slope: Option<&SlabSlope>,
        index: usize,
    ) -> (Option<Plane>, Option<Plane>) {
        let Some(&SlabSlope { plane, layer, .. }) = slope else {
            return (None, None);
        };
        // How far the top of each layer lies below the top of the slab, then the underside
        // of the lowest one.
        let mut depths = vec![0.0];
        for thickness in &self.layer_thicknesses {
            depths.push(depths[depths.len() - 1] + thickness);
        }
        // The plane of the slope goes through the top of the layer in slope.
        let depth = depths[layer.unwrap_or(0).min(depths.len() - 1)];
        let shifted = |face_depth: f64| Plane {
            point: [
                plane.point[0],
                plane.point[1],
                plane.point[2] + depth - face_depth,
            ],
            normal: plane.normal,
        };
        match layer {
            Some(layer) if index > layer => (None, None),
            Some(layer) if index == layer => (Some(shifted(depths[index])), None),
            _ => (
                Some(shifted(depths[index])),
                Some(shifted(depths[index + 1])),
            ),
        }
    }

    /// A slope whose plane is upright, so that it runs along the extrusion and cuts no top
    /// off it, as [`SolidDefect::PlaneAlongExtrusion`] (#314), and a layer in slope whose top
    /// comes down to its underside anywhere in its slope area as [`SolidDefect::LayerRunsOut`];
    /// `Ok` for any other slab.
    pub(crate) fn check_slope(&self) -> Result<(), GeometryError> {
        let invalid = |defect| {
            Err(GeometryError::InvalidSolid {
                entity_id: self.entity_id.clone(),
                defect,
            })
        };
        for SlabSlope { plane, .. } in &self.slopes {
            let [nx, ny, nz] = plane.normal;
            let least = (nx * nx + ny * ny + nz * nz).sqrt() * 1e-9;
            // Upright, or not a number.
            if nz.partial_cmp(&least) != Some(std::cmp::Ordering::Greater) {
                return invalid(SolidDefect::PlaneAlongExtrusion);
            }
        }
        for slope in &self.slopes {
            let Some(layer) = slope.layer else {
                // The whole slab follows the plane and keeps its thickness.
                continue;
            };
            let (Some(top_plane), _) = self.sloped_faces(Some(slope), layer) else {
                continue;
            };
            let Some(above) = self.layer_thicknesses.get(..=layer) else {
                continue;
            };
            let underside = self.top - above.iter().sum::<f64>();
            if heights_on(&slope.area, &top_plane)[0] <= underside + LEAST_THICKNESS {
                return invalid(SolidDefect::LayerRunsOut);
            }
        }
        Ok(())
    }

    /// The outline in plan as a polygon, its arcs split into chords no farther than
    /// [`CHORD_TOLERANCE`] from them, from its first corner on, without repeating it.
    pub fn plan_outline(&self) -> Vec<[f64; 2]> {
        profile(&self.outline, 0.0).polyline(CHORD_TOLERANCE)
    }

    /// The cut-outs in plan as polygons, each like [`plan_outline`](Self::plan_outline).
    pub fn plan_cutouts(&self) -> Vec<Vec<[f64; 2]>> {
        self.cutouts
            .iter()
            .map(|ring| profile(ring, 0.0).polyline(CHORD_TOLERANCE))
            .collect()
    }

    /// The display meshes of the slab's [`layer_solids`](Self::layer_solids), one per layer,
    /// built by `engine`; the first error if one fails. A slope whose plane is upright, so
    /// that it runs along the extrusion and cuts no top off it, is
    /// [`SolidDefect::PlaneAlongExtrusion`] before the engine sees it (#314), and the leaning
    /// faces are checked first as well (see [`check_leaning`](Self::check_leaning)).
    pub fn display_meshes(
        &self,
        engine: &dyn GeometryEngine,
    ) -> Result<Vec<DisplayMesh>, GeometryError> {
        self.check_slope()?;
        self.check_leaning()?;
        self.layer_solids()
            .iter()
            .map(|solid| engine.tessellate(solid, &self.entity_id))
            .collect()
    }

    /// Whether the slab's leaning faces (#313) can be built, before the CAD kernel sees them:
    /// an edge angle that is no number or leans 90° or more, so that the plane of its face
    /// would lie flat or turn over, is [`SolidDefect::OutOfRange`]; a ring that its faces
    /// would make cross itself, turn round or lose an arc at the bottom face is
    /// [`SolidDefect::SelfIntersecting`].
    pub fn check_leaning(&self) -> Result<(), GeometryError> {
        let invalid = |defect| {
            Err(GeometryError::InvalidSolid {
                entity_id: self.entity_id.clone(),
                defect,
            })
        };
        let mut angles = self
            .edge_angles
            .iter()
            .chain(self.cutout_edge_angles.iter().flatten());
        if angles.any(|angle| !angle.is_finite() || angle.abs() >= 90.0) {
            return invalid(SolidDefect::OutOfRange);
        }
        let thickness = self.thickness();
        let rings = std::iter::once((&self.outline, self.edge_angles.as_slice(), false)).chain(
            self.cutouts.iter().enumerate().map(|(index, ring)| {
                let angles = self.cutout_edge_angles.get(index);
                (ring, angles.map_or(&[][..], Vec::as_slice), true)
            }),
        );
        for (ring, angles, cutout) in rings {
            let shifts = outward_per_depth(ring, angles, cutout);
            if shifts.iter().all(|&shift| shift == 0.0) {
                continue;
            }
            let distances: Vec<f64> = shifts.iter().map(|shift| shift * thickness).collect();
            let sound = offset_each(ring, &distances).is_some_and(|(bottom, _)| {
                encloses_area(&bottom)
                    && (signed_area(&bottom) < 0.0) == (signed_area(ring) < 0.0)
                    && !crosses_itself(&bottom)
            });
            if !sound {
                return invalid(SolidDefect::SelfIntersecting);
            }
        }
        Ok(())
    }
}

/// How far each piece of `ring`, the outline or a cut-out (`cutout`), moves out of the area
/// the ring encloses per metre down from the top face of the slab (#313): the tangent of its
/// edge angle among `angles`, into the material, which lies inside the outline and outside a
/// cut-out; 0 for an arc and beyond the end of `angles`.
fn outward_per_depth(ring: &[Vertex], angles: &[f64], cutout: bool) -> Vec<f64> {
    ring.iter()
        .enumerate()
        .map(|(index, vertex)| match angles.get(index) {
            Some(&angle) if angle != 0.0 && vertex.bulge == 0.0 => {
                let lean = angle.to_radians().tan();
                if cutout { lean } else { -lean }
            }
            _ => 0.0,
        })
        .collect()
}

/// The prism of `ring` from the height `lower` up by `height`, of `heights` ([top of the slab,
/// lower, height]), each piece `i` of it moving `shifts[i]` metres out of the ring's
/// area per metre down from the top of the slab, its faces named `names`: an extrusion of the
/// ring, or for leaning pieces of the ring as far out as they reach, less the wedge of each
/// of them (see the module).
fn leaning_prism(ring: &[Vertex], shifts: &[f64], heights: [f64; 3], names: &FaceNames) -> Solid {
    let [top, lower, height] = heights;
    let upper = lower + height;
    let extrude = |ring: &[Vertex], lower: f64, height: f64, names: FaceNames| Solid::Extrude {
        profile: profile(ring, lower),
        vector: [0.0, 0.0, height],
        names,
    };
    let leaning = |shifts: &[f64]| offset_each(ring, shifts);
    // How far out each piece reaches between the two heights, farthest and nearest.
    let (shallow, deep) = (top - upper, top - lower);
    let farthest: Vec<f64> = shifts
        .iter()
        .map(|shift| (shift * shallow).max(shift * deep))
        .collect();
    let nearest: Vec<f64> = shifts
        .iter()
        .map(|shift| (shift * shallow).min(shift * deep))
        .collect();
    let Some((footprint, origins)) =
        leaning(&farthest).filter(|_| shifts.iter().any(|&shift| shift != 0.0))
    else {
        return extrude(ring, lower, height, names.clone());
    };
    // A straight piece joining two that no longer meet takes the name of the one it leads to.
    let count = origins.len();
    let footprint_names = (0..count)
        .map(|index| {
            let origin = origins[index].or(origins[(index + 1) % count]).unwrap_or(0);
            names.edges[origin].clone()
        })
        .collect();
    let body = extrude(
        &footprint,
        lower,
        height,
        FaceNames {
            edges: footprint_names,
            ..names.clone()
        },
    );

    let pieces = ring_pieces(ring);
    let count = ring.len();
    let counter_clockwise = signed_area(ring) > 0.0;
    // Whether the corner where piece `index` starts turns towards the inside of the ring.
    let convex = |index: usize| {
        let before = &pieces[(index + count - 1) % count];
        let [a, b] = [before.arriving(), pieces[index].leaving()];
        let turn = a[0] * b[1] - a[1] * b[0];
        turn.abs() <= 1e-12 * (a[0].hypot(a[1]) * b[0].hypot(b[1]))
            || (turn > 0.0) == counter_clockwise
    };
    // The plane of the face of piece `index`, the material behind it.
    let plane = |index: usize| {
        let from = ring[index].point;
        let to = ring[(index + 1) % count].point;
        let length = (to[0] - from[0]).hypot(to[1] - from[1]);
        let along = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
        let outwards = if counter_clockwise {
            [along[1], -along[0]]
        } else {
            [-along[1], along[0]]
        };
        Plane {
            point: [from[0], from[1], top],
            normal: [-outwards[0], -outwards[1], -shifts[index]],
        }
    };
    (0..count)
        .filter(|&index| shifts[index] != 0.0)
        .fold(body, |body, index| {
            let mut outer = farthest.clone();
            let mut inner = farthest.clone();
            outer[index] = farthest[index] + CUTOUT_MARGIN;
            inner[index] = nearest[index] - CUTOUT_MARGIN;
            // Air keeps the face of the piece where the outside of the corner is air; at an
            // inner corner it ends where the neighbour's face is nearest, and its own face
            // cuts it as well.
            let mut cuts = vec![(plane(index), names.edges[index].clone())];
            for (neighbour, corner) in [
                ((index + count - 1) % count, index),
                ((index + 1) % count, (index + 1) % count),
            ] {
                if neighbour == index {
                    continue;
                }
                if convex(corner) {
                    outer[neighbour] = farthest[neighbour] + CUTOUT_MARGIN;
                } else {
                    outer[neighbour] = nearest[neighbour];
                    if shifts[neighbour] != 0.0 {
                        cuts.push((plane(neighbour), names.edges[neighbour].clone()));
                    }
                }
                inner[neighbour] = outer[neighbour];
            }
            let (Some((outer, _)), Some((inner, _))) = (leaning(&outer), leaning(&inner)) else {
                return body;
            };
            difference(&outer, &inner)
                .into_iter()
                .fold(body, |body, strip| {
                    // Each side of the wedge is named after the piece of the ring it lies along.
                    let sides = ring_pieces(&strip)
                        .iter()
                        .map(|side| {
                            let along = pieces
                                .iter()
                                .position(|piece| side.lies_along(piece, ALONG_TOLERANCE));
                            names.edges[along.unwrap_or(index)].clone()
                        })
                        .collect();
                    let wedge = extrude(
                        &strip,
                        lower - CUTOUT_MARGIN,
                        height + 2.0 * CUTOUT_MARGIN,
                        FaceNames {
                            edges: sides,
                            ..names.clone()
                        },
                    );
                    let wedge = cuts.iter().fold(wedge, |solid, (plane, name)| Solid::Trim {
                        solid: Box::new(solid),
                        plane: *plane,
                        name: name.clone(),
                    });
                    Solid::Difference(Box::new(body), Box::new(wedge))
                })
        })
}

/// `<prefix>-<n>` for the pieces of a ring of `count` corners, `n` counted from 1.
fn edge_names(prefix: &str, count: usize) -> Vec<String> {
    (1..=count)
        .map(|number| format!("{prefix}-{number}"))
        .collect()
}

/// The ring `ring` as a profile at the height `z`: a line or an arc through the middle of the
/// piece ([`arc_middle`]) per piece.
fn profile(ring: &[Vertex], z: f64) -> Profile {
    let count = ring.len();
    Profile {
        z,
        start: ring.first().map_or([0.0, 0.0], |vertex| vertex.point),
        segments: (0..count)
            .map(|index| {
                let Vertex { point: from, bulge } = ring[index];
                let end = ring[(index + 1) % count].point;
                if bulge == 0.0 {
                    Segment::Line { end }
                } else {
                    Segment::Arc {
                        through: arc_middle(from, end, bulge),
                        end,
                    }
                }
            })
            .collect(),
    }
}

/// The lowest and the highest height of `plane`, which is not upright, over the ring
/// `ring`: at its corners or at the points of its arcs farthest along the plane's fall.
fn heights_on(ring: &[Vertex], plane: &Plane) -> [f64; 2] {
    let [nx, ny, nz] = plane.normal;
    let height = |[x, y]: [f64; 2]| {
        plane.point[2] - (nx * (x - plane.point[0]) + ny * (y - plane.point[1])) / nz
    };
    let mut points: Vec<[f64; 2]> = ring.iter().map(|vertex| vertex.point).collect();
    let fall = nx.hypot(ny);
    if fall > 0.0 {
        let direction = [nx / fall, ny / fall];
        for piece in ring_pieces(ring) {
            if let Piece::Arc { arc, .. } = piece {
                points.extend(
                    [1.0, -1.0]
                        .map(|sign| {
                            [
                                arc.centre[0] + sign * arc.radius * direction[0],
                                arc.centre[1] + sign * arc.radius * direction[1],
                            ]
                        })
                        .into_iter()
                        .filter(|&point| arc.contains(point)),
                );
            }
        }
    }
    points
        .iter()
        .fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], &point| {
            [low.min(height(point)), high.max(height(point))]
        })
}

/// The ring `points` of the Project Kernel as vertices with their bulges.
fn vertices(points: &[project_kernel::OutlinePoint]) -> Vec<Vertex> {
    points
        .iter()
        .map(|point| Vertex {
            point: point.point,
            bulge: point.bulge,
        })
        .collect()
}

/// The slab of the Project Kernel's typed slab parameters, with the same ID, outline and
/// cut-outs with their bulges, top and layer thicknesses, priorities and Schichtarten, and the
/// plane of each slope that slopes a slope area, over that area, with the flat slope areas
/// beside them (#315).
impl From<&SlabParameters> for SlabBody {
    fn from(slab: &SlabParameters) -> Self {
        let slopes: Vec<SlabSlope> = slab
            .slopes()
            .iter()
            .filter_map(|slope| {
                Some(SlabSlope {
                    area: slope.area.clone()?,
                    plane: Plane {
                        point: [slope.start[0], slope.start[1], slope.height],
                        normal: slope.normal(),
                    },
                    layer: slope
                        .layer
                        .and_then(|layer| usize::try_from(layer).ok()?.checked_sub(1)),
                })
            })
            .collect();
        Self {
            entity_id: slab.entity_id().to_string(),
            outline: vertices(slab.outline()),
            top: slab.top(),
            layer_thicknesses: slab
                .layers()
                .iter()
                .map(|layer| layer.thickness())
                .collect(),
            cutouts: slab.cutouts().iter().map(|ring| vertices(ring)).collect(),
            layer_priorities: slab.layers().iter().map(|layer| layer.priority()).collect(),
            layer_kinds: slab
                .layers()
                .iter()
                .map(|layer| layer.kind().into())
                .collect(),
            edge_angles: slab
                .outline()
                .iter()
                .map(|point| point.edge_angle.unwrap_or(0.0))
                .collect(),
            cutout_edge_angles: slab
                .cutouts()
                .iter()
                .map(|ring| {
                    ring.iter()
                        .map(|point| point.edge_angle.unwrap_or(0.0))
                        .collect()
                })
                .collect(),
            flat_areas: if slopes.is_empty() {
                Vec::new()
            } else {
                slab.flat_areas().to_vec()
            },
            slopes,
        }
    }
}
