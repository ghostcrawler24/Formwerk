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
//! The Umbau-Filter, the Modellansichtsoptionen, the Override-Regeln and the style of a view
//! (#593) act in its scene alone: they hide components or draw them otherwise, with the same
//! bodies. 3D has the Umbau-Filter of the session (`renovation_filter.rs`) and none of the others.
//!
//! For a combination or the Override-Regeln a Saved View may have values of its own (#594), which
//! draw here like those of an entry.
//!
//! A further setting that changes the drawing is a field of [`PlanDisplay`].

use std::collections::HashMap;

use project_kernel::{
    CadAttribute, CadAttributeKind, DisplayStyle, IdAlias, LayerStates, ModelViewSettings,
    ProjectSnapshot, SavedViewSettings, Storey,
};
use serde_json::Value;

use crate::progress::Progress;
use crate::projects::kernel_error;
use crate::scene::{Asked, MeshCache, OverrideDisplay, ProjectScenes, RenovationDisplay};
use crate::state_scene::StatePainter;
use crate::{OpenProject, Orchestrator, OrchestratorError, ProjectState};

/// The Pen Set a view chose.
#[derive(Debug, Clone, Default, PartialEq)]
enum PenSetChoice {
    /// The first of the state drawn.
    #[default]
    Standard,
    /// The one with this ID, if the state drawn has it, else the first.
    Named(String),
    /// Own values of a Saved View (#594), which draw every state.
    Own(Value),
}

/// The Pen Set a floor plan of a state is drawn with.
pub(crate) struct PlanPenSet<'s> {
    /// The ID of the entry; `None` for own values and without a Pen Set.
    pub(crate) id: Option<&'s str>,
    /// Its fields; `None` without a Pen Set.
    pub(crate) values: Option<&'s Value>,
}

/// What a floor plan is drawn with; by default it shows everything, as in a merge.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct PlanDisplay {
    /// See [`Self::pen_set`].
    pen_set: PenSetChoice,
    /// What the Layer Combination named says of the Layers (#599); `None` for the Layers as the
    /// project has them, also with one the project lacks. From the open project, so that it
    /// holds for another state too, e.g. a commit from before the combination.
    pub(crate) layers: Option<LayerStates>,
    /// What the Umbau-Filter named does (#593), without one that of the first; from the open
    /// project like `layers`, as the two below.
    pub(crate) renovation: RenovationDisplay,
    /// What the Modellansichtsoptionen named set (#593), without one those of the first.
    pub(crate) options: ModelViewSettings,
    /// The Override-Regeln named (#593), and the View Overrides (#591), which every view of the
    /// open project draws.
    pub(crate) overrides: OverrideDisplay,
    /// The style it is drawn in (#593).
    pub(crate) style: DisplayStyle,
}

impl PlanDisplay {
    /// What a view of the open project `snapshot` with `settings` is drawn with; the criteria of
    /// the Override-Regeln name objects by `aliases` too.
    pub(crate) fn of(
        snapshot: &ProjectSnapshot,
        settings: &SavedViewSettings,
        aliases: &[IdAlias],
    ) -> Self {
        let own_pen_set = settings.own_values(CadAttributeKind::PenSet);
        let named_pen_set = settings.combination(CadAttributeKind::PenSet);
        Self {
            pen_set: match (own_pen_set, named_pen_set) {
                (Some(own), _) => PenSetChoice::Own(own.clone()),
                (None, Some(id)) => PenSetChoice::Named(id.to_string()),
                (None, None) => PenSetChoice::Standard,
            },
            layers: settings
                .applied(snapshot, CadAttributeKind::LayerCombination)
                .map(|combination| LayerStates::of(&combination)),
            renovation: settings
                .applied(snapshot, CadAttributeKind::RenovationFilter)
                .map(|filter| RenovationDisplay::of_filter(&filter))
                .unwrap_or_default(),
            options: settings
                .applied(snapshot, CadAttributeKind::ModelViewOptions)
                .map(|options| ModelViewSettings::of(&options))
                .unwrap_or_default(),
            overrides: OverrideDisplay::of(settings.applied_rules(snapshot), aliases),
            style: settings.style,
        }
    }

    /// The Pen Set the plan of `snapshot` is drawn with (#185): the own values of the Saved View,
    /// the one named if the project has it, else the first.
    pub(crate) fn pen_set<'s>(&'s self, snapshot: &'s ProjectSnapshot) -> PlanPenSet<'s> {
        let entry = match &self.pen_set {
            PenSetChoice::Own(values) => {
                return PlanPenSet {
                    id: None,
                    values: Some(values),
                };
            }
            PenSetChoice::Named(id) => snapshot.cad_attribute_of(CadAttributeKind::PenSet, id),
            PenSetChoice::Standard => None,
        };
        let entry = entry.or_else(|| {
            snapshot
                .cad_attributes()
                .iter()
                .find(|entry| entry.kind() == CadAttributeKind::PenSet)
        });
        PlanPenSet {
            id: entry.map(CadAttribute::id),
            values: entry.map(CadAttribute::json),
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
    /// What the floor plan of a Storey missing in `storeys` is drawn with, e.g. of one that only
    /// a commit has.
    pub(crate) standard: PlanDisplay,
    /// What the floor plan of each Storey is drawn with, by the ID of the Storey.
    pub(crate) storeys: HashMap<String, PlanDisplay>,
    /// The Saved Views open, in the order they were opened.
    pub(crate) open: Vec<OpenView>,
    /// The Layers of further views, of which no scene is asked for now: what is in memory for
    /// them stays there, so that going back to one of them builds nothing again (#599).
    pub(crate) kept: Vec<LayerStates>,
}

impl PlanViews {
    /// What the floor plan of the Storey `storey_id` is drawn with.
    pub(crate) fn of_storey(&self, storey_id: &str) -> &PlanDisplay {
        self.storeys.get(storey_id).unwrap_or(&self.standard)
    }

    /// What the Storey `below` of `snapshot` is drawn with where it shines through the floor plan
    /// drawn with `display`: as that shows its own Storey, but without the View Overrides of its
    /// own View, which count in no other (#591). `None` if its own floor plan is drawn so already.
    pub(crate) fn below(
        &self,
        display: &PlanDisplay,
        below: &Storey,
        snapshot: &ProjectSnapshot,
    ) -> Option<PlanDisplay> {
        let mut display = display.clone();
        let has_overrides = snapshot
            .floor_plan_view(below.id())
            .is_some_and(|view| snapshot.view_overrides_of(view.id()).next().is_some());
        if has_overrides {
            display.overrides = display.overrides.without_view_overrides();
        }
        (display != *self.of_storey(below.id())).then_some(display)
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

    /// What the Layer Combinations of the views to draw say of the Layers, each once; with
    /// `only_storey` that of the floor plan of the Storey with this ID alone.
    pub(crate) fn layers(&self, only_storey: Option<&str>) -> Vec<&LayerStates> {
        let displays: Vec<&PlanDisplay> = match only_storey {
            Some(storey_id) => vec![self.of_storey(storey_id)],
            None => {
                let open = self.open.iter().map(|view| &view.display);
                self.storeys.values().chain(open).collect()
            }
        };
        let mut layers: Vec<&LayerStates> = Vec::new();
        for states in displays
            .into_iter()
            .filter_map(|display| display.layers.as_ref())
        {
            if !layers.contains(&states) {
                layers.push(states);
            }
        }
        layers
    }
}

impl Orchestrator {
    /// The state of the open project with its scenes, and the preview of an open AI Change Set,
    /// drawn anew after another Saved View was opened or what a view is shown with went back; a
    /// setting alone answers with [`Self::redraw_display`]. Nothing is loaded, derived or written, and only a component not
    /// shown before goes to the engine. An error means there is no open project.
    pub(crate) fn redraw(&mut self) -> Result<ProjectState, OrchestratorError> {
        let mut project = self
            .open_project
            .take()
            .ok_or(OrchestratorError::NoOpenProject)?;
        project.scenes = self.drawn(&project);
        self.open_project = Some(project);
        self.redraw_ai_preview();
        self.project_state()
    }

    /// The scenes of `project` drawn with what the session chose, as far as they are computed now
    /// (#667).
    pub(crate) fn drawn(&mut self, project: &OpenProject) -> ProjectScenes {
        let now = self.later_drawing.plans_now(&project.snapshot);
        self.drawn_as_asked(project, Asked::now(now.as_deref()))
    }

    /// The scenes of `project` as [`Self::drawn`], of which what is `asked` is computed.
    pub(crate) fn drawn_as_asked(
        &mut self,
        project: &OpenProject,
        asked: Asked<'_>,
    ) -> ProjectScenes {
        self.with_painter(project, |meshes, painter| {
            let progress = Progress::none();
            meshes.scenes(
                painter,
                &project.snapshot,
                &project.derived,
                asked,
                progress,
            )
        })
    }

    /// What `draw` gives with the bodies and floor plans of the open project in memory and the
    /// painter that draws `project` with what the session chose.
    pub(crate) fn with_painter<T>(
        &mut self,
        project: &OpenProject,
        draw: impl FnOnce(&mut MeshCache, &StatePainter<'_>) -> T,
    ) -> T {
        let snapshot = &project.snapshot;
        let views = self.view_sessions.plans(snapshot, &project.id_aliases);
        let renovation = RenovationDisplay::of(snapshot, self.renovation_filter.as_deref());
        let painter = self.scene_tools.painter(&self.profiler, views, renovation);
        draw(&mut self.mesh_cache, &painter)
    }

    /// What the floor plan of each Storey of the open project is drawn with, for the same
    /// Storeys in another state, e.g. a commit; with `seen_in`, the ID of a Storey and of a
    /// Saved View, that Storey as the Saved View is shown (#599). An error means there is no open
    /// project or the ID is no Saved View.
    pub(crate) fn storey_views(
        &self,
        seen_in: Option<(&str, &str)>,
    ) -> Result<PlanViews, OrchestratorError> {
        let project = self.current_project()?;
        let seen = match seen_in {
            Some((storey_id, saved_view)) => {
                Some((storey_id, self.saved_view_display(saved_view)?))
            }
            None => None,
        };
        Ok(self
            .view_sessions
            .plans(&project.snapshot, &project.id_aliases)
            .seen_with(seen))
    }

    /// What the Saved View `id` of the open project is drawn with now. An error means there is
    /// no open project or `id` is no Saved View.
    pub(crate) fn saved_view_display(&self, id: &str) -> Result<PlanDisplay, OrchestratorError> {
        let project = self.current_project()?;
        self.view_sessions
            .display(&project.snapshot, id, &project.id_aliases)
            .map_err(|error| kernel_error(project.snapshot.root(), error))
    }
}
