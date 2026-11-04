//! „In Wand einpassen“ (#347) on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`).

use project_kernel::ProjectChange;

use crate::{ChangeResult, Orchestrator, OrchestratorError};

impl Orchestrator {
    /// „In Wand einpassen“: brings the windows and doors with the IDs `ids` into their walls,
    /// through „Änderung anwenden“ of the Project Kernel: the centre is shifted into the wall,
    /// width and height are shrunk only where shifting does not reach, the anchor stays. One
    /// change and one Undo Step; an opening that fits already stays as it is.
    ///
    /// An overlap with another opening afterwards is a result with
    /// [`crate::ChangeStatus::Blocked`] („Die Öffnung wurde nicht in die Wand eingepasst: …“).
    /// An error means there is no open project, no ID is given, an ID names no window or door,
    /// or the kernel could not read or write the project folder.
    pub fn fit_openings(&mut self, ids: &[String]) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::FitOpenings(ids.to_vec()))
    }
}
