//! What the floor plans of the open project are drawn with (#583), one scene per open view: the
//! floor plan of each Storey with what its View shows, and each Saved View open in a tab with
//! what that shows. It comes from the settings of the views ([`crate::saved_views::ViewSessions`]):
//! a floor plan View has the standards and what was chosen for it in the session, a Saved View
//! what it has saved and what was set since. A closed Saved View has no scene and costs
//! nothing; the bodies are shared by all scenes, so each is built once.
//!
//! The Layer Combination of a view (#599) makes another state of the project, with the Layers as
//! it says: the scene of the view shows that state, and the bodies it needs besides stay in
//! memory beside those of the others.
//!
//! A further setting that changes the drawing is a field of [`PlanDisplay`].

use std::collections::HashMap;

use project_kernel::{
    CadAttributeKind, LayerStates, ProjectSnapshot, SavedViewSettings, layer_states,
};

use crate::progress::Progress;
use crate::projects::kernel_error;
use crate::scene::{OverrideDisplay, ProjectScenes, RenovationDisplay};
use crate::state_scene::StatePainter;
use crate::{OpenProject, Orchestrator, OrchestratorError, ProjectState};

/// What a floor plan is drawn with.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct PlanDisplay {
    /// The ID of the Pen Set named, if one is; see [`Self::pen_set`].
    pen_set: Option<String>,
    /// What the Layer Combination named says of the Layers (#599); `None` for the Layers as the
    /// project has them, also with one the project lacks. From the open project, so that it
    /// holds for another state too, e.g. a commit from before the combination.
    pub(crate) layers: Option<LayerStates>,
}

impl PlanDisplay {
    /// What a view of `snapshot` with `settings` is drawn with.
    pub(crate) fn of(snapshot: &ProjectSnapshot, settings: &SavedViewSettings) -> Self {
        Self {
            pen_set: settings
                .combination(CadAttributeKind::PenSet)
                .map(str::to_string),
            layers: settings
                .combination(CadAttributeKind::LayerCombination)
                .and_then(|id| layer_states(snapshot, id)),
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
    /// The Layers of further views, of which no scene is asked for now: what is in memory for
    /// them stays there, so that going back to one of them builds nothing again (#599).
    pub(crate) kept: Vec<LayerStates>,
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

    /// The floor plans of the Storeys, one of them with the display given for its ID; the Layers
    /// of all others are kept.
    fn seen_with(mut self, seen: Option<(&str, PlanDisplay)>) -> Self {
        let mut unseen: Vec<PlanDisplay> = self.open.drain(..).map(|view| view.display).collect();
        if let Some((storey_id, display)) = seen {
            unseen.extend(self.storeys.insert(storey_id.to_string(), display));
        }
        self.kept
            .extend(unseen.into_iter().filter_map(|display| display.layers));
        self
    }

    /// What the Layer Combinations of the views to draw say of the Layers, each once.
    pub(crate) fn layers(&self) -> Vec<&LayerStates> {
        let displays = self
            .storeys
            .values()
            .chain(self.open.iter().map(|view| &view.display));
        let mut layers: Vec<&LayerStates> = Vec::new();
        for states in displays.filter_map(|display| display.layers.as_ref()) {
            if !layers.contains(&states) {
                layers.push(states);
            }
        }
        layers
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
                overrides: OverrideDisplay::of(snapshot, &self.override_rules, &project.id_aliases),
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
    /// Storeys in another state, e.g. a commit; with `seen_in`, the ID of a Storey and of a
    /// Saved View, that Storey as the Saved View is shown (#599). An error means there is no open
    /// project or the ID is no Saved View.
    pub(crate) fn storey_views(
        &self,
        seen_in: Option<(&str, &str)>,
    ) -> Result<PlanViews, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let seen = match seen_in {
            Some((storey_id, saved_view)) => {
                Some((storey_id, self.saved_view_display(saved_view)?))
            }
            None => None,
        };
        Ok(self.view_sessions.plans(snapshot).seen_with(seen))
    }

    /// What the Saved View `id` of the open project is drawn with now. An error means there is
    /// no open project or `id` is no Saved View.
    pub(crate) fn saved_view_display(&self, id: &str) -> Result<PlanDisplay, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        self.view_sessions
            .display(snapshot, id)
            .map_err(|error| kernel_error(snapshot.root(), error))
    }
}
