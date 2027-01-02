//! The Mesh-Store (#618): the geometry of the display meshes of every scene that went out,
//! under its Mesh Key, whichever mesh cache built it. It lies beside the orchestrator behind a
//! lock of its own, so whoever has a clone reads it without waiting for the backend thread.
//!
//! It holds what a view may still ask for: the meshes of the last two states of the open
//! project that went out, of the last two previews of the AI, and of the other states drawn last
//! (a commit of the Compare Mode or of a view on a branch, the states of a merge). They are kept
//! apart, so a view on a branch never pushes out a mesh of the open project. The geometry is
//! shared with the mesh caches, not copied.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use project_kernel::OpeningDetail;

use super::plan_cache::key_text;
use super::types::{SceneFaceGroup, SceneMesh, SceneMeshPart};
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
            parts: None,
        }
    }

    /// The promoted `details` of its component as [`SceneMesh::parts`], each with the ID of its
    /// `part` and locked for the AI if that is among `locked_for_ai`. A detail without a group in
    /// the mesh, e.g. the glazing of an empty window, is left out; `None` without any.
    pub(super) fn parts(
        &self,
        details: &[(&'static OpeningDetail, &str)],
        locked_for_ai: &BTreeSet<String>,
    ) -> Option<Vec<SceneMeshPart>> {
        let parts: Vec<SceneMeshPart> = details
            .iter()
            .map(|(detail, id)| {
                let mut groups: Vec<String> = Vec::new();
                for SceneFaceGroup { name, .. } in &self.geometry.groups {
                    if detail.mesh_groups().contains(&name.as_str()) && !groups.contains(name) {
                        groups.push(name.clone());
                    }
                }
                SceneMeshPart {
                    entity_id: id.to_string(),
                    groups,
                    ai_access: AiAccess::locked_if(locked_for_ai.contains(*id)),
                    proposed: None,
                }
            })
            .filter(|part| !part.groups.is_empty())
            .collect();
        (!parts.is_empty()).then_some(parts)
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

/// The geometry of the meshes of a scene, by Mesh Key.
#[derive(Default)]
pub(crate) struct SceneGeometry(HashMap<String, Arc<MeshGeometry>>);

impl SceneGeometry {
    /// The geometry of `meshes`.
    pub(super) fn of(meshes: &[&KeptMesh]) -> Self {
        Self(
            meshes
                .iter()
                .map(|mesh| (mesh.mesh_key.clone(), Arc::clone(&mesh.geometry)))
                .collect(),
        )
    }

    /// The geometry of `meshes`, each from the first of `scenes` that has it.
    pub(crate) fn from_scenes<'a>(
        meshes: impl IntoIterator<Item = &'a SceneMesh>,
        scenes: [&Self; 2],
    ) -> Self {
        Self(
            meshes
                .into_iter()
                .filter_map(|mesh| {
                    let geometry = scenes
                        .iter()
                        .find_map(|scene| scene.0.get(&mesh.mesh_key))?;
                    Some((mesh.mesh_key.clone(), Arc::clone(geometry)))
                })
                .collect(),
        )
    }

    /// Whether it has every mesh of `other`.
    fn has_all_of(&self, other: &Self) -> bool {
        other.0.keys().all(|key| self.0.contains_key(key))
    }
}

/// The meshes `keys` names, as [`MeshStore::meshes`] finds them.
#[derive(Debug, Default, PartialEq)]
pub struct FoundMeshes {
    /// Every mesh the store holds with its Mesh Key, each once, in the order of the keys.
    pub meshes: Vec<(String, Arc<MeshGeometry>)>,
    /// The Mesh Keys it does not know, each once, in their order.
    pub missing: Vec<String>,
}

/// The Mesh-Store of an orchestrator; a clone is the same store.
#[derive(Clone, Default)]
pub struct MeshStore {
    held: Arc<Mutex<Held>>,
}

impl MeshStore {
    /// The geometry of the meshes `keys`. An unknown key is no error: its state is older than
    /// those the store holds.
    pub fn meshes(&self, keys: &[String]) -> FoundMeshes {
        let held = self.held();
        let mut asked = HashSet::new();
        let mut found = FoundMeshes::default();
        for key in keys.iter().filter(|key| asked.insert(key.as_str())) {
            match held.geometry(key) {
                Some(geometry) => found.meshes.push((key.clone(), Arc::clone(geometry))),
                None => found.missing.push(key.clone()),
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
            StateKey::MergeCommon | StateKey::Merge(_) => state.goes_out(geometry),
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
        [&self.project, &self.preview]
            .into_iter()
            .chain(self.states.iter().rev().map(|(_, state)| state))
            .flat_map(|state| [&state.newest, &state.before])
            .find_map(|scene| scene.0.get(mesh_key))
    }
}

/// The meshes of the last two scenes that went out of one source.
#[derive(Default)]
struct LastTwo {
    newest: Arc<SceneGeometry>,
    before: Arc<SceneGeometry>,
}

impl LastTwo {
    /// `scene` goes out. With the same meshes as the newest one (a blocked change, another Pen
    /// Set, a Layer locked) it is no further state, so the one before stays.
    fn goes_out(&mut self, scene: &Arc<SceneGeometry>) {
        let same = Arc::ptr_eq(&self.newest, scene)
            || (self.newest.0.len() == scene.0.len() && self.newest.has_all_of(scene));
        if !same {
            self.before = std::mem::replace(&mut self.newest, Arc::clone(scene));
        }
    }

    /// `scene` goes out, another part of the newest one: both stay together.
    fn newest_grows(&mut self, scene: &Arc<SceneGeometry>) {
        if scene.has_all_of(&self.newest) {
            self.newest = Arc::clone(scene);
        } else if !self.newest.has_all_of(scene) {
            let both = [&self.newest, scene]
                .into_iter()
                .flat_map(|scene| &scene.0)
                .map(|(key, geometry)| (key.clone(), Arc::clone(geometry)))
                .collect();
            self.newest = Arc::new(SceneGeometry(both));
        }
    }
}
