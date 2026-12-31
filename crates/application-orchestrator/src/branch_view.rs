//! A view on a Model Branch (#385, „View auf Branch, nur lesbar“): the floor plan of a Storey,
//! the values of its components and what their settings dialog names (#472) on a branch other than the one the project folder shows,
//! from the state of the last commit of that branch, without a checkout (see `state_scene.rs`,
//! „Szene eines Stands“). Only to look at: the operations that
//! change the project take no branch, they change the current one.

use std::sync::Arc;

use project_kernel::{Clipboard, ProjectSnapshot};
use version_control::VersionControlError;

use crate::cad_attributes::cad_attributes_of;
use crate::model_commit::version_control_error;
use crate::parameters::{object_parameters_of, parameter_list_of};
use crate::projects::kernel_error;
use crate::{
    AllStoreysScene, CadAttributeList, CommentThread, ObjectParameter, Orchestrator,
    OrchestratorError, ParameterDefinition, StoreyScene,
};

impl Orchestrator {
    /// The floor plan of the Storey `storey_id` on the Model Branch `branch` of the open
    /// project: of the state of its last commit, drawn like the floor plans of the open project,
    /// without a checkout. On the current branch, too, without its Working Changes. An error
    /// for a branch that does not exist, one without a commit (`main` before the first Model
    /// Commit) and a Storey its state does not have. With `saved_view`, drawn as that Saved View
    /// of the open project is shown, e.g. by its Layer Combination (#599): what is laid over its
    /// floor plan; an ID that is no Saved View is an error too.
    pub fn branch_scene(
        &mut self,
        branch: &str,
        storey_id: &str,
        saved_view: Option<&str>,
    ) -> Result<StoreyScene, OrchestratorError> {
        let commit_id = self.branch_commit(branch)?;
        self.commit_storey(&commit_id, storey_id, saved_view)?
            .ok_or_else(|| OrchestratorError::StoreyMissing {
                storey_id: storey_id.to_string(),
                branch: Some(branch.to_string()),
            })
    }

    /// The values of the components `entity_ids` on the Model Branch `branch` of the open
    /// project, merged like [`Orchestrator::object_parameters`], from the state of its last
    /// commit: what the infobox of a view on that branch shows, only to look at. An error as
    /// with [`Orchestrator::branch_scene`] and for an ID the state lacks.
    pub fn branch_object_parameters(
        &mut self,
        branch: &str,
        entity_ids: &[String],
    ) -> Result<Vec<ObjectParameter>, OrchestratorError> {
        let (_, snapshot) = self.branch_snapshot(branch)?;
        object_parameters_of(&snapshot, entity_ids)
    }

    /// The parameter list of the tool `tool` like [`Orchestrator::parameter_list`], with the
    /// CAD Attributes and Storeys of the Model Branch `branch` as options, from the state of
    /// its last commit (#472): what the settings dialog of a view on that branch names, only to
    /// look at. An error as with [`Orchestrator::branch_scene`] and for a tool without a list.
    pub fn branch_parameter_list(
        &mut self,
        branch: &str,
        tool: &str,
    ) -> Result<Vec<ParameterDefinition>, OrchestratorError> {
        let (_, snapshot) = self.branch_snapshot(branch)?;
        parameter_list_of(&snapshot, tool)
    }

    /// The CAD Attributes of the Model Branch `branch` like [`Orchestrator::cad_attributes`],
    /// from the state of its last commit (#472): what the previews in the settings dialog of a
    /// view on that branch show. Errors as with [`Orchestrator::branch_scene`].
    pub fn branch_cad_attributes(
        &mut self,
        branch: &str,
    ) -> Result<Vec<CadAttributeList>, OrchestratorError> {
        let (_, snapshot) = self.branch_snapshot(branch)?;
        Ok(cad_attributes_of(&snapshot))
    }

    /// „Kopieren“ in a view on the Model Branch `branch`: the 3D Objects `entity_ids` of the
    /// state of its last commit, with the windows and doors in them, go into the Zwischenablage
    /// of the app like [`Orchestrator::copy_to_clipboard`]; „Einfügen“ then puts copies with new
    /// IDs into the current branch. An error as with [`Orchestrator::branch_scene`] and as with
    /// „Kopieren“; the Zwischenablage then stays.
    pub fn branch_copy_to_clipboard(
        &mut self,
        branch: &str,
        entity_ids: &[String],
    ) -> Result<(), OrchestratorError> {
        let (_, snapshot) = self.branch_snapshot(branch)?;
        let clipboard = Clipboard::copy(&snapshot, entity_ids)
            .map_err(|error| kernel_error(snapshot.root(), error))?;
        self.clipboard = Some(clipboard);
        Ok(())
    }

    /// The 3D view of the Model Branch `branch` of the open project (#393): all Storeys of the
    /// state of its last commit, drawn like the 3D view of the open project, without a
    /// checkout. A new commit of the branch gives its new state at the next call. Errors as
    /// with [`Orchestrator::branch_scene`].
    pub fn branch_model_scene(
        &mut self,
        branch: &str,
    ) -> Result<AllStoreysScene, OrchestratorError> {
        let commit_id = self.branch_commit(branch)?;
        self.commit_model_scene(&commit_id)
    }

    /// The Comment Threads of the Model Branch `branch` of the open project (#393), by ID, as
    /// [`Orchestrator::comment_threads`] lists them for the state of its last commit: what the
    /// panel *Kommentare* shows next to a view only to look at. Errors as with
    /// [`Orchestrator::branch_scene`].
    pub fn branch_comment_threads(
        &mut self,
        branch: &str,
    ) -> Result<Vec<CommentThread>, OrchestratorError> {
        let (_, snapshot) = self.branch_snapshot(branch)?;
        Ok(snapshot
            .comment_threads()
            .iter()
            .map(CommentThread::from)
            .collect())
    }

    /// The ID of the last commit of the Model Branch `branch` and its state, made once (see
    /// [`Orchestrator::commit_snapshot`]). Errors as with [`Orchestrator::branch_commit`].
    pub(crate) fn branch_snapshot(
        &mut self,
        branch: &str,
    ) -> Result<(String, Arc<ProjectSnapshot>), OrchestratorError> {
        let commit_id = self.branch_commit(branch)?;
        let snapshot = self.commit_snapshot(&commit_id)?;
        Ok((commit_id, snapshot))
    }

    /// The ID of the last commit of the Model Branch `branch`; an error for a branch that does
    /// not exist and one without a commit.
    pub(crate) fn branch_commit(&self, branch: &str) -> Result<String, OrchestratorError> {
        let found = self
            .branches()?
            .into_iter()
            .find(|candidate| candidate.name == branch)
            .ok_or_else(|| {
                version_control_error(VersionControlError::BranchMissing {
                    name: branch.to_string(),
                })
            })?;
        found
            .commit_id
            .ok_or_else(|| OrchestratorError::VersionControl {
                message: format!("Der Branch „{branch}“ hat noch keinen Commit."),
            })
    }
}
