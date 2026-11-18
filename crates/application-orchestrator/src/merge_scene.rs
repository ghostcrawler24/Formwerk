//! The floor plans of the tab *Merge* (#368, ADR 0016): the scene of a Storey for the target,
//! the incoming branch and the result, each with the mark of every component against the
//! common state (green created, yellow updated, red dashed deleted, grey once an answer
//! confirmed it). The states come from the merge model of the Project Kernel
//! ([`MergeSession::preview`]); what a side deleted is drawn from the common state. Each of
//! the four states keeps its own display meshes in memory: one [`MeshCache`] forgets every
//! component its last state did not have.

use project_kernel::{MergeItemKind, MergeSession, MergeSide, ProjectSnapshot};
use serde::Serialize;

use crate::plan_pen_sets::PlanPenSets;
use crate::renovation_filter::RenovationFilter;
use crate::scene::{ComponentSources, MeshCache};
use crate::{Orchestrator, OrchestratorError, SceneMesh, SceneOutline, StoreyScene};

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

/// How a component of a [`MergeScene`] differs from the common state.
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
            storey_id,
        };
        let meshes = &mut self.merge_meshes;
        let common = builder.scene(&mut meshes.common, &common);
        let side = |cache: &mut MeshCache, side: MergeSide| {
            preview(session, side).map(|(snapshot, marks)| {
                builder.side(cache, &snapshot, &common, marks.into_iter().collect())
            })
        };
        Ok(MergeScenes {
            target: side(&mut meshes.target, MergeSide::Target).expect("the target has a preview"),
            incoming: side(&mut meshes.incoming, MergeSide::Incoming)
                .expect("the incoming branch has a preview"),
            result: side(&mut meshes.result, MergeSide::Result),
        })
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
    storey_id: &'a str,
}

impl SceneBuilder<'_> {
    /// The scene of the Storey in `snapshot`, its display meshes from `cache`.
    fn scene(&self, cache: &mut MeshCache, snapshot: &ProjectSnapshot) -> StoreyScene {
        cache
            .scenes(
                self.engine,
                snapshot,
                &PlanPenSets::default(),
                RenovationFilter::default(),
                self.sources,
            )
            .per_storey
            .into_iter()
            .find(|scene| scene.storey_id == self.storey_id)
            .expect("every state of a merge has the Storeys of the target")
    }

    /// The floor plan of `snapshot` with the `marks` of the components on the Storey; what it
    /// deleted from the scene `common` of the common state.
    fn side(
        &self,
        cache: &mut MeshCache,
        snapshot: &ProjectSnapshot,
        common: &StoreyScene,
        marks: Vec<MergeMark>,
    ) -> MergeScene {
        let scene = self.scene(cache, snapshot);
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
