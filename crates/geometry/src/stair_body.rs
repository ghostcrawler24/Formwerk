//! The body of a stair (#605, ADR 0006): the parts the Project Kernel gives it
//! ([`StairPart`]), each an extrusion, together one solid and one display mesh with the ID of
//! the stair. The section of a run, its steps, its waist or a stringer, stands upright along
//! the run and is extruded across it; a landing and a stringer on it are outlines extruded
//! upwards; a rail of the handrail is round along its axis (`stair_handrail.rs`). The parts touch
//! and never overlap. The faces are named after what they are (ADR 0007), so that each takes the
//! Surface of the Building Material of its part.

use project_kernel::{StairFace, StairLevel, StairParameters, StairPart, StairSection};

use crate::shaped::upright;
use crate::stair_handrail::rail_solid;
use crate::{DisplayMesh, FaceNames, GeometryEngine, GeometryError, Profile, Solid};

/// A stair from the Project Kernel's typed stair parameters: its ID and its parts.
#[derive(Debug, Clone, PartialEq)]
pub struct StairBody {
    /// ID of the stair's 3D Object.
    pub entity_id: String,
    pub parts: Vec<StairPart>,
}

impl From<&StairParameters> for StairBody {
    fn from(stair: &StairParameters) -> Self {
        Self {
            entity_id: stair.entity_id().to_string(),
            parts: stair.parts(),
        }
    }
}

/// The name of the face `face` (ADR 0007).
fn name(face: StairFace) -> String {
    match face {
        StairFace::Tread => "tread",
        StairFace::Riser => "riser",
        StairFace::Waist => "waist",
        StairFace::Soffit => "soffit",
        StairFace::LandingTop => "landing-top",
        StairFace::LandingBottom => "landing-bottom",
        StairFace::LandingEdge => "landing-edge",
        StairFace::StringerLeft => "stringer-left",
        StairFace::StringerRight => "stringer-right",
        StairFace::Handrail => "handrail",
    }
    .to_string()
}

/// The corners and the names of the faces between them of the ring `ring`.
fn outline(ring: &[([f64; 2], StairFace)]) -> (Vec<[f64; 2]>, Vec<String>) {
    ring.iter()
        .map(|&(corner, face)| (corner, name(face)))
        .unzip()
}

impl StairBody {
    /// The solid of the stair: the union of its parts; `None` without any.
    pub fn solid(&self) -> Option<Solid> {
        self.parts
            .iter()
            .map(part_solid)
            .reduce(|first, second| Solid::Union(Box::new(first), Box::new(second)))
    }

    /// The display mesh of the stair with its ID, its triangles grouped by the names of its
    /// faces; none for a stair without parts.
    pub fn display_mesh(
        &self,
        engine: &dyn GeometryEngine,
    ) -> Result<Option<DisplayMesh>, GeometryError> {
        self.solid()
            .map(|solid| engine.tessellate(&solid, &self.entity_id))
            .transpose()
    }
}

/// The solid of `part`: an extrusion, for a rail one per piece.
fn part_solid(part: &StairPart) -> Solid {
    match part {
        StairPart::Section(StairSection {
            origin,
            direction,
            across,
            corners,
            sides,
        }) => {
            let (corners, edges) = outline(corners);
            upright(
                *origin,
                *direction,
                Profile::polygon(0.0, &corners),
                *across,
                FaceNames {
                    edges,
                    bottom: name(*sides),
                    top: name(*sides),
                },
            )
        }
        StairPart::Rail(rail) => rail_solid(rail, &name(rail.face)),
        StairPart::Level(StairLevel {
            outline: ring,
            heights: [from, to],
            bottom,
            top,
        }) => {
            let (corners, edges) = outline(ring);
            Solid::Extrude {
                profile: Profile::polygon(*from, &corners),
                vector: [0.0, 0.0, to - from],
                names: FaceNames {
                    edges,
                    bottom: name(*bottom),
                    top: name(*top),
                },
            }
        }
    }
}
