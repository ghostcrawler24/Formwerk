//! The stair as a component of the scene (Bauteil-Quelle, #605), on its Base Storey: one body
//! from the Project Kernel's typed stair parameters (`geometry::StairBody`), each group of its
//! faces with the Surface of the Building Material of its part, and in the floor plan its lines
//! (`stair_plan.rs`, #606) and the areas of its runs and landings, or of its wound steps and its
//! column (#611), which a click hits.

use std::sync::Arc;

use geometry::{GeometryEngine, StairBody};
use project_kernel::{
    ComponentKind, DerivedModel, StairConstruction, StairFlight, StairForm, StairMaterial,
    StairParameters, StairRise, StairShape,
};

use super::mesh_store::{ComponentMesh, MeshGeometry};
use super::plan::{HIDDEN_LINE_TYPE, PlanAttributes, SOLID_FILL};
use super::source::{ComponentSource, PlanPieces};
use super::stair_plan::StairPlan;
use super::types::{
    GeometryHint, LineKind, OutlineKind, SceneCutPolygon, SceneFaceGroup, SceneHatchOrientation,
    SceneLine, SceneOutline, SceneStair, SceneStairRise, SceneStairShape, SceneStairSpiral,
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
    fn bodies(&self, engine: &dyn GeometryEngine) -> Result<Vec<ComponentMesh>, GeometryHint> {
        StairBody::from(self.stair())
            .display_mesh(engine)
            .map(|mesh| {
                mesh.map(|mesh| ComponentMesh::of_stair(mesh, self.stair()))
                    .into_iter()
                    .collect()
            })
            .map_err(|error| GeometryHint {
                entity_id: self.entity_id().to_string(),
                message: error.to_string(),
            })
    }

    /// Its lines ([`StairPlan`]), all in the contour pen of the stair: sides, risers and
    /// handrail before the break line as view lines in its Line Type, the break line as contour, what lies beyond it
    /// as dashed symbol lines, Walking Line, arrow and numbers as solid ones, the dot at the
    /// Antritt as a filled area. The outlines are the areas of its runs and landings, all of
    /// them, whatever the cut plane: a click hits the whole stair. Only the lines before the
    /// break line follow the Line Type of an Umbau-Filter or an override. Simplified (#589), it
    /// has neither numbers nor handrail.
    fn plan_pieces(&self, cut_z: f64, attributes: &PlanAttributes) -> PlanPieces {
        let stair = self.stair();
        let layout = stair.layout();
        let plan = StairPlan::of(stair, cut_z, attributes.plan_display(&ComponentKind::Stair));
        let pen = stair.cut_contour_pen();
        let line_type = attributes
            .line_type(stair.cut_contour_line_type())
            .map(|line_type| line_type.id());
        let lines = |points: Vec<Vec<[f64; 2]>>, kind: LineKind, line_type: Option<&str>| {
            points
                .into_iter()
                .map(|points| SceneLine {
                    entity_id: stair.entity_id().to_string(),
                    points,
                    pen,
                    kind,
                    layer: None,
                    line_type: line_type.map(str::to_string),
                })
                .collect::<Vec<_>>()
        };
        let break_line = plan.break_line.into_iter().collect();
        let symbols = [
            lines(plan.hidden, LineKind::Symbol, Some(HIDDEN_LINE_TYPE)),
            lines(break_line, LineKind::Contour, None),
            lines(plan.walking_line, LineKind::Symbol, None),
            lines(plan.numbers, LineKind::Symbol, None),
        ]
        .concat();
        let lines = lines(plan.visible, LineKind::View, line_type);

        let kind = if layout.base() < cut_z && cut_z < layout.top() {
            OutlineKind::Cut
        } else {
            OutlineKind::View
        };
        let runs = layout
            .runs()
            .iter()
            .filter_map(|run| run.outline().map(Vec::from));
        let landings = layout
            .landings()
            .iter()
            .map(|landing| landing.outline().to_vec());
        let wound = layout
            .flight()
            .into_iter()
            .flat_map(|flight| flight.steps().iter().map(|step| step.outline().to_vec()));
        let column = layout.flight().and_then(StairFlight::column);
        PlanPieces {
            cut_polygons: vec![SceneCutPolygon {
                entity_id: stair.entity_id().to_string(),
                layers: Vec::new(),
                points: plan.dot,
                hatch_pattern_id: SOLID_FILL.to_string(),
                foreground_pen: pen,
                background_pen: None,
                hatch_orientation: SceneHatchOrientation {
                    origin: [0.0, 0.0],
                    x_axis: [1.0, 0.0],
                    y_axis: [0.0, 1.0],
                },
            }],
            outlines: runs
                .chain(landings)
                .chain(wound)
                .chain(column.map(|column| column.outline))
                .map(|points| SceneOutline {
                    entity_id: stair.entity_id().to_string(),
                    points,
                    pen,
                    kind,
                })
                .collect(),
            lines,
            symbols,
            areas: Vec::new(),
        }
    }

    fn scene_stair(&self) -> Option<SceneStair> {
        Some(SceneStair {
            entity_id: self.entity_id().to_string(),
            walking_line: self.stair().walking_line().to_vec(),
            shape: self.stair().shape().into(),
            locked: false,
            ai_access: AiAccess::Free,
        })
    }
}

impl From<&StairShape> for SceneStairShape {
    fn from(shape: &StairShape) -> Self {
        Self {
            form: shape.form.record_text().to_string(),
            spiral: match shape.form {
                StairForm::Spiral(spiral) => Some(SceneStairSpiral {
                    turn: spiral.turn.record_text().to_string(),
                    angle: spiral.angle,
                }),
                StairForm::Landing | StairForm::Winder => None,
            },
            walking_line_side: shape.walking_line_side.record_text().to_string(),
            width: shape.width,
            base: shape.base,
            top: shape.top,
            landing_length: shape.landing_length,
            rise: match shape.rise {
                StairRise::TargetRiser(length) => SceneStairRise::TargetRiser { length },
                StairRise::StepRule(length) => SceneStairRise::StepRule { length },
            },
            riser_count: shape.riser_count,
            going: shape.going,
        }
    }
}

/// The Building Material of the part of `stair` the face `name` (ADR 0007) belongs to. Closed
/// risers have that of the treads, also where the edge of a landing is the riser; open ones that
/// of the waist, whose raw steps show between the treads.
fn material_of<'s>(stair: &'s StairParameters, name: &str) -> Option<&'s StairMaterial> {
    let tread = &stair.tread().material;
    let (waist, stringer) = match stair.construction() {
        StairConstruction::Solid(waist) => (Some(&waist.material), None),
        StairConstruction::Stringer(stringer) => (None, Some(&stringer.material)),
    };
    match name {
        "tread" => Some(tread),
        "riser" if stair.riser_thickness().is_some() => Some(tread),
        "riser" => waist.or(Some(&stair.landing().material)),
        "waist" | "soffit" => waist,
        "stringer-left" | "stringer-right" => stringer,
        // What carries the steps on the other side.
        "column" => waist.or(stringer),
        "handrail" => stair.handrail().map(|handrail| &handrail.material),
        "landing-top" | "landing-bottom" | "landing-edge" => Some(&stair.landing().material),
        _ => None,
    }
}

impl ComponentMesh {
    /// The mesh of the scene of the display mesh of `stair`: each group with the Surface of the
    /// Building Material of its part, none for a part without one; the whole with that of the
    /// treads.
    fn of_stair(mesh: geometry::DisplayMesh, stair: &StairParameters) -> Self {
        let surface_of = |name: &str| material_of(stair, name)?.surface.clone();
        Self {
            geometry: MeshGeometry {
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
                positions: mesh.positions,
                normals: mesh.normals,
                indices: mesh.indices,
                edges: mesh.edges,
            },
            surface_id: surface_of("tread"),
        }
    }
}
