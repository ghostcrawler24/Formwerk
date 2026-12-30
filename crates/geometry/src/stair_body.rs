//! The body of a stair (#605, ADR 0006): the parts the Project Kernel gives it
//! ([`StairPart`]), each an extrusion, together one solid and one display mesh with the ID of
//! the stair. The section of a run, its steps, its waist or a stringer, stands upright along
//! the run and is extruded across it; a landing and a stringer on it are outlines extruded
//! upwards, a facet of the waist under wound steps is cut off slanting below (#611), the column of
//! a spiral stair stands upright; a rail of the handrail is round along its axis
//! (`stair_handrail.rs`). The parts touch and never overlap. The faces are named after what they
//! are (ADR 0007), so that each takes the Surface of the Building Material of its part.

use project_kernel::{StairFace, StairLevel, StairParameters, StairPart, StairSection, StairWedge};

use crate::shaped::upright;
use crate::stair_handrail::rail_solid;
use crate::{DisplayMesh, FaceNames, GeometryEngine, GeometryError, Plane, Profile, Solid};

/// How far a facet of the waist reaches below its underside before that is cut (metres).
const SPARE: f64 = 0.1;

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
        StairFace::Column => "column",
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
        union(self.parts.iter().map(part_solid).collect())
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

/// The union of `solids`, each half of them by itself first: so an engine joins the many parts of
/// a wound stair mostly small with small. `None` without any.
fn union(mut solids: Vec<Solid>) -> Option<Solid> {
    if solids.len() < 2 {
        return solids.pop();
    }
    let second = union(solids.split_off(solids.len().div_ceil(2)))?;
    let first = union(solids)?;
    Some(Solid::Union(Box::new(first), Box::new(second)))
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
        StairPart::Wedge(wedge) => wedge_solid(wedge),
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

/// The solid of `wedge`: its outline extruded up to its top, cut off in the plane of its
/// underside; where that lies below the floor of the wedge, it is level there.
fn wedge_solid(wedge: &StairWedge) -> Solid {
    let (corners, edges): (Vec<[f64; 2]>, Vec<String>) = wedge
        .corners
        .iter()
        .map(|&(corner, _, face)| (corner, name(face)))
        .unzip();
    let underside = |lower: fn(f64, f64) -> f64| {
        let heights = wedge.corners.iter().map(|&(_, height, _)| height);
        heights.reduce(lower).unwrap_or(wedge.floor)
    };
    let [lowest, highest] = [underside(f64::min), underside(f64::max)];
    let bottom = if lowest <= wedge.floor {
        wedge.floor
    } else {
        lowest - SPARE
    };
    let prism = Solid::Extrude {
        profile: Profile::polygon(bottom, &corners),
        vector: [0.0, 0.0, wedge.top - bottom],
        names: FaceNames {
            edges,
            bottom: name(wedge.underside),
            top: name(wedge.top_face),
        },
    };
    if highest <= wedge.floor {
        return prism;
    }
    let [a, b, c] = [0, 1, 2].map(|corner| {
        let ([x, y], height, _) = wedge.corners[corner];
        [x, y, height]
    });
    let [u, v] = [b, c].map(|corner| [0, 1, 2].map(|axis| corner[axis] - a[axis]));
    // Downwards, as the corners run counter-clockwise.
    let normal = [
        u[2] * v[1] - u[1] * v[2],
        u[0] * v[2] - u[2] * v[0],
        u[1] * v[0] - u[0] * v[1],
    ];
    Solid::Trim {
        solid: Box::new(prism),
        plane: Plane { point: a, normal },
        name: name(wedge.underside),
    }
}
