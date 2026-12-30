//! What the floor plans of the open project are drawn with (#583), one scene per open view: the
//! floor plan of each Storey with what its View shows, and each Saved View open in a tab with
//! what that shows. It comes from the settings of the views ([`crate::saved_views::ViewSessions`]):
//! a floor plan View has the standards and what was chosen for it in the session, a Saved View
//! what it has saved and what was set since. A closed Saved View has no scene and costs
//! nothing; the bodies are shared by all scenes, so each is built once.
//!
//! A further setting that changes the drawing is a field of [`PlanDisplay`].

use std::collections::HashMap;

use project_kernel::{CadAttributeKind, ProjectSnapshot, SavedViewSettings};

use crate::progress::Progress;
use crate::scene::{ProjectScenes, RenovationDisplay, RuleDisplay};
use crate::state_scene::StatePainter;
use crate::{OpenProject, Orchestrator, OrchestratorError, ProjectState};

/// What a floor plan is drawn with.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct PlanDisplay {
    /// The ID of the Pen Set named, if one is; see [`Self::pen_set`].
    pen_set: Option<String>,
}

impl PlanDisplay {
    /// What a view with `settings` is drawn with.
    pub(crate) fn of(settings: &SavedViewSettings) -> Self {
        Self {
            pen_set: settings
                .combination(CadAttributeKind::PenSet)
                .map(str::to_string),
        }
    }

    /// ID of the Pen Set of `snapshot` the plan is drawn with (#185): the one named if the
    /// project has it, else the first; `None` without a Pen Set.
    pub(crate) fn pen_set<'s>(&self, snapshot: &'s ProjectSnapshot) -> Option<&'s str> {
        let mut pen_sets = snapshot
            .cad_attributes()
            .iter()
            .filter(|entry| entry.kind() == CadAttributeKind::PenSet)
            .map(|entry| entry.id());
        let first = pen_sets.clone().next();
        match &self.pen_set {
            Some(named) => pen_sets.find(|id| id == named).or(first),
            None => first,
        }
    }
}

/// A Saved View open in a tab: the floor plan of the Storey `storey_id` with its `display`.
#[derive(Debug, Clone)]
pub(crate) struct OpenView {
    /// ID of the Saved View.
    pub(crate) id: String,
    pub(crate) storey_id: String,
    pub(crate) display: PlanDisplay,
}

/// The floor plans to draw.
#[derive(Debug, Clone, Default)]
pub(crate) struct PlanViews {
    /// What the floor plan of each Storey is drawn with, by the ID of the Storey; one that is
    /// missing has the standards.
    pub(crate) storeys: HashMap<String, PlanDisplay>,
    /// The Saved Views open, in the order they were opened.
    pub(crate) open: Vec<OpenView>,
}

impl PlanViews {
    /// What the floor plan of the Storey `storey_id` is drawn with.
    pub(crate) fn of_storey(&self, storey_id: &str) -> PlanDisplay {
        self.storeys.get(storey_id).cloned().unwrap_or_default()
    }

    /// Only the floor plans of the Storeys, for a state other than the open project.
    pub(crate) fn without_open(mut self) -> Self {
        self.open.clear();
        self
    }
}

impl Orchestrator {
    /// The state of the open project with its scenes drawn anew after something they are drawn
    /// with has changed, e.g. a setting of a view, the Umbau-Filter or the Override-Regeln.
    /// Nothing is loaded, derived or written, and only a component not shown before goes to the
    /// engine. An error means there is no open project.
    pub(crate) fn redraw(&mut self) -> Result<ProjectState, OrchestratorError> {
        let mut project = self
            .open_project
            .take()
            .ok_or(OrchestratorError::NoOpenProject)?;
        project.scenes = self.drawn(&project);
        self.open_project = Some(project);
        self.project_state()
    }

    /// The scenes of `project` drawn with what the session chose.
    pub(crate) fn drawn(&mut self, project: &OpenProject) -> ProjectScenes {
        let snapshot = &project.snapshot;
        self.mesh_cache.scenes(
            &StatePainter {
                engine: self.geometry_engine.as_ref(),
                sources: &self.component_sources,
                views: self.view_sessions.plans(snapshot),
                renovation: RenovationDisplay::of(snapshot, self.renovation_filter.as_deref()),
                rules: RuleDisplay::of(snapshot, &self.override_rules, &project.id_aliases),
                options: project_kernel::model_view_settings(
                    snapshot,
                    self.model_view_options.as_deref(),
                ),
                view: None,
                profiler: &self.profiler,
            },
            snapshot,
            &project.derived,
            Progress::none(),
        )
    }

    /// What the floor plan of each Storey of the open project is drawn with, for the same
    /// Storeys in another state, e.g. a commit; the standards without an open project.
    pub(crate) fn storey_views(&self) -> PlanViews {
        self.open_project
            .as_ref()
            .map_or_else(PlanViews::default, |open| {
                self.view_sessions.plans(&open.snapshot).without_open()
            })
    }
}
