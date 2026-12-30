//! The Umbau-Filter of the floor plan (#326): which components, by their Renovation Status
//! (#319), the scenes show. The filters are named entries of the project in
//! `cad/renovation-filters.json` (#586, see `renovation_filters.rs` of the kernel). Which one
//! applies holds, like the Pen Set, for the session and not in the project: choosing writes
//! nothing, is no Undo Step and ends when a project is opened or closed (the orchestrator
//! keeps it beside the Pen Sets, and the state names it for the UI); without a choice the
//! first entry applies. Components it hides are left out of every scene, in 2D and in 3D, and
//! no selection takes them, like those on a hidden Layer (#171), but independently of the
//! Layers. With Saved Views (M14) the view keeps it. How it draws the components it keeps
//! (#587) is in `scene/appearance.rs`.

use crate::progress::Progress;
use crate::scene::RenovationDisplay;
use crate::state_scene::StatePainter;
use crate::{Orchestrator, OrchestratorError, ProjectState};

impl Orchestrator {
    /// Shows in every scene only what the Umbau-Filter `filter_id` of the project keeps
    /// (#326, #586); an ID the project does not have stands for its first entry. Only the
    /// scenes change: nothing is written and there is no Undo Step. The choice holds through
    /// every change until another one, so a changed entry shows in the next state at once.
    pub fn choose_renovation_filter(
        &mut self,
        filter_id: &str,
    ) -> Result<ProjectState, OrchestratorError> {
        if self.open_project.is_none() {
            return Err(OrchestratorError::NoOpenProject);
        }
        self.renovation_filter = Some(filter_id.to_string());
        let renovation = self.renovation_display();
        let options = self.model_view_settings();
        let project = self
            .open_project
            .as_mut()
            .ok_or(OrchestratorError::NoOpenProject)?;
        project.scenes = self.mesh_cache.scenes(
            &StatePainter {
                engine: self.geometry_engine.as_ref(),
                sources: &self.component_sources,
                pen_sets: &self.plan_pen_sets,
                renovation,
                options,
                view: None,
                profiler: &self.profiler,
            },
            &project.snapshot,
            &project.derived,
            Progress::none(),
        );
        self.project_state()
    }

    /// What the Umbau-Filter of the session does in the open project, see
    /// [`RenovationDisplay`]; nothing without an open project.
    pub(crate) fn renovation_display(&self) -> RenovationDisplay {
        self.open_project
            .as_ref()
            .map_or_else(RenovationDisplay::default, |open| {
                RenovationDisplay::of(&open.snapshot, self.renovation_filter.as_deref())
            })
    }

    /// The Renovation Statuses that the Umbau-Filter of the session hides, as the open
    /// project has the filter; none without an open project. A view of another state (a
    /// commit, a branch) hides the same.
    pub(crate) fn hidden_renovation_statuses(&self) -> Vec<&'static str> {
        self.open_project.as_ref().map_or_else(Vec::new, |open| {
            project_kernel::hidden_renovation_statuses(
                &open.snapshot,
                self.renovation_filter.as_deref(),
            )
        })
    }
}
