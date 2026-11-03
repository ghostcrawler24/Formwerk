//! The slab as a component of the scene (Bauteil-Quelle, #303): one body per layer from the
//! Project Kernel's typed slab parameters, cut by the walls that meet it (#316), its contour
//! in the floor plan and the data of the slab the tools work with.

use std::rc::Rc;

use geometry::{GeometryEngine, SlabBody, WallBody};
use project_kernel::{
    ProjectSnapshot, SlabParameters, WallParameters, derive_slab_parameters, derive_wall_parameters,
};

use super::plan::PlanAttributes;
use super::source::{ComponentSource, PlanPieces};
use super::types::{
    GeometryHint, LineKind, OutlineKind, SceneCutPolygon, SceneFaceGroup, SceneHatchOrientation,
    SceneLine, SceneMesh, SceneOutline, SceneSlab,
};
use crate::AiAccess;

/// Pen of the contour of a slab: pen 1, until the slab has a contour pen of its own (#305).
const SLAB_CONTOUR_PEN: u32 = 1;

/// The slabs of `snapshot` as components of the scene, in the kernel's order.
pub(super) fn slab_sources(snapshot: &ProjectSnapshot) -> Vec<Box<dyn ComponentSource>> {
    let walls: Rc<[WallParameters]> = derive_wall_parameters(snapshot).into();
    derive_slab_parameters(snapshot)
        .into_iter()
        .map(|slab| {
            Box::new(SlabSource {
                slab,
                walls: Rc::clone(&walls),
            }) as Box<dyn ComponentSource>
        })
        .collect()
}

/// A slab of the scene, cut by the walls among `walls` that meet it.
struct SlabSource {
    slab: SlabParameters,
    walls: Rc<[WallParameters]>,
}

impl ComponentSource for SlabSource {
    fn entity_id(&self) -> &str {
        self.slab.entity_id()
    }

    fn base_storey(&self) -> &str {
        self.slab.base_storey()
    }

    /// The kernel's cache key of the slab.
    fn cache_key(&self) -> &str {
        self.slab.metadata().cache_key()
    }

    /// One display mesh per layer, from the top down, each with the Surface of its Building
    /// Material, cut by the walls that meet the slab.
    fn bodies(&self, engine: &dyn GeometryEngine) -> Result<Vec<SceneMesh>, GeometryHint> {
        let slab = &self.slab;
        SlabBody::from(slab)
            .display_meshes_meeting(&WallBody::meeting(slab, &self.walls), engine)
            .map(|meshes| {
                meshes
                    .into_iter()
                    .enumerate()
                    .map(|(index, mesh)| {
                        let surface_id = slab
                            .layers()
                            .get(index)
                            .and_then(|layer| layer.surface())
                            .map(str::to_string);
                        SceneMesh {
                            groups: mesh
                                .groups
                                .iter()
                                .map(|group| SceneFaceGroup {
                                    name: group.name.clone(),
                                    start: group.start,
                                    count: group.count,
                                    surface_id: surface_id.clone(),
                                })
                                .collect(),
                            entity_id: mesh.entity_id,
                            positions: mesh.positions,
                            normals: mesh.normals,
                            indices: mesh.indices,
                            layer_index: u32::try_from(index).unwrap_or(u32::MAX),
                            surface_id,
                            wireframe: false,
                            locked: false,
                            ai_access: AiAccess::Free,
                            proposed: None,
                        }
                    })
                    .collect()
            })
            .map_err(|error| GeometryHint {
                entity_id: slab.entity_id().to_string(),
                message: error.to_string(),
            })
    }

    /// The contour of the slab, its outline with its arcs as chords (#304), in pen 1: seen from above (`view`) below the cut
    /// plane, as the contour of its cut where the plane cuts it; nothing above it. Each
    /// cut-out is one more closed line in the same pen (#307). With a cover hatch whose Hatch
    /// Pattern exists, the outline is hatched (#320). No cut fill yet (#305).
    fn plan_pieces(&self, cut_z: f64, attributes: &PlanAttributes) -> PlanPieces {
        let slab = &self.slab;
        let top = slab.top();
        let bottom = top - slab.thickness();
        let (outline_kind, line_kind) = if top <= cut_z {
            (OutlineKind::View, LineKind::View)
        } else if bottom < cut_z {
            (OutlineKind::Cut, LineKind::Contour)
        } else {
            return PlanPieces::default();
        };
        // Its arcs split into chords; the exact outline with its bulges is the scene slab's.
        let body = SlabBody::from(slab);
        let points = body.plan_outline();
        let closed = |points: &[[f64; 2]]| {
            let mut closed = points.to_vec();
            closed.extend(points.first());
            closed
        };
        let line = |points: &[[f64; 2]]| SceneLine {
            entity_id: slab.entity_id().to_string(),
            points: closed(points),
            pen: SLAB_CONTOUR_PEN,
            kind: line_kind,
            layer: None,
            line_type: None,
        };
        let mut lines = vec![line(&points)];
        lines.extend(body.plan_cutouts().iter().map(|cutout| line(cutout)));
        let cut_polygons = slab
            .cover_hatch()
            .filter(|cover| attributes.hatch_pattern(cover.hatch_pattern()).is_some())
            .map(|cover| {
                let frame = cover.frame();
                SceneCutPolygon {
                    entity_id: slab.entity_id().to_string(),
                    layers: Vec::new(),
                    points: points.clone(),
                    hatch_pattern_id: cover.hatch_pattern().to_string(),
                    foreground_pen: cover.foreground_pen(),
                    background_pen: cover.background_pen(),
                    hatch_orientation: SceneHatchOrientation {
                        origin: frame.origin,
                        x_axis: frame.x_axis,
                        y_axis: frame.y_axis,
                    },
                }
            })
            .into_iter()
            .collect();
        PlanPieces {
            cut_polygons,
            outlines: vec![SceneOutline {
                entity_id: slab.entity_id().to_string(),
                points,
                pen: SLAB_CONTOUR_PEN,
                kind: outline_kind,
            }],
            lines,
        }
    }

    fn scene_slab(&self) -> Option<SceneSlab> {
        let slab = &self.slab;
        Some(SceneSlab {
            entity_id: slab.entity_id().to_string(),
            outline: slab.outline().iter().map(Into::into).collect(),
            cutouts: (!slab.cutouts().is_empty()).then(|| {
                slab.cutouts()
                    .iter()
                    .map(|ring| ring.iter().map(Into::into).collect())
                    .collect()
            }),
            thickness: slab.thickness(),
            top: slab.top(),
            locked: false,
            ai_access: AiAccess::Free,
        })
    }
}
