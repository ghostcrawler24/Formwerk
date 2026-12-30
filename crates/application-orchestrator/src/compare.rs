//! The Compare Mode of a floor plan (#386): the open project compared with the last commit of
//! the current branch, its Working Changes. The comparison is the Change Summary per component
//! and parameter of the Project Kernel (#354), as in the Working Changes, and the mark of every
//! component on the Storey from it: added, deleted or changed. What the open project deleted
//! and the old state of what it changed are drawn from the commit, the scene of a state
//! (#382, `state_scene.rs`) drawn like the floor plans of the open project, with the Pen Set
//! chosen and the Umbau-Filter of the session and by the Layers of the view: what is hidden
//! there is hidden in the commit too, also on a Layer hidden only in the Working Changes.
//! The 3D view (#390) marks the same way over all Storeys. The base can also be the last
//! commit of another branch or a commit of the history, and a view on another branch compares
//! the last commit of that branch instead of the open project (#394). A commit from before the
//! migration of the old Freeforms (#553) is compared with the IDs they have since. In a Saved
//! View the floor plan is compared as that is shown (#599): what its Layer Combination hides is
//! neither marked nor drawn from the base.

use std::sync::Arc;

use project_kernel::{EntityKind, ProjectSnapshot, with_freeforms_as_in, with_views_as_in};
use serde::{Deserialize, Serialize};

use crate::model_commit::version_control_error;
use crate::state_scene::{SceneMark, StateKey, StateModel, StatePlan};
use crate::{
    AllStoreysScene, Orchestrator, OrchestratorError, SceneMesh, SceneOutline, ScenePlanKey,
    StoreyScene, WorkingChange,
};

/// What the Compare Mode compares with (#394), chosen in the head of the view.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CompareBase {
    /// „Letzter Commit“: the last commit of the current branch, the standard.
    LastCommit,
    /// „Branch…“: the last commit of the Model Branch `name`.
    Branch { name: String },
    /// „Commit…“: the commit `id` of the history.
    Commit { id: String },
}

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
    /// The keys of their floor plans, as in the commit: the `geometryKey` of each names the
    /// triangles of its `baseOutlines` (#662). Optional in TypeScript; the core always sends it.
    #[specta(optional)]
    pub base_plan_keys: Option<Vec<ScenePlanKey>>,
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

/// What the open project, or the last commit of the branch of a view, differs in from the base.
struct Compared {
    /// The last commit of the branch of the view and its state; `None` for the open project.
    subject: Option<(String, Arc<ProjectSnapshot>)>,
    base_commit_id: Option<String>,
    /// The state of that commit, and what it is kept under for drawing.
    base: Option<(StateKey, Arc<ProjectSnapshot>)>,
    changes: Vec<WorkingChange>,
    marks: Vec<CompareMark>,
}

impl Orchestrator {
    /// The floor plan of the Storey `storey_id` of the open project compared with `base`, as
    /// it is now, also after a change not committed; with `branch`, the floor plan of a view on
    /// that branch (#385): the state of its last commit compared, without the Working Changes.
    /// With `saved_view`, the floor plan of that Saved View, as it is shown now, with its Pen Set
    /// and by its Layer Combination (#599).
    /// An error for a branch that does not exist or has no commit, for a Storey the state
    /// compared does not have, and for a Saved View that does not exist or, without `branch`,
    /// is not open.
    pub fn compare_scene(
        &mut self,
        storey_id: &str,
        base: &CompareBase,
        branch: Option<&str>,
        saved_view: Option<&str>,
    ) -> Result<CompareScene, OrchestratorError> {
        let compared = self.compared(base, branch)?;
        let views = self.storey_views(saved_view.map(|id| (storey_id, id)))?;
        let scene = match &compared.subject {
            Some((commit_id, _)) => self.commit_storey(commit_id, storey_id, saved_view)?,
            None => self.drawn_storey(storey_id, saved_view)?.cloned(),
        }
        .ok_or_else(|| OrchestratorError::StoreyMissing {
            storey_id: storey_id.to_string(),
            branch: branch.map(str::to_string),
        })?;
        let base_scene = match &compared.base {
            Some((key, base)) => {
                let view = compared
                    .subject
                    .as_ref()
                    .map(|(_, subject)| subject.as_ref());
                let (painter, states) = self.base_painter(views, view);
                painter.storey(states, key.clone(), base, storey_id)
            }
            None => None,
        }
        // A Storey the commit does not have has nothing in it.
        .unwrap_or_else(|| empty_scene(storey_id));
        let plan = StatePlan::marked(scene, &base_scene, compared.marks);
        Ok(CompareScene {
            base_commit_id: compared.base_commit_id,
            changes: compared.changes,
            base_meshes: plan.base_meshes,
            base_outlines: plan.base_outlines,
            base_plan_keys: Some(plan.base_plan_keys),
            marks: plan.marks,
        })
    }

    /// The scene of the Storey `storey_id` of the open project as its floor plan has it, or as
    /// the open Saved View `saved_view` has it; `None` if there is no such Storey. An error for
    /// a Saved View that is not open.
    fn drawn_storey(
        &self,
        storey_id: &str,
        saved_view: Option<&str>,
    ) -> Result<Option<&StoreyScene>, OrchestratorError> {
        let scenes = &self.current_project()?.scenes;
        let scene = match saved_view {
            Some(id) => {
                let view = scenes
                    .per_view
                    .iter()
                    .find(|view| view.view_id == id)
                    .ok_or_else(|| OrchestratorError::ViewMissing { id: id.to_string() })?;
                Some(&view.scene).filter(|scene| scene.storey_id == storey_id)
            }
            None => scenes
                .per_storey
                .iter()
                .find(|scene| scene.storey_id == storey_id),
        };
        Ok(scene)
    }

    /// The 3D view of the open project compared with `base` (#390, #394), as it is now, also
    /// after a change not committed: the marks of every component of all Storeys, what was
    /// deleted and the old state of what was changed drawn from the commit as its 3D view has
    /// them. The open project itself is the scene of the 3D view; with `branch`, of a 3D view
    /// on that branch (#393), the state of its last commit, without the Working Changes.
    /// Errors as with [`Orchestrator::compare_scene`].
    pub fn compare_model_scene(
        &mut self,
        base: &CompareBase,
        branch: Option<&str>,
    ) -> Result<CompareModelScene, OrchestratorError> {
        let compared = self.compared(base, branch)?;
        let views = self.storey_views(None)?;
        let scene = match &compared.subject {
            Some((commit_id, _)) => self.commit_model_scene(commit_id)?,
            None => self.current_project()?.scenes.all_storeys.clone(),
        };
        let base_scene = match &compared.base {
            Some((key, base)) => {
                let view = compared
                    .subject
                    .as_ref()
                    .map(|(_, subject)| subject.as_ref());
                let (painter, states) = self.base_painter(views, view);
                painter.all_storeys(states, key.clone(), base)
            }
            None => AllStoreysScene::default(),
        };
        let model = StateModel::marked(scene, &base_scene, compared.marks);
        Ok(CompareModelScene {
            base_commit_id: compared.base_commit_id,
            changes: compared.changes,
            base_meshes: model.base_meshes,
            marks: model.marks,
        })
    }

    /// The Change Summary of the open project, or of the last commit of `branch`, against
    /// `base`; against the last commit before the first one against an empty project. And the
    /// mark of every component in it.
    fn compared(
        &mut self,
        base: &CompareBase,
        branch: Option<&str>,
    ) -> Result<Compared, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root().to_path_buf();
        let base_commit_id = match base {
            CompareBase::LastCommit => self
                .version_control
                .head_commit(&folder)
                .map_err(version_control_error)?,
            CompareBase::Branch { name } => Some(self.branch_commit(name)?),
            CompareBase::Commit { id } => Some(id.clone()),
        };
        let base = match &base_commit_id {
            Some(commit_id) => Some((
                StateKey::Commit(commit_id.clone()),
                self.commit_snapshot(commit_id)?,
            )),
            None => None,
        };
        let subject = match branch {
            Some(branch) => Some(self.branch_snapshot(branch)?),
            None => None,
        };
        let current = match &subject {
            Some((_, snapshot)) => snapshot.as_ref(),
            None => &self.current_project()?.snapshot,
        };
        let base =
            base.map(
                |(key, base)| match (as_migrated_in(&base, current), &base_commit_id) {
                    (Some(migrated), Some(commit_id)) => (
                        StateKey::MigratedCommit(commit_id.clone()),
                        Arc::new(migrated),
                    ),
                    _ => (key, base),
                },
            );
        let summary = match &base {
            Some((_, base)) => self.summary_of(base, current),
            None => self.summary_of(&ProjectSnapshot::empty(&folder), current),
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
            subject,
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

/// `base`, an earlier state, as the migrations of `current` would have left it: its old Freeforms
/// (#553), then its Views (#579); `None` if they change nothing.
fn as_migrated_in(base: &ProjectSnapshot, current: &ProjectSnapshot) -> Option<ProjectSnapshot> {
    let freeforms = with_freeforms_as_in(base, current);
    with_views_as_in(freeforms.as_ref().unwrap_or(base), current).or(freeforms)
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
        appearances: None,
        openings: None,
        stairs: None,
        plan_keys: None,
    }
}
