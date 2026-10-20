//! Scene of each Storey: the display meshes of its walls, one per layer, built by the
//! [`GeometryEngine`] from the Project Kernel's typed wall parameters, the table of the
//! Surfaces they use, a geometry hint for every wall the engine rejects, and the data of
//! each wall the tools and the hotspots of the viewport work with (axis, thickness,
//! reference side, connections). For the 3D view, the scene of all Storeys holds the
//! meshes of every Storey together.
//!
//! Only changed walls are built again (ADR 0004): the meshes stay in memory under the
//! kernel's cache key of the wall, and only a wall with a key the orchestrator does not
//! know yet goes to the engine. `.cache/` on disk comes later.

use std::collections::{HashMap, HashSet};

use geometry::{DisplayMesh, GeometryEngine, StraightWall};
use project_kernel::{ProjectSnapshot, WallParameters, derive_surfaces, derive_wall_parameters};
use serde::{Deserialize, Serialize};

/// The display meshes of the walls whose Base Storey is one Storey, and the Surfaces they
/// use.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreyScene {
    /// ID of the Storey.
    pub storey_id: String,
    /// One display mesh per layer of each wall of the Storey with typed wall parameters,
    /// in the order of the project's 3D Objects and then of the layers. A wall the engine
    /// rejects is missing here and stands in the geometry hints instead.
    pub meshes: Vec<SceneMesh>,
    /// The data of each wall of the Storey with typed wall parameters that the tools and
    /// the hotspots of the viewport (body, end points of the axis, long edges) work with,
    /// e.g. to snap to a wall end, in the order of the project's 3D Objects; also of a wall
    /// the engine rejects.
    pub walls: Vec<SceneWall>,
    /// The Surfaces the meshes name, each once, in the order of their first mesh.
    pub surfaces: Vec<SceneSurface>,
}

/// The scene of all Storeys for the 3D view: the display meshes of every wall whose Base
/// Storey is a Storey of the project, each at its height, and the Surfaces they use.
#[derive(Debug, Clone, Default, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AllStoreysScene {
    /// One display mesh per layer of each wall, in the order of the project's 3D Objects
    /// and then of the layers; the meshes of the Storeys' scenes, of all of them together. A
    /// wall the engine rejects is missing here and stands in the geometry hints instead.
    pub meshes: Vec<SceneMesh>,
    /// The Surfaces the meshes name, each once, in the order of their first mesh.
    pub surfaces: Vec<SceneSurface>,
}

/// A Surface (CAD Attribute): how the layers of a Building Material look in 3D.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneSurface {
    /// ID of the Surface.
    pub id: String,
    /// Name of the Surface.
    pub name: String,
    /// Colour as `#rrggbb`.
    pub color: String,
    /// Supplied texture as `builtin:<name>`; `null` without one.
    pub texture: Option<String>,
    /// Width and height one repetition of the texture covers, in metres.
    pub texture_size: [f64; 2],
    /// Roughness from 0 to 1.
    pub roughness: f64,
    /// Metalness from 0 to 1.
    pub metalness: f64,
    /// Transparency from 0 (opaque) to 1.
    pub transparency: f64,
}

impl From<&project_kernel::Surface> for SceneSurface {
    fn from(surface: &project_kernel::Surface) -> Self {
        Self {
            id: surface.id().to_string(),
            name: surface.name().to_string(),
            color: surface.color().to_string(),
            texture: surface.texture().map(str::to_string),
            texture_size: surface.texture_size(),
            roughness: surface.roughness(),
            metalness: surface.metalness(),
            transparency: surface.transparency(),
        }
    }
}

/// A wall of a Storey's scene, from the Project Kernel's typed wall parameters (ADR 0004).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneWall {
    /// ID of the wall's 3D Object.
    pub entity_id: String,
    /// Start and end point of the axis, the reference line, in plan, `[x, y]` in metres.
    pub axis: [[f64; 2]; 2],
    /// Total thickness across the axis (metres).
    pub thickness: f64,
    /// On which side of the body the axis lies.
    pub reference_side: ReferenceSide,
    /// The wall ends each end of the axis is connected to (Verknüpfung).
    pub connections: WallConnections,
}

/// Where the axis of a wall lies on its body, looking from the start to the end point of
/// the axis: on its left long edge, on its right one, or in the middle between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ReferenceSide {
    /// The axis is the left long edge; the thickness grows to the right.
    Left,
    /// The axis is the right long edge; the thickness grows to the left.
    Right,
    /// The axis lies in the middle; half the thickness on each side.
    Center,
}

/// One end of a wall's axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum WallEnd {
    /// The first point of the axis.
    Start,
    /// The last point of the axis.
    End,
}

/// An end of a wall, as a connection names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WallEndRef {
    /// ID of the wall.
    pub wall_id: String,
    /// Which end of its axis.
    pub end: WallEnd,
}

/// Per end of a wall's axis, the wall ends it is connected to; an end without connection
/// has an empty list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WallConnections {
    /// The wall ends the start of the axis is connected to.
    pub start: Vec<WallEndRef>,
    /// The wall ends the end of the axis is connected to.
    pub end: Vec<WallEndRef>,
}

impl From<&project_kernel::WallConnections> for WallConnections {
    fn from(connections: &project_kernel::WallConnections) -> Self {
        let ends = |ends: &[project_kernel::WallEndRef]| {
            ends.iter()
                .map(|end| WallEndRef {
                    wall_id: end.wall_id.clone(),
                    end: match end.end {
                        project_kernel::WallEnd::Start => WallEnd::Start,
                        project_kernel::WallEnd::End => WallEnd::End,
                    },
                })
                .collect()
        };
        Self {
            start: ends(&connections.start),
            end: ends(&connections.end),
        }
    }
}

impl From<&WallEndRef> for project_kernel::WallEndRef {
    fn from(end: &WallEndRef) -> Self {
        Self {
            wall_id: end.wall_id.clone(),
            end: match end.end {
                WallEnd::Start => project_kernel::WallEnd::Start,
                WallEnd::End => project_kernel::WallEnd::End,
            },
        }
    }
}

impl From<&WallConnections> for project_kernel::WallConnections {
    fn from(connections: &WallConnections) -> Self {
        let ends = |ends: &[WallEndRef]| ends.iter().map(Into::into).collect();
        Self {
            start: ends(&connections.start),
            end: ends(&connections.end),
        }
    }
}

impl From<project_kernel::ReferenceSide> for ReferenceSide {
    fn from(reference_side: project_kernel::ReferenceSide) -> Self {
        match reference_side {
            project_kernel::ReferenceSide::Left => Self::Left,
            project_kernel::ReferenceSide::Right => Self::Right,
            project_kernel::ReferenceSide::Center => Self::Center,
        }
    }
}

impl From<&WallParameters> for SceneWall {
    fn from(wall: &WallParameters) -> Self {
        let [[start_x, start_y, _], [end_x, end_y, _]] = wall.axis();
        Self {
            entity_id: wall.entity_id().to_string(),
            axis: [[start_x, start_y], [end_x, end_y]],
            thickness: wall.thickness(),
            reference_side: wall.reference_side().into(),
            connections: wall.connections().into(),
        }
    }
}

/// Display mesh of one layer of a 3D Object as number sequences, in project coordinates
/// (metres) with Z up. Every face has its own vertices; triangles run counter-clockwise
/// seen from outside. A 3D Object has one mesh per layer.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneMesh {
    /// ID of the 3D Object (a Project Entity ID).
    pub entity_id: String,
    /// Vertex positions as consecutive x, y, z.
    pub positions: Vec<f32>,
    /// Unit normal per vertex as consecutive x, y, z.
    pub normals: Vec<f32>,
    /// Every three indices into the vertices form one triangle.
    pub indices: Vec<u32>,
    /// Index of the layer the mesh shows, counted from 0 at the wall's left face (seen from
    /// the start to the end of its axis).
    pub layer_index: u32,
    /// ID of the Surface of the layer's Building Material (see the Storey's `surfaces`);
    /// `null` for a layer without one.
    pub surface_id: Option<String>,
}

/// Geometry hint: a wall the geometry engine could not turn into a display mesh. It
/// stands next to the kernel's diagnostics, and the other walls still appear.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GeometryHint {
    /// ID of the wall's 3D Object.
    pub entity_id: String,
    /// Message of the engine (English in M1).
    pub message: String,
}

impl SceneMesh {
    /// The scene mesh of the display mesh of `wall`'s layer `layer_index`.
    fn of_layer(mesh: DisplayMesh, wall: &WallParameters, layer_index: usize) -> Self {
        Self {
            entity_id: mesh.entity_id,
            positions: mesh.positions,
            normals: mesh.normals,
            indices: mesh.indices,
            layer_index: u32::try_from(layer_index).unwrap_or(u32::MAX),
            surface_id: wall
                .layers()
                .get(layer_index)
                .and_then(|layer| layer.surface())
                .map(str::to_string),
        }
    }
}

/// The scenes of a loaded project and its geometry hints.
pub(crate) struct ProjectScenes {
    /// One scene per Storey, in the order of the project's Storeys.
    pub(crate) per_storey: Vec<StoreyScene>,
    /// The scene of all Storeys together, for the 3D view.
    pub(crate) all_storeys: AllStoreysScene,
    /// The walls the engine rejected, in the order of the project's 3D Objects.
    pub(crate) geometry_hints: Vec<GeometryHint>,
}

/// The result of the engine for each wall in memory, under the wall's cache key.
#[derive(Default)]
pub(crate) struct WallMeshes {
    built: HashMap<String, Result<Vec<SceneMesh>, GeometryHint>>,
}

impl WallMeshes {
    /// The scenes and geometry hints of `snapshot`. Only walls whose Base Storey is a
    /// Storey of the project are built, and only those with a new cache key go to the
    /// engine; a rejection is kept like a mesh until the wall changes. Walls that no
    /// longer exist or have changed leave the memory.
    pub(crate) fn scenes(
        &mut self,
        engine: &dyn GeometryEngine,
        snapshot: &ProjectSnapshot,
    ) -> ProjectScenes {
        let storeys = snapshot.storeys();
        let walls: Vec<WallParameters> = derive_wall_parameters(snapshot)
            .into_iter()
            .filter(|wall| {
                storeys
                    .iter()
                    .any(|storey| storey.id() == wall.base_storey())
            })
            .collect();

        let current_keys: HashSet<&str> = walls.iter().map(cache_key).collect();
        self.built
            .retain(|key, _| current_keys.contains(key.as_str()));
        for wall in &walls {
            self.built
                .entry(cache_key(wall).to_string())
                .or_insert_with(|| {
                    StraightWall::from(wall)
                        .display_meshes(engine)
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
                });
        }

        let built = |wall: &WallParameters| &self.built[cache_key(wall)];
        let meshes_of = |walls: &mut dyn Iterator<Item = &WallParameters>| -> Vec<SceneMesh> {
            walls
                .filter_map(|wall| built(wall).as_ref().ok())
                .flatten()
                .cloned()
                .collect()
        };
        let surfaces = derive_surfaces(snapshot);
        let all_meshes = meshes_of(&mut walls.iter());
        ProjectScenes {
            per_storey: storeys
                .iter()
                .map(|storey| {
                    let meshes = meshes_of(
                        &mut walls
                            .iter()
                            .filter(|wall| wall.base_storey() == storey.id()),
                    );
                    StoreyScene {
                        storey_id: storey.id().to_string(),
                        surfaces: surfaces_of(&meshes, &surfaces),
                        walls: walls
                            .iter()
                            .filter(|wall| wall.base_storey() == storey.id())
                            .map(SceneWall::from)
                            .collect(),
                        meshes,
                    }
                })
                .collect(),
            all_storeys: AllStoreysScene {
                surfaces: surfaces_of(&all_meshes, &surfaces),
                meshes: all_meshes,
            },
            geometry_hints: walls
                .iter()
                .filter_map(|wall| built(wall).as_ref().err().cloned())
                .collect(),
        }
    }

    /// Forgets every wall, e.g. when the project is closed.
    pub(crate) fn clear(&mut self) {
        self.built.clear();
    }
}

/// The Surfaces among `surfaces` that `meshes` name, each once, in the order of their first
/// mesh.
fn surfaces_of(meshes: &[SceneMesh], surfaces: &[project_kernel::Surface]) -> Vec<SceneSurface> {
    let mut used: Vec<&str> = Vec::new();
    for surface in meshes.iter().filter_map(|mesh| mesh.surface_id.as_deref()) {
        if !used.contains(&surface) {
            used.push(surface);
        }
    }
    used.iter()
        .filter_map(|id| surfaces.iter().find(|surface| surface.id() == *id))
        .map(SceneSurface::from)
        .collect()
}

fn cache_key(wall: &WallParameters) -> &str {
    wall.metadata().cache_key()
}
