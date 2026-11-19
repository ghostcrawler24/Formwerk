//! The Compare Mode of a floor plan (#386): the open project compared with the last commit of
//! the current branch, its Working Changes. The comparison is the Change Summary per component
//! and parameter of the Project Kernel (#354), as in the Working Changes, and the mark of every
//! component on the Storey from it: added, deleted or changed. What the open project deleted
//! and the old state of what it changed are drawn from the commit, the scene of a state
//! (#382, `state_scene.rs`) drawn like the floor plans of the open project, with the Pen Set
//! chosen and the Umbau-Filter of the session; what is hidden there is hidden in the commit too.
//! The 3D view (#390) marks the same way over all Storeys.

use std::sync::Arc;

use project_kernel::{EntityKind, ProjectSnapshot, summarize_project_change};
use serde::Serialize;

use crate::model_commit::version_control_error;
use crate::state_scene::{SceneMark, StateKey, StateModel, StatePlan};
use crate::{
    AllStoreysScene, Orchestrator, OrchestratorError, SceneMesh, SceneOutline, StoreyScene,
    WorkingChange,
};

/// The comparison of the floor plan of a Storey with the last commit.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CompareScene {
    /// ID of the commit compared with, the last of the current branch; `null` before the
    /// first, when the project is compared with an empty one.
    pub base_commit_id: Option<String>,
    /// The Change Summary from the commit to the open project, as in the Working Changes
    /// (updated, then created, then deleted), of every Storey.
    pub changes: Vec<WorkingChange>,
    /// The display meshes of what was deleted and of what was changed, as in the commit.
    pub base_meshes: Vec<SceneMesh>,
    /// Their outlines in the floor plan, as in the commit.
    pub base_outlines: Vec<SceneOutline>,
    /// Every component of the Storey that differs from the commit, by ID, in the order of
    /// `changes`, the subblocks deleted with a host after it; the others are unchanged.
    pub marks: Vec<CompareMark>,
}

/// How a component of a [`CompareScene`] differs from the commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CompareMark {
    pub entity_id: String,
    pub change: CompareMarkChange,
}

/// What the open project did to a component since the commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum CompareMarkChange {
    Added,
    /// Drawn as the commit has it.
    Deleted,
    /// Drawn as the open project has it, and as the commit has it.
    Changed,
}

/// The 3D view of the Compare Mode (#390): the open project compared with the last commit of
/// the current branch, all Storeys, marked like the floor plans.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CompareModelScene {
    /// ID of the commit compared with, the last of the current branch; `null` before the
    /// first, when the project is compared with an empty one.
    pub base_commit_id: Option<String>,
    /// The Change Summary from the commit to the open project, as in [`CompareScene`].
    pub changes: Vec<WorkingChange>,
    /// The display meshes of what was deleted and of what was changed, as in the commit.
    pub base_meshes: Vec<SceneMesh>,
    /// Every component shown in either state that differs from the commit, by ID, in the
    /// order of `changes`, the subblocks deleted with a host after it.
    pub marks: Vec<CompareMark>,
}

/// What the open project differs in from the last commit of the current branch.
struct Compared {
    base_commit_id: Option<String>,
    base: Option<Arc<ProjectSnapshot>>,
    changes: Vec<WorkingChange>,
    marks: Vec<CompareMark>,
}

impl Orchestrator {
    /// The floor plan of the Storey `storey_id` of the open project compared with the last
    /// commit of the current branch, as it is now, also after a change not committed.
    pub fn compare_scene(&mut self, storey_id: &str) -> Result<CompareScene, OrchestratorError> {
        let project = self.current_project()?;
        let scene = project
            .scenes
            .per_storey
            .iter()
            .find(|scene| scene.storey_id == storey_id)
            .cloned()
            .ok_or_else(|| OrchestratorError::VersionControl {
                message: format!("Einen Storey „{storey_id}“ gibt es nicht."),
            })?;
        let compared = self.compared()?;
        let base_scene = match (&compared.base_commit_id, &compared.base) {
            (Some(commit_id), Some(base)) => {
                let (painter, states) = self.session_painter();
                painter.storey(states, StateKey::Commit(commit_id.clone()), base, storey_id)
            }
            _ => None,
        }
        // A Storey the commit does not have has nothing in it.
        .unwrap_or_else(|| empty_scene(storey_id));
        let plan = StatePlan::marked(scene, &base_scene, compared.marks);
        Ok(CompareScene {
            base_commit_id: compared.base_commit_id,
            changes: compared.changes,
            base_meshes: plan.base_meshes,
            base_outlines: plan.base_outlines,
            marks: plan.marks,
        })
    }

    /// The 3D view of the open project compared with the last commit of the current branch
    /// (#390), as it is now, also after a change not committed: the marks of every component
    /// of all Storeys, what was deleted and the old state of what was changed drawn from the
    /// commit as its 3D view has them. The open project itself is the scene of the 3D view.
    pub fn compare_model_scene(&mut self) -> Result<CompareModelScene, OrchestratorError> {
        let scene = self.current_project()?.scenes.all_storeys.clone();
        let compared = self.compared()?;
        let base_scene = match (&compared.base_commit_id, &compared.base) {
            (Some(commit_id), Some(base)) => {
                let (painter, states) = self.session_painter();
                painter.all_storeys(states, StateKey::Commit(commit_id.clone()), base)
            }
            _ => AllStoreysScene::default(),
        };
        let model = StateModel::marked(scene, &base_scene, compared.marks);
        Ok(CompareModelScene {
            base_commit_id: compared.base_commit_id,
            changes: compared.changes,
            base_meshes: model.base_meshes,
            marks: model.marks,
        })
    }

    /// The Change Summary of the open project against the last commit of the current branch,
    /// before the first commit against an empty project, and the mark of every component in it.
    fn compared(&mut self) -> Result<Compared, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root().to_path_buf();
        let base_commit_id = self
            .version_control
            .head_commit(&folder)
            .map_err(version_control_error)?;
        let base = match &base_commit_id {
            Some(commit_id) => Some(self.commit_snapshot(commit_id)?),
            None => None,
        };
        let current = &self.current_project()?.snapshot;
        let summary = match &base {
            Some(base) => summarize_project_change(base, current),
            None => summarize_project_change(&ProjectSnapshot::empty(&folder), current),
        };
        let changes: Vec<WorkingChange> =
            summary.entries().iter().map(WorkingChange::from).collect();
        let marks = summary
            .entries()
            .iter()
            .filter(|entry| matches!(entry.entity_kind(), EntityKind::Object3d))
            .flat_map(|entry| {
                let change = match entry.operation() {
                    project_kernel::ChangeOperation::Created => CompareMarkChange::Added,
                    project_kernel::ChangeOperation::Updated => CompareMarkChange::Changed,
                    project_kernel::ChangeOperation::Deleted => CompareMarkChange::Deleted,
                };
                // A deleted host stands for the subblocks deleted with it (#354).
                std::iter::once(entry.entity_id())
                    .chain(entry.deleted_subblocks().iter().map(String::as_str))
                    .map(move |entity_id| CompareMark {
                        entity_id: entity_id.to_string(),
                        change,
                    })
            })
            .collect();
        Ok(Compared {
            base_commit_id,
            base,
            changes,
            marks,
        })
    }
}

impl SceneMark for CompareMark {
    fn entity_id(&self) -> &str {
        &self.entity_id
    }

    /// What was deleted, and the old state of what was changed, is drawn as the commit has it.
    fn drawn_from_base(&self) -> bool {
        self.change != CompareMarkChange::Added
    }
}

/// The floor plan of the Storey `storey_id` with nothing on it.
fn empty_scene(storey_id: &str) -> StoreyScene {
    StoreyScene {
        storey_id: storey_id.to_string(),
        meshes: Vec::new(),
        walls: Vec::new(),
        surfaces: Vec::new(),
        cut_polygons: Vec::new(),
        outlines: Vec::new(),
        hatch_patterns: Vec::new(),
        pens: Vec::new(),
        lines: Vec::new(),
        line_types: Vec::new(),
        pen_set_id: None,
        slabs: None,
        renovation_colors: None,
        openings: None,
    }
}
