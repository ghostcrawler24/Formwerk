//! The stair as a component of the scene (Bauteil-Quelle, #605), on its Base Storey: one body
//! from the Project Kernel's typed stair parameters (`geometry::StairBody`), each group of its
//! faces with the Surface of the Building Material of its part, and in the floor plan the
//! outline of its runs and landings.

use std::sync::Arc;

use geometry::{GeometryEngine, StairBody};
use project_kernel::{DerivedModel, StairConstruction, StairMaterial, StairParameters};

use super::plan::PlanAttributes;
use super::source::{ComponentSource, PlanPieces};
use super::types::{
    GeometryHint, LineKind, OutlineKind, SceneFaceGroup, SceneLine, SceneMesh, SceneOutline,
};
use crate::AiAccess;

/// The stairs of `derived` as components of the scene, in the kernel's order.
pub(super) fn stair_sources(derived: &Arc<DerivedModel>) -> Vec<Box<dyn ComponentSource>> {
    (0..derived.stairs().len())
        .map(|index| {
            Box::new(StairSource {
                index,
                derived: Arc::clone(derived),
            }) as Box<dyn ComponentSource>
        })
        .collect()
}

/// A stair of the scene, the one at `index` of the stairs of `derived`.
struct StairSource {
    index: usize,
    derived: Arc<DerivedModel>,
}

impl StairSource {
    fn stair(&self) -> &StairParameters {
        &self.derived.stairs()[self.index]
    }
}

impl ComponentSource for StairSource {
    fn entity_id(&self) -> &str {
        self.stair().entity_id()
    }

    fn base_storey(&self) -> &str {
        self.stair().base_storey()
    }

    /// The kernel's cache key of the stair.
    fn cache_key(&self) -> &str {
        self.stair().metadata().cache_key()
    }

    /// The one mesh of the stair.
    fn bodies(&self, engine: &dyn GeometryEngine) -> Result<Vec<SceneMesh>, GeometryHint> {
        StairBody::from(self.stair())
            .display_mesh(engine)
            .map(|mesh| {
                mesh.map(|mesh| SceneMesh::of_stair(mesh, self.stair()))
                    .into_iter()
                    .collect()
            })
            .map_err(|error| GeometryHint {
                entity_id: self.entity_id().to_string(),
                message: error.to_string(),
            })
    }

    /// The outline of each run and each landing in the contour pen and Line Type of the stair:
    /// as the contour of a cut where the cut plane passes through the stair, seen from above
    /// below it; nothing of a stair above it. Steps, break line and Walking Line come with #606.
    fn plan_pieces(&self, cut_z: f64, attributes: &PlanAttributes) -> PlanPieces {
        let stair = self.stair();
        let layout = stair.layout();
        let (outline_kind, line_kind) = if layout.top() <= cut_z {
            (OutlineKind::View, LineKind::View)
        } else if layout.base() < cut_z {
            (OutlineKind::Cut, LineKind::Contour)
        } else {
            return PlanPieces::default();
        };
        let runs = layout.runs().iter().filter_map(|run| {
            let [right, _, _, left] = *run.steps().first()?.outline();
            let [_, far_right, far_left, _] = *run.steps().last()?.outline();
            Some(vec![right, far_right, far_left, left])
        });
        let landings = layout
            .landings()
            .iter()
            .map(|landing| landing.outline().to_vec());
        let outlines: Vec<Vec<[f64; 2]>> = runs.chain(landings).collect();
        let line_type = attributes
            .line_type(stair.cut_contour_line_type())
            .map(|line_type| line_type.id().to_string());
        PlanPieces {
            lines: outlines
                .iter()
                .map(|outline| SceneLine {
                    entity_id: stair.entity_id().to_string(),
                    points: outline.iter().chain(outline.first()).copied().collect(),
                    pen: stair.cut_contour_pen(),
                    kind: line_kind,
                    layer: None,
                    line_type: line_type.clone(),
                })
                .collect(),
            outlines: outlines
                .into_iter()
                .map(|points| SceneOutline {
                    entity_id: stair.entity_id().to_string(),
                    points,
                    pen: stair.cut_contour_pen(),
                    kind: outline_kind,
                })
                .collect(),
            ..PlanPieces::default()
        }
    }
}

/// The Building Material of the part of `stair` the face `name` (ADR 0007) belongs to. Closed
/// risers have that of the treads, also where the edge of a landing is the riser; open ones that
/// of the waist, whose raw steps show between the treads.
fn material_of<'s>(stair: &'s StairParameters, name: &str) -> Option<&'s StairMaterial> {
    let tread = &stair.tread().material;
    let waist = match stair.construction() {
        StairConstruction::Solid(waist) => Some(&waist.material),
        StairConstruction::Stringer(_) => None,
    };
    match name {
        "tread" => Some(tread),
        "riser" if stair.riser_thickness().is_some() => Some(tread),
        "riser" => waist.or(Some(&stair.landing().material)),
        "waist" | "soffit" => waist,
        "landing-top" | "landing-bottom" | "landing-edge" => Some(&stair.landing().material),
        _ => None,
    }
}

impl SceneMesh {
    /// The scene mesh of the display mesh of `stair`: each group with the Surface of the
    /// Building Material of its part, none for a part without one; the whole with that of the
    /// treads.
    fn of_stair(mesh: geometry::DisplayMesh, stair: &StairParameters) -> Self {
        let surface_of = |name: &str| material_of(stair, name)?.surface.clone();
        Self {
            groups: mesh
                .groups
                .iter()
                .map(|group| SceneFaceGroup {
                    name: group.name.clone(),
                    start: group.start,
                    count: group.count,
                    surface_id: surface_of(&group.name),
                })
                .collect(),
            entity_id: mesh.entity_id,
            positions: mesh.positions,
            normals: mesh.normals,
            indices: mesh.indices,
            layer_index: 0,
            surface_id: surface_of("tread"),
            wireframe: false,
            locked: false,
            ai_access: AiAccess::Free,
            proposed: None,
        }
    }
}
