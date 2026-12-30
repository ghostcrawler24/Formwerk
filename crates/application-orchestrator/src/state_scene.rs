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
use crate::scene::{ComponentSources, MeshCache, ProjectScenes, RenovationDisplay, RuleDisplay};
use crate::{
    AllStoreysScene, OpenProject, Orchestrator, OrchestratorError, ProjectState, SceneMesh,
    SceneOutline, StoreyScene,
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
/// `renovation` (Umbau-Filter) hides, drawn as it and then `rules` say, and what is on a hidden
/// Layer: of the
/// state itself, or with `view` of the state a view shows, e.g. for the base of the Compare
/// Mode (#386).
pub(crate) struct StatePainter<'a> {
    pub(crate) engine: &'a dyn GeometryEngine,
    pub(crate) sources: &'a ComponentSources,
    pub(crate) pen_sets: &'a PlanPenSets,
    pub(crate) renovation: RenovationDisplay,
    /// The Override-Regeln (#590).
    pub(crate) rules: RuleDisplay,
    /// What the Modellansichtsoptionen set (#588).
    pub(crate) options: project_kernel::ModelViewSettings,
    pub(crate) view: Option<&'a ProjectSnapshot>,
    /// Measures what it draws (`profile.rs`).
    pub(crate) profiler: &'a Profiler,
}

impl StatePainter<'_> {
    /// The scenes of the state `snapshot`, its display meshes from `states` under `key`.
    fn scenes(
        &self,
        states: &mut KeptStates,
        key: StateKey,
        snapshot: &ProjectSnapshot,
    ) -> ProjectScenes {
        let of_commit = matches!(key, StateKey::Commit(_) | StateKey::MigratedCommit(_));
        let state = states.of(key);
        let derived = match &state.derived {
            Some(derived) => Arc::clone(derived),
            None => self.profiler.derived(snapshot),
        };
        if of_commit {
            state.derived = Some(Arc::clone(&derived));
        }
        state
            .meshes
            .scenes(self, snapshot, &derived, Progress::none())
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
            scene.meshes.iter().any(|mesh| mesh.entity_id == id)
                || scene.walls.iter().any(|wall| wall.entity_id == id)
                || base.meshes.iter().any(|mesh| mesh.entity_id == id)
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
        StatePlan {
            base_meshes: base
                .meshes
                .iter()
                .filter(|mesh| drawn_from_base(&mesh.entity_id))
                .cloned()
                .collect(),
            base_outlines: base
                .outlines
                .iter()
                .filter(|outline| drawn_from_base(&outline.entity_id))
                .cloned()
                .collect(),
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
        let shown = |id: &str| {
            scene.meshes.iter().any(|mesh| mesh.entity_id == id)
                || base.meshes.iter().any(|mesh| mesh.entity_id == id)
        };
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
            base_meshes: base
                .meshes
                .iter()
                .filter(|mesh| drawn_from_base(&mesh.entity_id))
                .cloned()
                .collect(),
            scene,
            marks,
        }
    }
}

impl Orchestrator {
    /// The state of the open project with its scenes drawn anew, after another choice for the
    /// session of what they are drawn with: the Pen Set, the Umbau-Filter, the
    /// Modellansichtsoptionen or the Override-Regeln. Nothing is written.
    pub(crate) fn redraw(&mut self) -> Result<ProjectState, OrchestratorError> {
        let mut project = self
            .open_project
            .take()
            .ok_or(OrchestratorError::NoOpenProject)?;
        project.scenes = self.drawn(&project);
        self.open_project = Some(project);
        self.project_state()
    }

    /// The scenes of `project` drawn with what the session chose.
    pub(crate) fn drawn(&mut self, project: &OpenProject) -> ProjectScenes {
        let snapshot = &project.snapshot;
        self.mesh_cache.scenes(
            &StatePainter {
                engine: self.geometry_engine.as_ref(),
                sources: &self.component_sources,
                pen_sets: &self.plan_pen_sets,
                renovation: RenovationDisplay::of(snapshot, self.renovation_filter.as_deref()),
                rules: RuleDisplay::of(snapshot, &self.override_rules, &project.id_aliases),
                options: project_kernel::model_view_settings(
                    snapshot,
                    self.model_view_options.as_deref(),
                ),
                view: None,
                profiler: &self.profiler,
            },
            snapshot,
            &project.derived,
            Progress::none(),
        )
    }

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
        let renovation = self.renovation_display();
        let rules = self.rule_display();
        let options = self.model_view_settings();
        let painter = StatePainter {
            engine: self.geometry_engine.as_ref(),
            sources: &self.component_sources,
            pen_sets: &self.plan_pen_sets,
            renovation,
            rules,
            options,
            view: None,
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
        let renovation = self.renovation_display();
        let rules = self.rule_display();
        let options = self.model_view_settings();
        let painter = StatePainter {
            engine: self.geometry_engine.as_ref(),
            sources: &self.component_sources,
            pen_sets: &self.plan_pen_sets,
            renovation,
            rules,
            options,
            view: view.or_else(|| self.open_project.as_ref().map(|open| &open.snapshot)),
            profiler: &self.profiler,
        };
        (painter, &mut self.kept_states)
    }
}
