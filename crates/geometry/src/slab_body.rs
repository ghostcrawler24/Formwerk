//! Neutral slab code (ADR 0006, #303): a slab in neutral types becomes one extrusion per
//! layer, each its outline straight up by the layer's thickness, the layers from the top face
//! down. The faces are named after the Element Sides of the slab (ADR 0007, ADR 0013): `top`
//! and `bottom`, `edge-<n>` for the piece of the outline from its point `n` to the next one,
//! counted from 1, and `boundary-<n>` between layer `n` and the next one, as at a wall. A
//! piece of the outline with a bulge is an arc of the profile (#304). Each cut-out is taken
//! out of every layer (#307), its faces named `cutout-<k>-edge-<n>`, both counted from 1.

use project_kernel::SlabParameters;
use project_kernel::polygon::{Vertex, arc_middle};

use crate::solid::{FaceNames, Profile, Segment, Solid};
use crate::{CHORD_TOLERANCE, DisplayMesh, GeometryEngine, GeometryError, LayerKind};

/// How far the body of a cut-out reaches beyond the layer it is taken out of, above and
/// below (metres), so that no face of the two coincides.
const CUTOUT_MARGIN: f64 = 0.01;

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
    /// below and whose caps are named like the layer's.
    pub fn layer_solids(&self) -> Vec<Solid> {
        let count = self.layer_thicknesses.len();
        let mut upper = self.top;
        self.layer_thicknesses
            .iter()
            .enumerate()
            .map(|(index, &thickness)| {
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
                let layer = Solid::Extrude {
                    profile: profile(&self.outline, lower),
                    vector: [0.0, 0.0, thickness],
                    names: FaceNames {
                        edges: edge_names("edge", self.outline.len()),
                        bottom: bottom.clone(),
                        top: top.clone(),
                    },
                };
                upper = lower;
                self.cutouts
                    .iter()
                    .enumerate()
                    .fold(layer, |kept, (index, ring)| {
                        let cutout = Solid::Extrude {
                            profile: profile(ring, lower - CUTOUT_MARGIN),
                            vector: [0.0, 0.0, thickness + 2.0 * CUTOUT_MARGIN],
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
    /// built by `engine`; the first error if one fails.
    pub fn display_meshes(
        &self,
        engine: &dyn GeometryEngine,
    ) -> Result<Vec<DisplayMesh>, GeometryError> {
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
/// cut-outs with their bulges, top and layer thicknesses, priorities and Schichtarten.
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
        }
    }
}
