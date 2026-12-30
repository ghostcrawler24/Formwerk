//! The floor plans of the tab *Merge* (#368, ADR 0016): the scene of a Storey for the target,
//! the incoming branch and the result, each with the mark of every component against the
//! common state (green created, yellow updated, red dashed deleted, grey once an answer
//! confirmed it). The states come from the merge model of the Project Kernel
//! ([`MergeSession::preview`]) and are drawn as the scene of a state (#382, `state_scene.rs`),
//! marked against the common state: what a side deleted is drawn from the common state. Each
//! of the four states keeps its own display meshes in memory. The 3D view of a side (#379)
//! shows all Storeys of its state with the same marks, built from the same display meshes.

use project_kernel::{MergeItemKind, MergeSession, MergeSide, ProjectSnapshot};
use serde::{Deserialize, Serialize};

use crate::plan_pen_sets::PlanPenSets;
use crate::profile::Profiler;
use crate::renovation_filter::RenovationFilter;
use crate::scene::{ComponentSources, MeshStore};
use crate::state_scene::{KeptStates, SceneMark, StateKey, StateModel, StatePainter, StatePlan};
use crate::{
    AllStoreysScene, Orchestrator, OrchestratorError, SceneMesh, SceneOutline, ScenePlanKey,
    StoreyScene,
};

/// The floor plans of a Storey in the tab *Merge*.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MergeScenes {
    /// The current branch after the answers of step 1.
    pub target: MergeScene,
    /// The branch merged after the answers of step 2.
    pub incoming: MergeScene,
    /// The result, once both steps are done.
    pub result: Option<MergeScene>,
}

/// The floor plan of a Storey in one state of a merge.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MergeScene {
    /// The Storey as the state has it, without what it deleted.
    pub scene: StoreyScene,
    /// The display meshes of what the state deleted, as in the common state.
    pub deleted_meshes: Vec<SceneMesh>,
    /// The outlines in the floor plan of what the state deleted, as in the common state.
    pub deleted_outlines: Vec<SceneOutline>,
    /// The keys of its floor plan, as in the common state: the `geometryKey` of each names the
    /// triangles of its `deletedOutlines` (#662). Optional in TypeScript; the core always sends
    /// it.
    #[specta(optional)]
    pub deleted_plan_keys: Option<Vec<ScenePlanKey>>,
    /// Every component of the Storey that differs from the common state, by ID.
    pub marks: Vec<MergeMark>,
}

/// Which state of a merge a view shows (#379).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum MergeSceneSide {
    /// The current branch after the answers of step 1.
    Target,
    /// The branch merged after the answers of step 2.
    Incoming,
    /// The result, once both steps are done.
    Result,
}

/// The 3D view of one state of a merge (#379): all Storeys, marked like its floor plans.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MergeModelScene {
    /// All Storeys as the state has them, without what it deleted.
    pub scene: AllStoreysScene,
    /// The display meshes of what the state deleted, as in the common state.
    pub deleted_meshes: Vec<SceneMesh>,
    /// Every component that differs from the common state, by ID.
    pub marks: Vec<MergeMark>,
}

/// How a component of a [`MergeScene`] or [`MergeModelScene`] differs from the common state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MergeMark {
    pub entity_id: String,
    pub change: MergeMarkChange,
    /// Whether an answer kept or took the change; never in the result.
    pub confirmed: bool,
}

/// What a state did to a component since the common state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum MergeMarkChange {
    Created,
    Updated,
    Deleted,
}

impl Orchestrator {
    /// The floor plans of the Storey `storey_id` in the merge that runs: target and incoming
    /// branch after the answers so far, the result once both steps are done. Drawn with the
    /// Pen Set the project gives the floor plan, without Umbau-Filter.
    pub fn merge_scene(&mut self, storey_id: &str) -> Result<MergeScenes, OrchestratorError> {
        self.current_project()?;
        let session = self
            .merge
            .as_ref()
            .ok_or_else(|| error("Es läuft kein Merge."))?;
        let common = session.common_state();
        if !common
            .storeys()
            .iter()
            .any(|storey| storey.id() == storey_id)
        {
            return Err(error(&format!("Einen Storey „{storey_id}“ gibt es nicht.")));
        }
        let pen_sets = PlanPenSets::default();
        let painter = merge_painter(
            self.geometry_engine.as_ref(),
            &self.component_sources,
            &pen_sets,
            &self.mesh_store,
            &self.profiler,
        );
        let states = &mut self.kept_states;
        let storey = |states: &mut KeptStates, key, snapshot: &ProjectSnapshot| {
            painter
                .storey(states, key, snapshot, storey_id)
                .expect("every state of a merge has the Storeys of the target")
        };
        let common = storey(states, StateKey::MergeCommon, &common);
        let mut side = |side: MergeSide| {
            preview(session, side).map(|(snapshot, marks)| {
                let scene = storey(states, StateKey::Merge(side), &snapshot);
                MergeScene::from(StatePlan::marked(scene, &common, marks))
            })
        };
        Ok(MergeScenes {
            target: side(MergeSide::Target).expect("the target has a preview"),
            incoming: side(MergeSide::Incoming).expect("the incoming branch has a preview"),
            result: side(MergeSide::Result),
        })
    }

    /// The 3D view of the side `side` of the merge that runs (#379): all Storeys of its state
    /// after the answers so far, marked like its floor plans, what it deleted drawn from the
    /// common state; `None` for the result while a step is open.
    pub fn merge_model_scene(
        &mut self,
        side: MergeSceneSide,
    ) -> Result<Option<MergeModelScene>, OrchestratorError> {
        self.current_project()?;
        let session = self
            .merge
            .as_ref()
            .ok_or_else(|| error("Es läuft kein Merge."))?;
        let side = MergeSide::from(side);
        let Some((snapshot, marks)) = preview(session, side) else {
            return Ok(None);
        };
        let pen_sets = PlanPenSets::default();
        let painter = merge_painter(
            self.geometry_engine.as_ref(),
            &self.component_sources,
            &pen_sets,
            &self.mesh_store,
            &self.profiler,
        );
        let states = &mut self.kept_states;
        let common = painter.all_storeys(states, StateKey::MergeCommon, &session.common_state());
        let scene = painter.all_storeys(states, StateKey::Merge(side), &snapshot);
        Ok(Some(MergeModelScene::from(StateModel::marked(
            scene, &common, marks,
        ))))
    }
}

impl From<MergeSceneSide> for MergeSide {
    fn from(side: MergeSceneSide) -> Self {
        match side {
            MergeSceneSide::Target => MergeSide::Target,
            MergeSceneSide::Incoming => MergeSide::Incoming,
            MergeSceneSide::Result => MergeSide::Result,
        }
    }
}

/// The state `side` of `session` with its marks.
fn preview(session: &MergeSession, side: MergeSide) -> Option<(ProjectSnapshot, Vec<MergeMark>)> {
    let preview = session.preview(side)?;
    let marks = preview
        .marks()
        .iter()
        .map(|mark| MergeMark {
            entity_id: mark.entity_id().to_string(),
            change: match mark.change() {
                MergeItemKind::Created => MergeMarkChange::Created,
                // A mark compares a side with the common state, so it is never a Restore.
                MergeItemKind::Updated | MergeItemKind::Restore => MergeMarkChange::Updated,
                MergeItemKind::Deleted => MergeMarkChange::Deleted,
            },
            confirmed: mark.confirmed(),
        })
        .collect();
    Some((preview.snapshot().clone(), marks))
}

/// The painter of the scenes of a merge: with the Pen Set the project gives each floor plan
/// (`pen_sets` chose none), without Umbau-Filter.
fn merge_painter<'a>(
    engine: &'a dyn geometry::GeometryEngine,
    sources: &'a ComponentSources,
    pen_sets: &'a PlanPenSets,
    mesh_store: &'a MeshStore,
    profiler: &'a Profiler,
) -> StatePainter<'a> {
    StatePainter {
        engine,
        sources,
        pen_sets,
        renovation_filter: RenovationFilter::default(),
        view: None,
        mesh_store,
        profiler,
    }
}

impl SceneMark for MergeMark {
    fn entity_id(&self) -> &str {
        &self.entity_id
    }

    /// What the state deleted is drawn as the common state has it.
    fn drawn_from_base(&self) -> bool {
        self.change == MergeMarkChange::Deleted
    }
}

impl From<StateModel<MergeMark>> for MergeModelScene {
    fn from(model: StateModel<MergeMark>) -> Self {
        MergeModelScene {
            scene: model.scene,
            deleted_meshes: model.base_meshes,
            marks: model.marks,
        }
    }
}

impl From<StatePlan<MergeMark>> for MergeScene {
    fn from(plan: StatePlan<MergeMark>) -> Self {
        MergeScene {
            scene: plan.scene,
            deleted_meshes: plan.base_meshes,
            deleted_outlines: plan.base_outlines,
            deleted_plan_keys: Some(plan.base_plan_keys),
            marks: plan.marks,
        }
    }
}

fn error(message: &str) -> OrchestratorError {
    OrchestratorError::Merge {
        message: message.to_string(),
    }
}
