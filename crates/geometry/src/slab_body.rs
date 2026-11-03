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
//! underside; the cut faces keep the names of the faces they replace.

use project_kernel::SlabParameters;
use project_kernel::polygon::{Piece, Vertex, arc_middle, ring_pieces};

use crate::solid::{FaceNames, Plane, Profile, Segment, Solid};
use crate::{CHORD_TOLERANCE, DisplayMesh, GeometryEngine, GeometryError, LayerKind, SolidDefect};

/// How far the body of a cut-out reaches beyond the layer it is taken out of, above and
/// below (metres), so that no face of the two coincides.
const CUTOUT_MARGIN: f64 = 0.01;

/// How far the extrusion of a layer in slope reaches beyond the plane that cuts it (metres),
/// so that no face of the extrusion lies on the plane.
const SLOPE_MARGIN: f64 = 0.01;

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
    /// The slope of the slab or of one of its layers (#314); `None` for a flat slab.
    pub slope: Option<SlabSlope>,
}

/// A slope of a slab as the geometry builds it (#314): the plane of the face in slope and the
/// layer whose top it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlabSlope {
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
    /// extrusion reaching beyond it (#314).
    pub fn layer_solids(&self) -> Vec<Solid> {
        let count = self.layer_thicknesses.len();
        let extents = self.layer_extents();
        let mut upper = self.top;
        (0..count)
            .map(|index| {
                let thickness = self.layer_thicknesses[index];
                let lower = upper - thickness;
                let (top_plane, bottom_plane) = self.sloped_faces(index);
                // A face in slope: the extrusion reaches beyond the plane that cuts it.
                let [low, high] = extents[index];
                let low = if bottom_plane.is_some() {
                    low - SLOPE_MARGIN
                } else {
                    lower
                };
                let high = if top_plane.is_some() {
                    high + SLOPE_MARGIN
                } else {
                    upper
                };
                let height = if top_plane.is_none() && bottom_plane.is_none() {
                    thickness
                } else {
                    high - low
                };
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
                let mut layer = Solid::Extrude {
                    profile: profile(&self.outline, low),
                    vector: [0.0, 0.0, height],
                    names: FaceNames {
                        edges: edge_names("edge", self.outline.len()),
                        bottom: bottom.clone(),
                        top: top.clone(),
                    },
                };
                if let Some(plane) = top_plane {
                    layer = Solid::Trim {
                        solid: Box::new(layer),
                        plane,
                        name: top.clone(),
                    };
                }
                if let Some(Plane { point, normal }) = bottom_plane {
                    layer = Solid::Trim {
                        solid: Box::new(layer),
                        plane: Plane {
                            point,
                            normal: normal.map(|value| -value),
                        },
                        name: bottom.clone(),
                    };
                }
                upper = lower;
                self.cutouts
                    .iter()
                    .enumerate()
                    .fold(layer, |kept, (index, ring)| {
                        let cutout = Solid::Extrude {
                            profile: profile(ring, low - CUTOUT_MARGIN),
                            vector: [0.0, 0.0, height + 2.0 * CUTOUT_MARGIN],
                            names: FaceNames {
                                edges: edge_names(
                                    &format!("cutout-{}-edge", index + 1),
                                    ring.len(),
                                ),
                                bottom: bottom.clone(),
                                top: top.clone(),
                            },
                        };
                        Solid::Difference(Box::new(kept), Box::new(cutout))
                    })
            })
            .collect()
    }

    /// The lowest and the highest point of each layer, from the top down: its underside and
    /// its top, or, where a face follows the slope, how low and how high it reaches over the
    /// outline (#314).
    pub(crate) fn layer_extents(&self) -> Vec<[f64; 2]> {
        let mut upper = self.top;
        (0..self.layer_thicknesses.len())
            .map(|index| {
                let lower = upper - self.layer_thicknesses[index];
                let (top_plane, bottom_plane) = self.sloped_faces(index);
                let extent = [
                    bottom_plane.map_or(lower, |plane| self.heights_on(&plane)[0]),
                    top_plane.map_or(upper, |plane| self.heights_on(&plane)[1]),
                ];
                upper = lower;
                extent
            })
            .collect()
    }

    /// The planes of the top and of the underside of the layer `index` where they follow the
    /// slope: the plane of the slope shifted up or down to where the face lies at the slope's
    /// start. `None` for a flat face.
    fn sloped_faces(&self, index: usize) -> (Option<Plane>, Option<Plane>) {
        let Some(SlabSlope { plane, layer }) = self.slope else {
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

    /// The lowest and the highest height of `plane`, which is not upright, over the outline:
    /// at its corners or at the points of its arcs farthest along the plane's fall.
    fn heights_on(&self, plane: &Plane) -> [f64; 2] {
        let [nx, ny, nz] = plane.normal;
        let height = |[x, y]: [f64; 2]| {
            plane.point[2] - (nx * (x - plane.point[0]) + ny * (y - plane.point[1])) / nz
        };
        let mut points: Vec<[f64; 2]> = self.outline.iter().map(|vertex| vertex.point).collect();
        let fall = nx.hypot(ny);
        if fall > 0.0 {
            let direction = [nx / fall, ny / fall];
            for piece in ring_pieces(&self.outline) {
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

    /// A slope whose plane is upright, so that it runs along the extrusion and cuts no top
    /// off it, as [`SolidDefect::PlaneAlongExtrusion`] (#314); `Ok` for any other slab.
    pub(crate) fn check_slope(&self) -> Result<(), GeometryError> {
        if let Some(SlabSlope { plane, .. }) = self.slope {
            let [nx, ny, nz] = plane.normal;
            let least = (nx * nx + ny * ny + nz * nz).sqrt() * 1e-9;
            // Upright, or not a number.
            if nz.partial_cmp(&least) != Some(std::cmp::Ordering::Greater) {
                return Err(GeometryError::InvalidSolid {
                    entity_id: self.entity_id.clone(),
                    defect: SolidDefect::PlaneAlongExtrusion,
                });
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
    /// [`SolidDefect::PlaneAlongExtrusion`] before the engine sees it (#314).
    pub fn display_meshes(
        &self,
        engine: &dyn GeometryEngine,
    ) -> Result<Vec<DisplayMesh>, GeometryError> {
        self.check_slope()?;
        self.layer_solids()
            .iter()
            .map(|solid| engine.tessellate(solid, &self.entity_id))
            .collect()
    }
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

/// The slab of the Project Kernel's typed slab parameters, with the same ID, outline and
/// cut-outs with their bulges, top and layer thicknesses, priorities and Schichtarten, and the
/// plane of its first slope.
impl From<&SlabParameters> for SlabBody {
    fn from(slab: &SlabParameters) -> Self {
        Self {
            entity_id: slab.entity_id().to_string(),
            outline: slab
                .outline()
                .iter()
                .map(|point| Vertex {
                    point: point.point,
                    bulge: point.bulge,
                })
                .collect(),
            top: slab.top(),
            layer_thicknesses: slab
                .layers()
                .iter()
                .map(|layer| layer.thickness())
                .collect(),
            cutouts: slab
                .cutouts()
                .iter()
                .map(|ring| {
                    ring.iter()
                        .map(|point| Vertex {
                            point: point.point,
                            bulge: point.bulge,
                        })
                        .collect()
                })
                .collect(),
            layer_priorities: slab.layers().iter().map(|layer| layer.priority()).collect(),
            layer_kinds: slab
                .layers()
                .iter()
                .map(|layer| layer.kind().into())
                .collect(),
            slope: slab.slopes().first().map(|slope| SlabSlope {
                plane: Plane {
                    point: [slope.start[0], slope.start[1], slope.height],
                    normal: slope.normal(),
                },
                layer: slope
                    .layer
                    .and_then(|layer| usize::try_from(layer).ok()?.checked_sub(1)),
            }),
        }
    }
}
