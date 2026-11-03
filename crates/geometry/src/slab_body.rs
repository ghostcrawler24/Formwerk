//! Neutral slab code (ADR 0006, #303): a slab in neutral types becomes one extrusion per
//! layer, each its outline straight up by the layer's thickness, the layers from the top face
//! down. The faces are named after the Element Sides of the slab (ADR 0007, ADR 0013): `top`
//! and `bottom`, `edge-<n>` for the piece of the outline from its point `n` to the next one,
//! counted from 1, and `boundary-<n>` between layer `n` and the next one, as at a wall. A
//! piece of the outline with a bulge is an arc of the profile (#304).

use project_kernel::SlabParameters;
use project_kernel::polygon::{Vertex, arc_middle};

use crate::solid::{FaceNames, Profile, Segment, Solid};
use crate::{CHORD_TOLERANCE, DisplayMesh, GeometryEngine, GeometryError};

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
}

impl SlabBody {
    /// Total thickness: the sum of the layers' thicknesses.
    pub fn thickness(&self) -> f64 {
        self.layer_thicknesses.iter().sum()
    }

    /// One extrusion per layer, from the top down: the outline at the layer's underside,
    /// straight up by its thickness. The topmost layer's upper face is `top`, the lowest
    /// one's underside `bottom`; between two layers the faces are `boundary-<n>`, after the
    /// upper one counted from 1.
    pub fn layer_solids(&self) -> Vec<Solid> {
        let count = self.layer_thicknesses.len();
        let edges: Vec<String> = (1..=self.outline.len())
            .map(|number| format!("edge-{number}"))
            .collect();
        let mut upper = self.top;
        self.layer_thicknesses
            .iter()
            .enumerate()
            .map(|(index, &thickness)| {
                let lower = upper - thickness;
                let solid = Solid::Extrude {
                    profile: self.profile(lower),
                    vector: [0.0, 0.0, thickness],
                    names: FaceNames {
                        edges: edges.clone(),
                        bottom: if index + 1 == count {
                            "bottom".to_string()
                        } else {
                            format!("boundary-{}", index + 1)
                        },
                        top: if index == 0 {
                            "top".to_string()
                        } else {
                            format!("boundary-{index}")
                        },
                    },
                };
                upper = lower;
                solid
            })
            .collect()
    }

    /// The outline as a profile at the height `z`: a line or an arc through the middle of the
    /// piece ([`arc_middle`]) per piece.
    fn profile(&self, z: f64) -> Profile {
        let count = self.outline.len();
        Profile {
            z,
            start: self
                .outline
                .first()
                .map_or([0.0, 0.0], |vertex| vertex.point),
            segments: (0..count)
                .map(|index| {
                    let Vertex { point: from, bulge } = self.outline[index];
                    let end = self.outline[(index + 1) % count].point;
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

    /// The outline in plan as a polygon, its arcs split into chords no farther than
    /// [`CHORD_TOLERANCE`] from them, from its first corner on, without repeating it.
    pub fn plan_outline(&self) -> Vec<[f64; 2]> {
        self.profile(0.0).polyline(CHORD_TOLERANCE)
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

/// The slab of the Project Kernel's typed slab parameters, with the same ID, outline with its
/// bulges, top and layer thicknesses.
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
        }
    }
}
