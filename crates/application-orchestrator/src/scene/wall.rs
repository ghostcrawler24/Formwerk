//! The wall as a component of the scene (Bauteil-Quelle): its body joined at its corners
//! with the walls of its Storeys, from the Project Kernel's typed wall parameters (ADR
//! 0004), as display meshes, cut by the slabs it meets (#316), and as pieces of the floor
//! plan, and the data of the wall the tools work with.

use std::rc::Rc;
use std::sync::Arc;

use geometry::{DisplayMesh, GeometryEngine, PlanCut, PlanLineKind, SlabBody, WallBody};
use project_kernel::{DerivedModel, ProjectSnapshot, WallParameters};

use super::plan::PlanAttributes;
use super::source::{ComponentSource, PlanPieces};
use super::types::{
    GeometryHint, LineKind, OutlineKind, SceneCutPolygon, SceneFaceGroup, SceneHatchOrientation,
    SceneLine, SceneMesh, SceneOutline, SceneWall,
};
use crate::AiAccess;

/// The walls of `derived`, the derived model of `snapshot`, on a Storey of the project as
/// components of the scene, in the kernel's order: the kind the scene always knows
/// (`ComponentSources`).
pub(super) fn wall_sources(
    snapshot: &ProjectSnapshot,
    derived: &Arc<DerivedModel>,
) -> Vec<Box<dyn ComponentSource>> {
    let storeys = snapshot.storeys();
    let on_a_storey = |wall: &WallParameters| {
        storeys
            .iter()
            .any(|storey| storey.id() == wall.base_storey())
    };
    // Corners join with every wall on a Storey; whether a hidden partner is cut against
    // is the kernel's intersected connections (#173), not the scene's filter of the Layers.
    let on_storeys: Option<Rc<[WallParameters]>> =
        (!derived.walls().iter().all(on_a_storey)).then(|| {
            derived
                .walls()
                .iter()
                .filter(|wall| on_a_storey(wall))
                .cloned()
                .collect()
        });
    let count = on_storeys
        .as_ref()
        .map_or(derived.walls().len(), |walls| walls.len());
    (0..count)
        .map(|index| {
            Box::new(WallSource {
                index,
                on_storeys: on_storeys.clone(),
                derived: Arc::clone(derived),
            }) as Box<dyn ComponentSource>
        })
        .collect()
}

/// A wall of the scene, the one at `index` of [`WallSource::all_walls`], joined with the
/// others and cut by the slabs of `derived` it meets, whatever their Storey (#316).
struct WallSource {
    index: usize,
    /// The walls on a Storey of the project if some are on none (a Validation Error).
    on_storeys: Option<Rc<[WallParameters]>>,
    derived: Arc<DerivedModel>,
}

impl WallSource {
    /// The walls on a Storey of the project, as a rule all of the derived model.
    fn all_walls(&self) -> &[WallParameters] {
        self.on_storeys
            .as_deref()
            .unwrap_or_else(|| self.derived.walls())
    }

    fn wall(&self) -> &WallParameters {
        &self.all_walls()[self.index]
    }

    /// The wall, cut at its L corners with the walls among [`WallSource::all_walls`].
    fn body(&self) -> WallBody {
        WallBody::joined(self.wall(), self.all_walls())
    }
}

impl ComponentSource for WallSource {
    fn entity_id(&self) -> &str {
        self.wall().entity_id()
    }

    fn base_storey(&self) -> &str {
        self.wall().base_storey()
    }

    /// The kernel's cache key of the wall.
    fn cache_key(&self) -> &str {
        self.wall().metadata().cache_key()
    }

    /// One display mesh per layer, cut by the slabs the wall meets.
    fn bodies(&self, engine: &dyn GeometryEngine) -> Result<Vec<SceneMesh>, GeometryHint> {
        let wall = self.wall();
        self.body()
            .display_meshes_meeting(&SlabBody::meeting(wall, self.derived.slabs()), engine)
            .map(|meshes| {
                meshes
                    .into_iter()
                    .enumerate()
                    .map(|(index, mesh)| SceneMesh::of_layer(mesh, wall, index))
                    .collect()
            })
            .map_err(|error| GeometryHint {
                entity_id: wall.entity_id().to_string(),
                message: error.to_string(),
            })
    }

    /// The lines of the wall, its cut areas and their outlines, or its view line below the
    /// cut plane; nothing above it. An area whose Building Material has no cut fill, or one
    /// with a Hatch Pattern that does not exist, has only its outline.
    fn plan_pieces(&self, cut_z: f64, attributes: &PlanAttributes) -> PlanPieces {
        let wall = self.wall();
        let mut pieces = PlanPieces::default();
        let outline = |points: Vec<[f64; 2]>, kind| SceneOutline {
            entity_id: wall.entity_id().to_string(),
            points,
            pen: wall.cut_contour_pen(),
            kind,
        };
        let body = self.body();
        let contour_line_type = attributes.line_type(wall.cut_contour_line_type());
        pieces.lines.extend(
            SceneLine::of_wall(wall, &body, cut_z)
                .into_iter()
                .map(|line| line.with_contour_line_type(contour_line_type))
                .map(|line| line.with_layer_line(wall, attributes)),
        );
        match body.plan_cut(cut_z) {
            Ok(PlanCut::Cut(areas)) => {
                for area in areas {
                    if let Some(fill) = area
                        .material
                        .as_deref()
                        .and_then(|material| attributes.cut_fill(material))
                    {
                        pieces.cut_polygons.push(SceneCutPolygon {
                            entity_id: wall.entity_id().to_string(),
                            layers: area
                                .layers
                                .iter()
                                .map(|&layer| u32::try_from(layer).unwrap_or(u32::MAX))
                                .collect(),
                            points: area.polygon.clone(),
                            hatch_pattern_id: fill.hatch_pattern().to_string(),
                            foreground_pen: fill.foreground_pen(),
                            background_pen: fill.background_pen(),
                            hatch_orientation: SceneHatchOrientation::of(
                                wall,
                                area.layers.first().copied().unwrap_or(0),
                            ),
                        });
                    }
                    pieces
                        .outlines
                        .push(outline(area.polygon, OutlineKind::Cut));
                }
            }
            Ok(PlanCut::Below(points)) => pieces.outlines.push(outline(points, OutlineKind::View)),
            // A wall above the plane does not appear; one with an inclined axis has no
            // mesh either.
            Ok(PlanCut::Above) | Err(_) => {}
        }
        pieces
    }

    fn scene_wall(&self) -> Option<SceneWall> {
        Some(self.wall().into())
    }
}

impl From<&WallParameters> for SceneWall {
    fn from(wall: &WallParameters) -> Self {
        let [[start_x, start_y, _], [end_x, end_y, _]] = wall.axis();
        Self {
            entity_id: wall.entity_id().to_string(),
            axis: [[start_x, start_y], [end_x, end_y]],
            arc_angle: wall.arc_angle(),
            thickness: wall.thickness(),
            height: wall.height(),
            reference_offset: wall.reference_offset(),
            connections: wall.connections().into(),
            locked: false,
            ai_access: AiAccess::Free,
            proposed: None,
        }
    }
}

impl SceneMesh {
    /// The scene mesh of the display mesh of `wall`'s layer `layer_index`.
    fn of_layer(mesh: DisplayMesh, wall: &WallParameters, layer_index: usize) -> Self {
        let surface_id = wall
            .layers()
            .get(layer_index)
            .and_then(|layer| layer.surface())
            .map(str::to_string);
        Self {
            groups: face_groups(&mesh, wall, surface_id.as_deref()),
            entity_id: mesh.entity_id,
            positions: mesh.positions,
            normals: mesh.normals,
            indices: mesh.indices,
            layer_index: u32::try_from(layer_index).unwrap_or(u32::MAX),
            surface_id,
            wireframe: false,
            locked: false,
            ai_access: AiAccess::Free,
            proposed: None,
        }
    }
}

/// The groups of `mesh`, a layer of `wall` with the Surface `layer_surface`, each with the
/// Surface of its side, else the layer's.
fn face_groups(
    mesh: &DisplayMesh,
    wall: &WallParameters,
    layer_surface: Option<&str>,
) -> Vec<SceneFaceGroup> {
    mesh.groups
        .iter()
        .map(|group| SceneFaceGroup {
            name: group.name.clone(),
            start: group.start,
            count: group.count,
            surface_id: wall
                .side_surface(&group.name)
                .or(layer_surface)
                .map(str::to_string),
        })
        .collect()
}

impl SceneLine {
    /// The lines of the floor plan of `wall`, cut at its joints as `body`, with the cut
    /// plane at the height `cut_z`, each in the wall's contour pen; none for a wall with an
    /// inclined axis.
    fn of_wall(wall: &WallParameters, body: &WallBody, cut_z: f64) -> Vec<Self> {
        let layer = |index: usize| Some(u32::try_from(index).unwrap_or(u32::MAX));
        body.plan_lines(cut_z)
            .unwrap_or_default()
            .into_iter()
            .map(|line| {
                let (kind, layer) = match line.kind {
                    PlanLineKind::Contour => (LineKind::Contour, None),
                    PlanLineKind::Boundary { layer: index } => (LineKind::Boundary, layer(index)),
                    PlanLineKind::End { layer: index } => (LineKind::End, layer(index)),
                    PlanLineKind::View => (LineKind::View, None),
                    PlanLineKind::Symbol => (LineKind::Symbol, None),
                };
                Self {
                    entity_id: wall.entity_id().to_string(),
                    points: line.points,
                    pen: wall.cut_contour_pen(),
                    kind,
                    layer,
                    line_type: None,
                }
            })
            .collect()
    }

    /// The line with `line_type`, the wall's Line Type of the contour, if it is a contour or
    /// view line; other lines stay as they are.
    fn with_contour_line_type(self, line_type: Option<&project_kernel::LineType>) -> Self {
        match self.kind {
            LineKind::Contour | LineKind::View => Self {
                line_type: line_type.map(|line_type| line_type.id().to_string()),
                ..self
            },
            LineKind::Boundary | LineKind::End | LineKind::Symbol => self,
        }
    }

    /// The line with the pen and Line Type of its layer of `wall`, if it is a boundary or an
    /// end line (#180): those the wall's typed parameters resolve from its Assembly and its
    /// override of the boundaries; a Line Type `attributes` cannot read draws solid. Other
    /// lines stay as they are.
    fn with_layer_line(self, wall: &WallParameters, attributes: &PlanAttributes) -> Self {
        let Some(layer) = self
            .layer
            .and_then(|index| wall.layers().get(usize::try_from(index).ok()?))
        else {
            return self;
        };
        let (pen, line_type) = match self.kind {
            LineKind::Boundary => (layer.boundary_pen(), layer.boundary_line_type()),
            LineKind::End => (layer.end_pen(), layer.end_line_type()),
            LineKind::Contour | LineKind::View | LineKind::Symbol => return self,
        };
        Self {
            pen,
            line_type: attributes
                .line_type(line_type)
                .map(|line_type| line_type.id().to_string()),
            ..self
        }
    }
}

impl SceneHatchOrientation {
    /// Of the hatch of the cut area of `wall`'s layer `layer`, by the `hatchOrientation` of
    /// the wall or, with an Assembly, of the layer (see the type, #195), as the kernel places it
    /// ([`WallParameters::hatch_frame`]).
    fn of(wall: &WallParameters, layer: usize) -> Self {
        let frame = wall.hatch_frame(layer);
        Self {
            origin: frame.origin,
            x_axis: frame.x_axis,
            y_axis: frame.y_axis,
        }
    }
}
