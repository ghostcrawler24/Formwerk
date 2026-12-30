//! The scene of a state (#382, „Szene eines Stands“): the floor plan of a Storey and the 3D
//! view of a state of the project other than the open one, without a checkout, e.g. a commit
//! (`working_changes.rs`) or a side of the merge (`merge_scene.rs`). Each state keeps
//! its own display meshes in memory under a [`StateKey`], a commit also its state, a few
//! states at a time ([`KeptStates`]). A scene can be marked against the scene of a base
//! state, one mark per component ([`SceneMark`]): what a mark draws from the base, e.g. what
//! the state deleted, comes with the geometry the base has.

use std::sync::Arc;

use geometry::GeometryEngine;
use project_kernel::{DerivedModel, MergeSide, ProjectSnapshot};

use crate::plan_pen_sets::PlanPenSets;
use crate::profile::Profiler;
use crate::progress::Progress;
use crate::renovation_filter::RenovationFilter;
use crate::scene::{ComponentSources, MeshCache, MeshStore, ProjectScenes};
use crate::{
    AllStoreysScene, Orchestrator, OrchestratorError, SceneMesh, SceneOutline, StoreyScene,
};

/// How many states stay in memory; the one drawn longest ago is forgotten first.
const KEPT_STATES: usize = 8;

/// A state [`KeptStates`] holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StateKey {
    /// The state of a commit, by its ID; it never changes.
    Commit(String),
    /// The state of a commit from before the migration of the old Freeforms, with the IDs the
    /// state compared with it knows them by (`compare.rs`, #553).
    MigratedCommit(String),
    /// The common state of the merge that runs.
    MergeCommon,
    /// A side of the merge that runs, after the answers so far.
    Merge(MergeSide),
}

/// The states drawn last: the display meshes of each, and the state of a commit, which never
/// changes, so it is made and derived once.
#[derive(Default)]
pub(crate) struct KeptStates {
    /// The state drawn most recently last.
    states: Vec<KeptState>,
}

struct KeptState {
    key: StateKey,
    meshes: MeshCache,
    /// The state of a commit, once loaded; the other states come from the caller.
    snapshot: Option<Arc<ProjectSnapshot>>,
    /// The derived model of the state of a commit, once drawn; the other states change under
    /// their key.
    derived: Option<Arc<DerivedModel>>,
}

impl KeptStates {
    /// The state `key`, from now on the one drawn most recently.
    fn of(&mut self, key: StateKey) -> &mut KeptState {
        let state = match self.states.iter().position(|kept| kept.key == key) {
            Some(index) => self.states.remove(index),
            None => KeptState {
                key,
                meshes: MeshCache::default(),
                snapshot: None,
                derived: None,
            },
        };
        if self.states.len() == KEPT_STATES {
            self.states.remove(0);
        }
        self.states.push(state);
        self.states.last_mut().expect("just pushed")
    }

    /// The state of the commit `commit_id`, if it is kept.
    pub(crate) fn commit(&self, commit_id: &str) -> Option<Arc<ProjectSnapshot>> {
        self.states
            .iter()
            .find(|kept| matches!(&kept.key, StateKey::Commit(id) if id == commit_id))
            .and_then(|kept| kept.snapshot.clone())
    }

    /// Forgets every state, e.g. when the project is closed.
    pub(crate) fn clear(&mut self) {
        self.states.clear();
    }
}

/// How the scenes of a state, also of the open project, are drawn: by `engine`, with the
/// components of `sources`, each floor plan with the Pen Set `pen_sets` give it, without what
/// `renovation_filter` hides and what is on a hidden Layer: of the state itself, or with `view`
/// of the state a view shows, e.g. for the base of the Compare Mode (#386).
pub(crate) struct StatePainter<'a> {
    pub(crate) engine: &'a dyn GeometryEngine,
    pub(crate) sources: &'a ComponentSources,
    pub(crate) pen_sets: &'a PlanPenSets,
    pub(crate) renovation_filter: RenovationFilter,
    pub(crate) view: Option<&'a ProjectSnapshot>,
    /// Where the meshes of the scenes that go out are kept for the views (#618).
    pub(crate) mesh_store: &'a MeshStore,
    /// Measures what it draws (`profile.rs`).
    pub(crate) profiler: &'a Profiler,
}

impl StatePainter<'_> {
    /// The scenes of the state `snapshot`, its display meshes from `states` under `key`, from
    /// now on in the Mesh-Store.
    fn scenes(
        &self,
        states: &mut KeptStates,
        key: StateKey,
        snapshot: &ProjectSnapshot,
    ) -> ProjectScenes {
        let of_commit = matches!(key, StateKey::Commit(_) | StateKey::MigratedCommit(_));
        let state = states.of(key.clone());
        let derived = match &state.derived {
            Some(derived) => Arc::clone(derived),
            None => self.profiler.derived(snapshot, None),
        };
        if of_commit {
            state.derived = Some(Arc::clone(&derived));
        }
        let scenes = state
            .meshes
            .scenes(self, snapshot, &derived, Progress::none());
        self.mesh_store.state_goes_out(&key, &scenes.geometry);
        scenes
    }

    /// The floor plan of the Storey `storey_id` in the state `snapshot`, its display meshes
    /// from `states` under `key`; `None` if the state has no such Storey.
    pub(crate) fn storey(
        &self,
        states: &mut KeptStates,
        key: StateKey,
        snapshot: &ProjectSnapshot,
        storey_id: &str,
    ) -> Option<StoreyScene> {
        self.scenes(states, key, snapshot)
            .per_storey
            .into_iter()
            .find(|scene| scene.storey_id == storey_id)
    }

    /// The 3D view of the state `snapshot`: all its Storeys, its display meshes from `states`
    /// under `key`.
    pub(crate) fn all_storeys(
        &self,
        states: &mut KeptStates,
        key: StateKey,
        snapshot: &ProjectSnapshot,
    ) -> AllStoreysScene {
        self.scenes(states, key, snapshot).all_storeys
    }
}

/// The mark of a component in the scene of a state against a base state, e.g. how a side of
/// a merge differs from the common state.
pub(crate) trait SceneMark {
    /// ID of the component.
    fn entity_id(&self) -> &str;
    /// Whether the scene draws the component as the base has it, e.g. because the state
    /// deleted it.
    fn drawn_from_base(&self) -> bool;
}

/// The floor plan of a Storey in a state, marked against the floor plan of a base state.
pub(crate) struct StatePlan<M> {
    /// The Storey as the state has it.
    pub(crate) scene: StoreyScene,
    /// The display meshes of the components marked to come from the base, as the base has them.
    pub(crate) base_meshes: Vec<SceneMesh>,
    /// Their outlines in the floor plan, as the base has them.
    pub(crate) base_outlines: Vec<SceneOutline>,
    /// The marks of the components on the Storey in either state.
    pub(crate) marks: Vec<M>,
}

impl<M: SceneMark> StatePlan<M> {
    /// The floor plan `scene` with the `marks` of the components on it or on `base`, the
    /// floor plan of the same Storey in the base state.
    pub(crate) fn marked(scene: StoreyScene, base: &StoreyScene, marks: Vec<M>) -> Self {
        let on_storey = |id: &str| {
            shows(&scene.meshes, id)
                || scene.walls.iter().any(|wall| wall.entity_id == id)
                || shows(&base.meshes, id)
                || base.walls.iter().any(|wall| wall.entity_id == id)
        };
        let marks: Vec<M> = marks
            .into_iter()
            .filter(|mark| on_storey(mark.entity_id()))
            .collect();
        let drawn_from_base = |id: &str| {
            marks
                .iter()
                .any(|mark| mark.entity_id() == id && mark.drawn_from_base())
        };
        let base_meshes = meshes_from_base(&base.meshes, drawn_from_base);
        StatePlan {
            // The floor plan knows a promoted detail only as its opening.
            base_outlines: base
                .outlines
                .iter()
                .filter(|outline| {
                    drawn_from_base(&outline.entity_id)
                        || base_meshes
                            .iter()
                            .any(|mesh| mesh.entity_id == outline.entity_id)
                })
                .cloned()
                .collect(),
            base_meshes,
            scene,
            marks,
        }
    }
}

/// The 3D view of a state, marked against the 3D view of a base state.
pub(crate) struct StateModel<M> {
    /// All Storeys as the state has them.
    pub(crate) scene: AllStoreysScene,
    /// The display meshes of the components marked to come from the base, as the base has them.
    pub(crate) base_meshes: Vec<SceneMesh>,
    /// The marks of the components shown in either state.
    pub(crate) marks: Vec<M>,
}

impl<M: SceneMark> StateModel<M> {
    /// The 3D view `scene` with the `marks` of the components shown in it or in `base`, the
    /// 3D view of the base state.
    pub(crate) fn marked(scene: AllStoreysScene, base: &AllStoreysScene, marks: Vec<M>) -> Self {
        let shown = |id: &str| shows(&scene.meshes, id) || shows(&base.meshes, id);
        let marks: Vec<M> = marks
            .into_iter()
            .filter(|mark| shown(mark.entity_id()))
            .collect();
        let drawn_from_base = |id: &str| {
            marks
                .iter()
                .any(|mark| mark.entity_id() == id && mark.drawn_from_base())
        };
        StateModel {
            base_meshes: meshes_from_base(&base.meshes, drawn_from_base),
            scene,
            marks,
        }
    }
}

/// Whether one of `meshes` shows the component `id`, also as a promoted detail (#646).
fn shows(meshes: &[SceneMesh], id: &str) -> bool {
    meshes
        .iter()
        .any(|mesh| mesh.components().any(|component| component == id))
}

/// Those of `meshes`, the base's, that show a component `drawn_from_base`: an opening also for a
/// promoted detail in it.
fn meshes_from_base(
    meshes: &[SceneMesh],
    drawn_from_base: impl Fn(&str) -> bool,
) -> Vec<SceneMesh> {
    meshes
        .iter()
        .filter(|mesh| mesh.components().any(&drawn_from_base))
        .cloned()
        .collect()
}

impl Orchestrator {
    /// The floor plan of the Storey `storey_id` in the commit `commit_id` of the open project,
    /// from its state in memory, without a checkout: the project folder and the
    /// open project stay as they are. Drawn like the floor plans of the open project, with the
    /// Pen Set chosen for the Storey and the Umbau-Filter of the session; `None` if its state
    /// has no such Storey.
    pub(crate) fn commit_storey(
        &mut self,
        commit_id: &str,
        storey_id: &str,
    ) -> Result<Option<StoreyScene>, OrchestratorError> {
        let snapshot = self.commit_snapshot(commit_id)?;
        let (painter, states) = self.session_painter();
        Ok(painter.storey(
            states,
            StateKey::Commit(commit_id.to_string()),
            &snapshot,
            storey_id,
        ))
    }

    /// The 3D view of the commit `commit_id` of the open project: all Storeys of its state, as
    /// [`Orchestrator::commit_storey`] draws them.
    pub(crate) fn commit_model_scene(
        &mut self,
        commit_id: &str,
    ) -> Result<AllStoreysScene, OrchestratorError> {
        let snapshot = self.commit_snapshot(commit_id)?;
        let (painter, states) = self.session_painter();
        Ok(painter.all_storeys(states, StateKey::Commit(commit_id.to_string()), &snapshot))
    }

    /// The state of the commit `commit_id` of the open project: kept in memory, also as the last
    /// commit the Working Changes compare with (`working_changes.rs`), or made from the open
    /// one and the records of the commit that differ; kept from now on.
    pub(crate) fn commit_snapshot(
        &mut self,
        commit_id: &str,
    ) -> Result<Arc<ProjectSnapshot>, OrchestratorError> {
        let open = &self.current_project()?.snapshot;
        if let Some(snapshot) = self.kept_states.commit(commit_id) {
            return Ok(snapshot);
        }
        let snapshot = match self.kept_last_commit(commit_id) {
            Some(snapshot) => snapshot,
            None => Arc::new(self.commit_state_like(open.root(), commit_id, open)?),
        };
        self.kept_states
            .of(StateKey::Commit(commit_id.to_string()))
            .snapshot = Some(Arc::clone(&snapshot));
        Ok(snapshot)
    }

    /// The painter that draws like the floor plans of the open project, with the Pen Sets
    /// chosen and the Umbau-Filter of the session, and the states kept.
    pub(crate) fn session_painter(&mut self) -> (StatePainter<'_>, &mut KeptStates) {
        let painter = StatePainter {
            engine: self.geometry_engine.as_ref(),
            sources: &self.component_sources,
            pen_sets: &self.plan_pen_sets,
            renovation_filter: self.renovation_filter,
            view: None,
            mesh_store: &self.mesh_store,
            profiler: &self.profiler,
        };
        (painter, &mut self.kept_states)
    }

    /// The painter of the base a view compares with (#386): as [`Orchestrator::session_painter`],
    /// and what the base has on a Layer the view hides is hidden too; `view` is the state the
    /// view shows, `None` the open project. So the Layers, the Umbau-Filter and the Pen Set of
    /// the view hold for what it draws of the base.
    pub(crate) fn base_painter<'a>(
        &'a mut self,
        view: Option<&'a ProjectSnapshot>,
    ) -> (StatePainter<'a>, &'a mut KeptStates) {
        let painter = StatePainter {
            engine: self.geometry_engine.as_ref(),
            sources: &self.component_sources,
            pen_sets: &self.plan_pen_sets,
            renovation_filter: self.renovation_filter,
            view: view.or_else(|| self.open_project.as_ref().map(|open| &open.snapshot)),
            mesh_store: &self.mesh_store,
            profiler: &self.profiler,
        };
        (painter, &mut self.kept_states)
    }
}
