//! The floor plans of the tab *Merge* (#368, ADR 0016): the scene of a Storey for the target,
//! the incoming branch and the result, each with the mark of every component against the
//! common state (green created, yellow updated, red dashed deleted, grey once an answer
//! confirmed it). The states come from the merge model of the Project Kernel
//! ([`MergeSession::preview`]); what a side deleted is drawn from the common state. Each of
//! the four states keeps its own display meshes in memory: one [`MeshCache`] forgets every
//! component its last state did not have. The 3D view of a side (#379) shows all Storeys of
//! its state with the same marks, built from the same display meshes.

use project_kernel::{MergeItemKind, MergeSession, MergeSide, ProjectSnapshot};
use serde::{Deserialize, Serialize};

use crate::plan_pen_sets::PlanPenSets;
use crate::renovation_filter::RenovationFilter;
use crate::scene::{ComponentSources, MeshCache, ProjectScenes};
use crate::{
    AllStoreysScene, Orchestrator, OrchestratorError, SceneMesh, SceneOutline, StoreyScene,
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

/// The display meshes of the floor plans of a merge, one cache per state.
#[derive(Default)]
pub(crate) struct MergeMeshes {
    common: MeshCache,
    target: MeshCache,
    incoming: MeshCache,
    result: MeshCache,
}

impl MergeMeshes {
    /// The cache of the state `side`.
    fn side(&mut self, side: MergeSide) -> &mut MeshCache {
        match side {
            MergeSide::Target => &mut self.target,
            MergeSide::Incoming => &mut self.incoming,
            MergeSide::Result => &mut self.result,
        }
    }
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
        let builder = SceneBuilder {
            engine: self.geometry_engine.as_ref(),
            sources: &self.component_sources,
        };
        let meshes = &mut self.merge_meshes;
        let common = builder.scene(&mut meshes.common, &common, storey_id);
        let mut side = |side: MergeSide| {
            preview(session, side).map(|(snapshot, marks)| {
                builder.side(meshes.side(side), &snapshot, &common, storey_id, marks)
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
        let builder = SceneBuilder {
            engine: self.geometry_engine.as_ref(),
            sources: &self.component_sources,
        };
        let meshes = &mut self.merge_meshes;
        let common = builder
            .scenes(&mut meshes.common, &session.common_state())
            .all_storeys;
        let scene = builder.scenes(meshes.side(side), &snapshot).all_storeys;
        let shown = |id: &str| {
            scene.meshes.iter().any(|mesh| mesh.entity_id == id)
                || common.meshes.iter().any(|mesh| mesh.entity_id == id)
        };
        let marks: Vec<MergeMark> = marks
            .into_iter()
            .filter(|mark| shown(&mark.entity_id))
            .collect();
        let deleted = |id: &str| {
            marks
                .iter()
                .any(|mark| mark.entity_id == id && mark.change == MergeMarkChange::Deleted)
        };
        Ok(Some(MergeModelScene {
            deleted_meshes: common
                .meshes
                .iter()
                .filter(|mesh| deleted(&mesh.entity_id))
                .cloned()
                .collect(),
            scene,
            marks,
        }))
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

struct SceneBuilder<'a> {
    engine: &'a dyn geometry::GeometryEngine,
    sources: &'a ComponentSources,
}

impl SceneBuilder<'_> {
    /// The scenes of `snapshot`, its display meshes from `cache`.
    fn scenes(&self, cache: &mut MeshCache, snapshot: &ProjectSnapshot) -> ProjectScenes {
        cache.scenes(
            self.engine,
            snapshot,
            &PlanPenSets::default(),
            RenovationFilter::default(),
            self.sources,
        )
    }

    /// The scene of the Storey `storey_id` in `snapshot`, its display meshes from `cache`.
    fn scene(
        &self,
        cache: &mut MeshCache,
        snapshot: &ProjectSnapshot,
        storey_id: &str,
    ) -> StoreyScene {
        self.scenes(cache, snapshot)
            .per_storey
            .into_iter()
            .find(|scene| scene.storey_id == storey_id)
            .expect("every state of a merge has the Storeys of the target")
    }

    /// The floor plan of the Storey `storey_id` in `snapshot` with the `marks` of the
    /// components on it; what it deleted from the scene `common` of the common state.
    fn side(
        &self,
        cache: &mut MeshCache,
        snapshot: &ProjectSnapshot,
        common: &StoreyScene,
        storey_id: &str,
        marks: Vec<MergeMark>,
    ) -> MergeScene {
        let scene = self.scene(cache, snapshot, storey_id);
        let on_storey = |id: &str| {
            scene.meshes.iter().any(|mesh| mesh.entity_id == id)
                || scene.walls.iter().any(|wall| wall.entity_id == id)
                || common.meshes.iter().any(|mesh| mesh.entity_id == id)
                || common.walls.iter().any(|wall| wall.entity_id == id)
        };
        let marks: Vec<MergeMark> = marks
            .into_iter()
            .filter(|mark| on_storey(&mark.entity_id))
            .collect();
        let deleted = |id: &str| {
            marks
                .iter()
                .any(|mark| mark.entity_id == id && mark.change == MergeMarkChange::Deleted)
        };
        MergeScene {
            deleted_meshes: common
                .meshes
                .iter()
                .filter(|mesh| deleted(&mesh.entity_id))
                .cloned()
                .collect(),
            deleted_outlines: common
                .outlines
                .iter()
                .filter(|outline| deleted(&outline.entity_id))
                .cloned()
                .collect(),
            scene,
            marks,
        }
    }
}

fn error(message: &str) -> OrchestratorError {
    OrchestratorError::Merge {
        message: message.to_string(),
    }
}
