//! Scene of each Storey: the display meshes of its walls, built by the [`GeometryEngine`]
//! from the Project Kernel's typed wall parameters, a geometry hint for every wall the
//! engine rejects, and the data of each wall the tools and the hotspots of the viewport
//! work with (axis, thickness, reference side, connections).
//!
//! Only changed walls are built again (ADR 0004): the meshes stay in memory under the
//! kernel's cache key of the wall, and only a wall with a key the orchestrator does not
//! know yet goes to the engine. `.cache/` on disk comes later.

use std::collections::{HashMap, HashSet};

use geometry::{DisplayMesh, GeometryEngine, StraightWall};
use project_kernel::{ProjectSnapshot, WallParameters, derive_wall_parameters};
use serde::{Deserialize, Serialize};

/// The display meshes of the walls whose Base Storey is one Storey.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreyScene {
    /// ID of the Storey.
    pub storey_id: String,
    /// One display mesh per wall of the Storey with typed wall parameters, in the order
    /// of the project's 3D Objects. A wall the engine rejects is missing here and stands
    /// in the geometry hints instead.
    pub meshes: Vec<SceneMesh>,
    /// The data of each wall of the Storey with typed wall parameters that the tools and
    /// the hotspots of the viewport (body, end points of the axis, long edges) work with,
    /// e.g. to snap to a wall end, in the order of the project's 3D Objects; also of a wall
    /// the engine rejects.
    pub walls: Vec<SceneWall>,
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
    /// Height of the wall (metres).
    pub height: f64,
    /// On which side of the body the axis lies.
    pub reference_side: ReferenceSide,
    /// The wall ends each end of the axis is connected to (Verknüpfung).
    pub connections: WallConnections,
}

/// Where the axis of a wall lies on its body, looking from the start to the end point of
/// the axis: on its left long edge, on its right one, or in the middle between them.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type,
)]
#[serde(rename_all = "camelCase")]
pub enum ReferenceSide {
    /// The axis is the left long edge; the thickness grows to the right.
    Left,
    /// The axis is the right long edge; the thickness grows to the left.
    Right,
    /// The axis lies in the middle; half the thickness on each side.
    #[default]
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

impl From<ReferenceSide> for project_kernel::ReferenceSide {
    fn from(reference_side: ReferenceSide) -> Self {
        match reference_side {
            ReferenceSide::Left => Self::Left,
            ReferenceSide::Right => Self::Right,
            ReferenceSide::Center => Self::Center,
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
            height: wall.height(),
            reference_side: wall.reference_side().into(),
            connections: wall.connections().into(),
        }
    }
}

/// Display mesh of one 3D Object as number sequences, in project coordinates (metres) with
/// Z up. Every face has its own vertices; triangles run counter-clockwise seen from
/// outside.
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

impl From<DisplayMesh> for SceneMesh {
    fn from(mesh: DisplayMesh) -> Self {
        Self {
            entity_id: mesh.entity_id,
            positions: mesh.positions,
            normals: mesh.normals,
            indices: mesh.indices,
        }
    }
}

/// The scenes of a loaded project and its geometry hints.
pub(crate) struct ProjectScenes {
    /// One scene per Storey, in the order of the project's Storeys.
    pub(crate) per_storey: Vec<StoreyScene>,
    /// The walls the engine rejected, in the order of the project's 3D Objects.
    pub(crate) geometry_hints: Vec<GeometryHint>,
}

/// The result of the engine for each wall in memory, under the wall's cache key.
#[derive(Default)]
pub(crate) struct WallMeshes {
    built: HashMap<String, Result<SceneMesh, GeometryHint>>,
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
                    engine
                        .wall_mesh(&StraightWall::from(wall))
                        .map(SceneMesh::from)
                        .map_err(|error| GeometryHint {
                            entity_id: wall.entity_id().to_string(),
                            message: error.to_string(),
                        })
                });
        }

        let built = |wall: &WallParameters| &self.built[cache_key(wall)];
        ProjectScenes {
            per_storey: storeys
                .iter()
                .map(|storey| StoreyScene {
                    storey_id: storey.id().to_string(),
                    meshes: walls
                        .iter()
                        .filter(|wall| wall.base_storey() == storey.id())
                        .filter_map(|wall| built(wall).as_ref().ok().cloned())
                        .collect(),
                    walls: walls
                        .iter()
                        .filter(|wall| wall.base_storey() == storey.id())
                        .map(SceneWall::from)
                        .collect(),
                })
                .collect(),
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

fn cache_key(wall: &WallParameters) -> &str {
    wall.metadata().cache_key()
}
