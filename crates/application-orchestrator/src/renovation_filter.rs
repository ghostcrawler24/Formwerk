//! The Umbau-Filter of the 3D view (#326): which components, by their Renovation Status
//! (#319), it shows. The filters are named entries of the project in
//! `cad/renovation-filters.json` (#586, see `renovation_filters.rs` of the kernel). Which one
//! applies in 3D holds for the session and not in the project: choosing writes nothing, is no
//! Undo Step and ends when a project is opened or closed (the state names it for the UI);
//! without a choice the first entry applies. Components it hides are left out of 3D, and no
//! selection there takes them, like those on a hidden Layer (#171), but independently of the
//! Layers. A floor plan has the Umbau-Filter of its view (#593, `plan_views.rs`). How that draws
//! the components it keeps (#587) is in `scene/appearance.rs`.

use crate::scene::RenovationDisplay;
use crate::{DisplayChange, Orchestrator, OrchestratorError};

impl Orchestrator {
    /// Shows in 3D only what the Umbau-Filter `filter_id` of the project keeps (#326, #586);
    /// an ID the project does not have stands for its first entry. The floor plans stay as their
    /// views say (#593): nothing is written and there is no Undo Step. The choice holds through
    /// every change until another one, so a changed entry shows in the next state at once. The
    /// answer has only what 3D shows otherwise (#666).
    pub fn choose_renovation_filter(
        &mut self,
        filter_id: &str,
    ) -> Result<DisplayChange, OrchestratorError> {
        if self.open_project.is_none() {
            return Err(OrchestratorError::NoOpenProject);
        }
        self.renovation_filter = Some(filter_id.to_string());
        self.redraw_display()
    }

    /// What the Umbau-Filter of 3D does in the open project, see [`RenovationDisplay`]; nothing
    /// without an open project. The 3D view of another state (a commit, a branch) shows the same.
    pub(crate) fn renovation_display(&self) -> RenovationDisplay {
        self.open_project
            .as_ref()
            .map_or_else(RenovationDisplay::default, |open| {
                RenovationDisplay::of(&open.snapshot, self.renovation_filter.as_deref())
            })
    }
}
