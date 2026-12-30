//! The Umbau-Filter of the floor plan (#326): which components, by their Renovation Status
//! (#319), the scenes show. Like the Pen Set it holds for the session, not in the project:
//! it writes nothing, is no Undo Step and ends when a project is opened or closed (the
//! orchestrator keeps it beside the Pen Sets, and the state names it for the UI). Components
//! it hides are left out
//! of every scene, in 2D and in 3D, and no selection takes them, like those on a hidden Layer
//! (#171), but independently of the Layers. With Saved Views (M14) the view keeps it.

use std::collections::BTreeSet;

use project_kernel::{ProjectSnapshot, objects_with_renovation_status};
use serde::{Deserialize, Serialize};

use crate::progress::Progress;
use crate::state_scene::StatePainter;
use crate::{Orchestrator, OrchestratorError, ProjectState};

/// Which components the scenes show.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum RenovationFilter {
    /// All of them (Alle).
    #[default]
    All,
    /// New components and those that exist, none under demolition (Neu und Bestand).
    NewAndExisting,
    /// Components under demolition and those that exist, no new ones (Abbruch und Bestand).
    DemolitionAndExisting,
}

impl RenovationFilter {
    /// The Renovation Statuses the filter hides.
    fn hides(self) -> &'static [&'static str] {
        match self {
            Self::All => &[],
            Self::NewAndExisting => &["demolish"],
            Self::DemolitionAndExisting => &["new"],
        }
    }

    /// IDs of the 3D Objects of `snapshot` that the filter hides; a component without the
    /// field is new.
    pub(crate) fn hidden(self, snapshot: &ProjectSnapshot) -> BTreeSet<String> {
        match self {
            Self::All => BTreeSet::new(),
            _ => objects_with_renovation_status(snapshot, self.hides()),
        }
    }
}

impl Orchestrator {
    /// Shows the components `filter` keeps and leaves out the others (#326): the state of the
    /// project, whose scenes lack the hidden components and whose selections do not take
    /// them. The choice holds for the session through every change, until the project is
    /// opened or closed; nothing is written, so there is neither a Working Change nor an
    /// Undo Step. An error without an open project.
    pub fn choose_renovation_filter(
        &mut self,
        filter: RenovationFilter,
    ) -> Result<ProjectState, OrchestratorError> {
        let project = self
            .open_project
            .as_mut()
            .ok_or(OrchestratorError::NoOpenProject)?;
        self.renovation_filter = filter;
        project.scenes = self.mesh_cache.scenes(
            &StatePainter {
                engine: self.geometry_engine.as_ref(),
                sources: &self.component_sources,
                pen_sets: &self.plan_pen_sets,
                renovation_filter: self.renovation_filter,
                view: None,
                mesh_store: &self.mesh_store,
                profiler: &self.profiler,
            },
            &project.snapshot,
            &project.derived,
            Progress::none(),
        );
        self.project_state()
    }
}
