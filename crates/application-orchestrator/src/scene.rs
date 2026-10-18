//! Scene of each Storey: the display meshes of its walls, built by the [`GeometryEngine`]
//! from the Project Kernel's typed wall parameters, and a geometry hint for every wall the
//! engine rejects.
//!
//! Only changed walls are built again (ADR 0004): the meshes stay in memory under the
//! kernel's cache key of the wall, and only a wall with a key the orchestrator does not
//! know yet goes to the engine. `.cache/` on disk comes later.

use std::collections::{HashMap, HashSet};

use geometry::{DisplayMesh, GeometryEngine, StraightWall};
use project_kernel::{ProjectSnapshot, WallParameters, derive_wall_parameters};
use serde::Serialize;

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
