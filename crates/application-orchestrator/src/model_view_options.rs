//! The Modellansichtsoptionen of the floor plan (#588): how it draws the components, without
//! changing them; 3D and what is counted stay. They are named entries of the project in
//! `cad/model-view-options.json` (see `model_view_options.rs` of the kernel). Like the
//! Umbau-Filter (`renovation_filter.rs`) the choice holds for the session and not in the
//! project: it writes nothing, is no Undo Step and ends when a project is opened or closed;
//! without a choice the first entry applies. A Saved View (#593) will keep it.

use project_kernel::ModelViewSettings;

use crate::{Orchestrator, OrchestratorError, ProjectState};

impl Orchestrator {
    /// Draws every floor plan with the Modellansichtsoptionen `options_id` of the project
    /// (#588); an ID the project does not have stands for its first entry. Only the scenes
    /// change: nothing is written and there is no Undo Step.
    pub fn choose_model_view_options(
        &mut self,
        options_id: &str,
    ) -> Result<ProjectState, OrchestratorError> {
        if self.open_project.is_none() {
            return Err(OrchestratorError::NoOpenProject);
        }
        self.model_view_options = Some(options_id.to_string());
        self.redraw()
    }

    /// What the Modellansichtsoptionen of the session set, as the open project has the entry.
    /// A view of another state (a commit, a branch) is drawn alike.
    pub(crate) fn model_view_settings(&self) -> ModelViewSettings {
        self.open_project
            .as_ref()
            .map_or_else(ModelViewSettings::default, |open| {
                project_kernel::model_view_settings(
                    &open.snapshot,
                    self.model_view_options.as_deref(),
                )
            })
    }
}
