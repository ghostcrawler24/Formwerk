//! „Saved View anlegen“ (#580) on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`), one Undo Step. The Saved Views themselves are in
//! the state of the project ([`crate::ProjectState::saved_views`]).

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// Input of „Saved View anlegen“, as the UI sends it.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NewSavedView {
    /// The View it shows, e.g. `view-001`.
    pub view_id: String,
    /// Its name, e.g. „Umbau 1:50“.
    pub name: String,
    /// The denominator of its scale, 50 for 1:50.
    pub scale: f64,
}

impl From<&NewSavedView> for project_kernel::NewSavedView {
    fn from(saved_view: &NewSavedView) -> Self {
        Self {
            view_id: saved_view.view_id.clone(),
            name: saved_view.name.clone(),
            scale: saved_view.scale,
        }
    }
}

impl Orchestrator {
    /// „Saved View anlegen“: a new Saved View of a View of the project, with a name and a
    /// scale. Accepted, it is the Undo Step „Saved View anlegen“. An error means there is no
    /// open project, the kernel refuses the change (an empty name, an ID that is no View, a
    /// scale that is not above 0) or the project folder could not be read or written.
    pub fn create_saved_view(
        &mut self,
        saved_view: &NewSavedView,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::CreateSavedView(saved_view.into()))
    }
}
