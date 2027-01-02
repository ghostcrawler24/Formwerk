//! The Mesh-Store (#618): the geometry of the display meshes of every scene that went out,
//! under its Mesh Key, whichever mesh cache built it. It lies beside the orchestrator behind a
//! lock of its own, so whoever has a clone reads it without waiting for the backend thread.
//!
//! It holds what a view may still ask for: the meshes of the last two states of the open
//! project that went out, of the last two previews of the AI, and of the other states drawn last
//! (a commit of the Compare Mode or of a view on a branch, the states of a merge). They are kept
//! apart, so a view on a branch never pushes out a mesh of the open project. The geometry is
//! shared with the mesh caches, not copied.
//!
//! Beside each mesh it holds the triangles of the floor plans of these scenes (#662), under their
//! Plan-Geometrie-Schlüssel, for as long and found the same way.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::plan_cache::key_text;
use super::plan_geometry::PlanGeometry;
use super::types::{SceneFaceGroup, SceneMesh, ScenePlanKey};
use crate::AiAccess;
use crate::state_scene::StateKey;

/// How many states other than the open project the store holds the meshes of; those drawn
/// longest ago go first. Twice as many as stay in memory to be drawn again (`KEPT_STATES`): when
/// many views draw their states one after the other, each still finds the meshes of its own.
const HELD_STATES: usize = 16;

/// The geometry of a display mesh, in project coordinates (metres) with Z up: what a Mesh Key
/// names. Every face has its own vertices; triangles run counter-clockwise seen from outside.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshGeometry {
    /// Vertex positions as consecutive x, y, z.
    pub positions: Vec<f32>,
    /// Unit normal per vertex as consecutive x, y, z.
    pub normals: Vec<f32>,
    /// Every three indices into the vertices form one triangle.
    pub indices: Vec<u32>,
    /// The triangles by the name of the faces they lie on (ADR 0007), each group with the
    /// Surface it shows, like the groups of a three.js `BufferGeometry`: ranges of `indices`
    /// one after the other that together hold every triangle once.
    pub groups: Vec<SceneFaceGroup>,
    /// The model edges as line segments: x, y, z of both ends, six numbers per segment
    /// (`geometry::DisplayMesh::edges`).
    pub edges: Vec<f32>,
}

impl MeshGeometry {
    /// That of `mesh`, each group of faces with the Surface `surface_of` gives its name.
    pub(super) fn of(
        mesh: geometry::DisplayMesh,
        surface_of: impl Fn(&str) -> Option<String>,
    ) -> Self {
        let groups = mesh.groups.into_iter().map(|group| SceneFaceGroup {
            surface_id: surface_of(&group.name),
            name: group.name,
            start: group.start,
            count: group.count,
        });
        Self {
            groups: groups.collect(),
            positions: mesh.positions,
            normals: mesh.normals,
            indices: mesh.indices,
            edges: mesh.edges,
        }
    }
}

/// The display mesh of one layer of a component as its [`ComponentSource`](super::ComponentSource)
/// builds it.
#[derive(Debug, Clone, PartialEq)]
pub struct ComponentMesh {
    /// ID of the Surface of the layer's Building Material, as [`SceneMesh::surface_id`].
    pub surface_id: Option<String>,
    pub geometry: MeshGeometry,
}

/// A display mesh in memory under the cache key of its component, with its Mesh Key.
#[derive(Clone)]
pub(super) struct KeptMesh {
    mesh_key: String,
    layer_index: u32,
    surface_id: Option<String>,
    geometry: Arc<MeshGeometry>,
}

impl KeptMesh {
    /// The meshes `built` of the component with the key `cache_key`, one per layer in their
    /// order, by an engine with the Geometrie-Version `geometry_version`. Geometry that `store`
    /// already holds is shared with it.
    pub(super) fn of_component(
        built: Vec<ComponentMesh>,
        cache_key: &str,
        geometry_version: u32,
        store: &MeshStore,
    ) -> Vec<Self> {
        built
            .into_iter()
            .zip(0..)
            .map(|(mesh, layer_index)| {
                let mesh_key = mesh_key(cache_key, layer_index, geometry_version);
                Self {
                    geometry: store.shared(&mesh_key, mesh.geometry),
                    mesh_key,
                    layer_index,
                    surface_id: mesh.surface_id,
                }
            })
            .collect()
    }

    /// The mesh as the scene names it for the component `entity_id`, with the marks that hold
    /// now; its geometry stays here.
    pub(super) fn as_shown(
        &self,
        entity_id: &str,
        wireframe: bool,
        locked: bool,
        ai_access: AiAccess,
    ) -> SceneMesh {
        SceneMesh {
            entity_id: entity_id.to_string(),
            mesh_key: self.mesh_key.clone(),
            layer_index: self.layer_index,
            surface_id: self.surface_id.clone(),
            wireframe,
            locked,
            ai_access,
            proposed: None,
        }
    }

    /// The Surfaces it names: that of its layer, then those of the groups of its geometry.
    pub(super) fn surface_ids(&self) -> impl Iterator<Item = &str> {
        let of_groups = self.geometry.groups.iter().map(|group| &group.surface_id);
        std::iter::once(&self.surface_id)
            .chain(of_groups)
            .filter_map(|surface_id| surface_id.as_deref())
    }
}

/// The Mesh Key of the layer `layer_index` of the component with the key `cache_key`, built by
/// an engine with the Geometrie-Version `geometry_version`: blake3 over the three, 128 bits as
/// hex. The two numbers have a fixed width, so no other three give the same bytes.
fn mesh_key(cache_key: &str, layer_index: u32, geometry_version: u32) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(cache_key.as_bytes());
    hasher.update(&layer_index.to_le_bytes());
    hasher.update(&geometry_version.to_le_bytes());
    key_text(&hasher.finalize())
}

/// The geometry of the meshes of a scene, by Mesh Key, and the triangles of its floor plans, by
/// Plan-Geometrie-Schlüssel.
#[derive(Clone, Default)]
pub(crate) struct SceneGeometry {
    meshes: HashMap<String, Arc<MeshGeometry>>,
    plans: HashMap<String, Arc<PlanGeometry>>,
}

impl SceneGeometry {
    /// The geometry of `meshes` and the triangles `plans`.
    pub(super) fn of(meshes: &[&KeptMesh], plans: Vec<(String, Arc<PlanGeometry>)>) -> Self {
        Self {
            meshes: meshes
                .iter()
                .map(|mesh| (mesh.mesh_key.clone(), Arc::clone(&mesh.geometry)))
                .collect(),
            plans: plans.into_iter().collect(),
        }
    }

    /// The geometry of `meshes` and the triangles `plans` name, each from the first of `scenes`
    /// that has it.
    pub(crate) fn from_scenes<'a>(
        meshes: impl IntoIterator<Item = &'a SceneMesh>,
        plans: impl IntoIterator<Item = &'a ScenePlanKey>,
        scenes: [&Self; 2],
    ) -> Self {
        fn first<T>(key: &str, maps: [&HashMap<String, Arc<T>>; 2]) -> Option<(String, Arc<T>)> {
            let found = maps.iter().find_map(|map| map.get(key))?;
            Some((key.to_string(), Arc::clone(found)))
        }
        Self {
            meshes: meshes
                .into_iter()
                .filter_map(|mesh| first(&mesh.mesh_key, scenes.map(|scene| &scene.meshes)))
                .collect(),
            plans: plans
                .into_iter()
                .filter_map(|plan| plan.geometry_key.as_deref())
                .filter_map(|key| first(key, scenes.map(|scene| &scene.plans)))
                .collect(),
        }
    }

    /// Whether it has every mesh and all triangles of `other`.
    fn has_all_of(&self, other: &Self) -> bool {
        other.meshes.keys().all(|key| self.meshes.contains_key(key))
            && other.plans.keys().all(|key| self.plans.contains_key(key))
    }
}

/// The geometry `keys` names, as [`MeshStore::meshes`] finds them.
#[derive(Debug, Default, PartialEq)]
pub struct FoundMeshes {
    /// Every mesh the store holds with its Mesh Key, each once, in the order of the keys.
    pub meshes: Vec<(String, Arc<MeshGeometry>)>,
    /// The triangles of the floor plan of every component the store holds with its
    /// Plan-Geometrie-Schlüssel (#662), like the meshes.
    pub plans: Vec<(String, Arc<PlanGeometry>)>,
    /// The keys it does not know, each once, in their order.
    pub missing: Vec<String>,
}

/// The Mesh-Store of an orchestrator; a clone is the same store.
#[derive(Clone, Default)]
pub struct MeshStore {
    held: Arc<Mutex<Held>>,
}

impl MeshStore {
    /// What `keys` name, Mesh Keys and Plan-Geometrie-Schlüssel in any order. An unknown key is
    /// no error: its state is older than those the store holds.
    pub fn meshes(&self, keys: &[String]) -> FoundMeshes {
        let held = self.held();
        let mut asked = HashSet::new();
        let mut found = FoundMeshes::default();
        for key in keys.iter().filter(|key| asked.insert(key.as_str())) {
            if let Some(geometry) = held.geometry(key) {
                found.meshes.push((key.clone(), Arc::clone(geometry)));
            } else if let Some(geometry) = held.plan_geometry(key) {
                found.plans.push((key.clone(), Arc::clone(geometry)));
            } else {
                found.missing.push(key.clone());
            }
        }
        found
    }

    /// A state of the open project goes out, its scenes with the meshes `geometry`.
    pub(crate) fn project_goes_out(&self, geometry: &Arc<SceneGeometry>) {
        self.held().project.goes_out(geometry);
    }

    /// The preview of the open AI Change Set goes out with the meshes `geometry`.
    pub(crate) fn preview_goes_out(&self, geometry: &Arc<SceneGeometry>) {
        self.held().preview.goes_out(geometry);
    }

    /// A scene of the state `key` goes out, which has the meshes `geometry`.
    pub(crate) fn state_goes_out(&self, key: &StateKey, geometry: &Arc<SceneGeometry>) {
        let mut held = self.held();
        let mut state = match held.states.iter().position(|(held, _)| held == key) {
            Some(index) => held.states.remove(index).1,
            None => LastTwo::default(),
        };
        match key {
            // A commit never changes, but each view hides other Layers of it: all it ever
            // showed stays, which is at most the whole commit.
            StateKey::Commit(_) | StateKey::MigratedCommit(_) => state.newest_grows(geometry),
            StateKey::Complete | StateKey::MergeCommon | StateKey::Merge(_) => {
                state.goes_out(geometry);
            }
        }
        if held.states.len() == HELD_STATES {
            held.states.remove(0);
        }
        held.states.push((key.clone(), state));
    }

    /// Forgets the meshes of everything beside the open project, before it is closed or another
    /// one becomes the open one.
    pub(crate) fn forget_other_states(&self) {
        let mut held = self.held();
        held.preview = LastTwo::default();
        held.states.clear();
    }

    /// Forgets every mesh, when the project is closed.
    pub(crate) fn clear(&self) {
        *self.held() = Held::default();
    }

    /// The geometry held under `mesh_key`, or else `built`, which has the same key and so is the
    /// same: a mesh several states have lies in memory once.
    fn shared(&self, mesh_key: &str, built: MeshGeometry) -> Arc<MeshGeometry> {
        let held = self.held().geometry(mesh_key).cloned();
        held.unwrap_or_else(|| Arc::new(built))
    }

    /// The triangles held under the Plan-Geometrie-Schlüssel `geometry_key`: those of a form some
    /// state has are not cut again for another.
    pub(super) fn plan_geometry(&self, geometry_key: &str) -> Option<Arc<PlanGeometry>> {
        self.held().plan_geometry(geometry_key).cloned()
    }

    /// What it holds; also after a panic while it was locked, since every step leaves it whole.
    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What a [`MeshStore`] holds.
#[derive(Default)]
struct Held {
    project: LastTwo,
    preview: LastTwo,
    /// The other states, the one drawn most recently last.
    states: Vec<(StateKey, LastTwo)>,
}

impl Held {
    fn geometry(&self, mesh_key: &str) -> Option<&Arc<MeshGeometry>> {
        self.scenes().find_map(|scene| scene.meshes.get(mesh_key))
    }

    fn plan_geometry(&self, geometry_key: &str) -> Option<&Arc<PlanGeometry>> {
        self.scenes()
            .find_map(|scene| scene.plans.get(geometry_key))
    }

    fn scenes(&self) -> impl Iterator<Item = &Arc<SceneGeometry>> {
        [&self.project, &self.preview]
            .into_iter()
            .chain(self.states.iter().rev().map(|(_, state)| state))
            .flat_map(|state| [&state.newest, &state.before])
    }
}

/// The meshes of the last two scenes that went out of one source.
#[derive(Default)]
struct LastTwo {
    newest: Arc<SceneGeometry>,
    before: Arc<SceneGeometry>,
}

impl LastTwo {
    /// `scene` goes out. With the same meshes and triangles as the newest one (a blocked change,
    /// another Pen Set, a Layer locked) it is no further state, so the one before stays; nor with
    /// more than those, as what was pending comes piece by piece and a merge Storey by Storey
    /// (#667): it takes the place of the newest one.
    fn goes_out(&mut self, scene: &Arc<SceneGeometry>) {
        let newest = std::mem::replace(&mut self.newest, Arc::clone(scene));
        if !Arc::ptr_eq(&newest, scene) && !scene.has_all_of(&newest) {
            self.before = newest;
        }
    }

    /// `scene` goes out, another part of the newest one: both stay together.
    fn newest_grows(&mut self, scene: &Arc<SceneGeometry>) {
        if scene.has_all_of(&self.newest) {
            self.newest = Arc::clone(scene);
        } else if !self.newest.has_all_of(scene) {
            let mut both = SceneGeometry::clone(&self.newest);
            both.meshes.extend(scene.meshes.clone());
            both.plans.extend(scene.plans.clone());
            self.newest = Arc::new(both);
        }
    }
}
