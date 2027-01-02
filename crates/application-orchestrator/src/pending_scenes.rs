//! What the App does not show is computed after the answer (#667, ADR 0024). With
//! [`Orchestrator::set_later_drawing`] the answer to opening or to a change has the floor plans
//! shown, as [`Orchestrator::show_plans`] told them, and what is still in memory; the rest is
//! named as `ProjectState.pending`. [`Orchestrator::draw_pending`] brings it piece by piece, each
//! as a [`DisplayChange`] of the state that went out last, so that a command of the user comes
//! between two of them and a piece for an older state is recognized by its `based_on`.
//!
//! A floor plan does not wait for bodies: its pieces come from the parameters. A component the
//! engine rejects only now leaves the floor plans with the bodies, and its geometry hint comes.
//! At the end the state is the one computed at once, which is what the orchestrator does by
//! default.

use std::time::Duration;

use project_kernel::{ProjectSnapshot, Storey};

use crate::scene::{Asked, PendingScenes, ProjectScenes, ScenePlace};
use crate::{DisplayChange, OpenProject, Orchestrator, OrchestratorError};

/// About how long [`Orchestrator::draw_pending`] builds bodies: a command that comes meanwhile
/// waits no longer, but for a single body that takes more.
const BODY_STEP: Duration = Duration::from_millis(50);

/// What is computed after the answer, and what the App shows.
#[derive(Default)]
pub(crate) struct LaterDrawing {
    /// Whether anything is; otherwise everything is computed at once.
    on: bool,
    /// What the App shows; `None` until it says so for the open project.
    shown: Option<Shown>,
    /// The Saved Views opened since, which are shown beside that.
    opened: Vec<String>,
}

/// What the App shows of the open project.
struct Shown {
    /// The floor plans of the active tabs and what shows through them.
    places: Vec<ScenePlace>,
    /// Whether a 3D view is visible.
    model: bool,
}

/// What [`Orchestrator::draw_pending`] computes next.
enum NextStep {
    Plan(ScenePlace),
    Bodies,
}

impl LaterDrawing {
    /// The floor plans of `snapshot` computed for the answer; `None` for everything.
    pub(crate) fn plans_now(&self, snapshot: &ProjectSnapshot) -> Option<Vec<ScenePlace>> {
        self.on.then(|| self.places(snapshot))
    }

    /// The floor plans of `snapshot` the App shows, with the Saved Views opened since it said so.
    fn places(&self, snapshot: &ProjectSnapshot) -> Vec<ScenePlace> {
        let mut places = self.places_told(snapshot);
        for id in &self.opened {
            places.push(ScenePlace::View(id.clone()));
            places.push(ScenePlace::BelowView(id.clone()));
        }
        places
    }

    /// The floor plans of `snapshot` the App said it shows. Where it has not said so yet, or
    /// nothing it named is there any more, those it begins with: the Storey at elevation 0, else
    /// the lowest, with what shows through.
    fn places_told(&self, snapshot: &ProjectSnapshot) -> Vec<ScenePlace> {
        let exists = |place: &ScenePlace| match place {
            ScenePlace::Storey(id) | ScenePlace::BelowStorey(id) => {
                snapshot.storeys().iter().any(|storey| storey.id() == id)
            }
            ScenePlace::View(id) | ScenePlace::BelowView(id) => {
                snapshot.saved_views().iter().any(|view| view.id() == id)
            }
        };
        match &self.shown {
            Some(shown) if shown.places.is_empty() || shown.places.iter().any(exists) => {
                shown.places.clone()
            }
            _ => first_storey(snapshot.storeys())
                .map(|storey| {
                    let id = storey.id().to_string();
                    vec![ScenePlace::Storey(id.clone()), ScenePlace::BelowStorey(id)]
                })
                .unwrap_or_default(),
        }
    }

    /// The Saved View `id` is opened and so shown, beside what is shown already, until the App says
    /// more.
    pub(crate) fn show_view(&mut self, id: &str) {
        if !self.opened.iter().any(|opened| opened == id) {
            self.opened.push(id.to_string());
        }
    }

    /// Forgets what is shown, when the project is closed or another one is opened.
    pub(crate) fn forget_shown(&mut self) {
        self.shown = None;
        self.opened.clear();
    }

    /// What of the `pending` of `scenes` of `snapshot` comes next: a floor plan shown, the bodies
    /// if 3D is visible, the floor plan nearest to those shown, then the bodies in any case.
    fn next_step(
        &self,
        snapshot: &ProjectSnapshot,
        scenes: &ProjectScenes,
        pending: &PendingScenes,
    ) -> NextStep {
        let storeys = snapshot.storeys();
        let storey_of = |place: &ScenePlace| scenes.at(place).map(|scene| &scene.storey_id[..]);
        let shown: Vec<ScenePlace> = self
            .places(snapshot)
            .iter()
            .filter_map(|place| {
                place.with_scene(
                    storeys,
                    |id| storey_of(&ScenePlace::View(id.to_string())),
                    |place| scenes.at(place).is_some(),
                )
            })
            .collect();
        if let Some(place) = shown.iter().find(|place| pending.plans.contains(place)) {
            return NextStep::Plan(place.clone());
        }
        let model_shown = self.shown.as_ref().is_some_and(|shown| shown.model);
        if pending.model && model_shown {
            return NextStep::Bodies;
        }
        // How many Storeys lie between, from the lowest to the highest.
        let mut in_order: Vec<&Storey> = storeys.iter().collect();
        in_order.sort_by(|a, b| a.elevation().total_cmp(&b.elevation()));
        let level = |place: &ScenePlace| {
            let id = storey_of(place)?;
            in_order.iter().position(|storey| storey.id() == id)
        };
        let levels: Vec<usize> = shown.iter().filter_map(level).collect();
        let distance = |place: &&ScenePlace| {
            let level = level(place)?;
            levels.iter().map(|shown| shown.abs_diff(level)).min()
        };
        match pending.plans.iter().min_by_key(distance) {
            Some(place) => NextStep::Plan(place.clone()),
            None => NextStep::Bodies,
        }
    }
}

impl Orchestrator {
    /// Whether what the App does not show is computed only with [`Self::draw_pending`], from the
    /// next answer on. Off by default: every answer then is complete.
    pub fn set_later_drawing(&mut self, on: bool) {
        self.later_drawing.on = on;
    }

    /// Tells what the App shows now: `places` are the floor plans of the active tabs and what shows
    /// through them, `model` says whether a 3D view is visible. What shows through names its place
    /// also where the state has no scene of its own for it. Nothing is computed here. An error
    /// means there is no open project.
    pub fn show_plans(
        &mut self,
        places: Vec<ScenePlace>,
        model: bool,
    ) -> Result<(), OrchestratorError> {
        self.current_project()?;
        self.later_drawing.shown = Some(Shown { places, model });
        self.later_drawing.opened.clear();
        Ok(())
    }

    /// Computes the next piece of `ProjectState.pending`: a floor plan shown, else the bodies if 3D
    /// is visible, else the floor plan nearest to those shown, else the bodies. Bodies come in
    /// short steps and their scenes with the last one; until then nothing is drawn otherwise, only
    /// `pending.bodies` falls. With nothing missing nothing changes. An error means there is no
    /// open project.
    pub fn draw_pending(&mut self) -> Result<DisplayChange, OrchestratorError> {
        let mut project = self
            .open_project
            .take()
            .ok_or(OrchestratorError::NoOpenProject)?;
        let before = self.draw_next_piece(&mut project);
        self.open_project = Some(project);
        match before {
            // What an AI preview shows of the project it has from the complete scenes already.
            Some(before) => self.display_change(&before),
            None => self.unchanged_display(),
        }
    }

    /// Draws the next piece of what is pending of `project`, and gives its scenes before; `None` if
    /// nothing is drawn otherwise, as nothing is pending or bodies are still missing.
    fn draw_next_piece(&mut self, project: &mut OpenProject) -> Option<ProjectScenes> {
        let scenes = &mut project.scenes;
        let pending = scenes.pending.as_ref()?;
        let next = self
            .later_drawing
            .next_step(&project.snapshot, scenes, pending);
        let places = match next {
            NextStep::Plan(place) => vec![place],
            NextStep::Bodies => {
                let missing = self.mesh_cache.build_missing(
                    self.scene_tools.engine.as_ref(),
                    &self.scene_tools.mesh_store,
                    &self.profiler,
                    BODY_STEP,
                );
                if missing > 0 {
                    if let Some(pending) = &mut scenes.pending {
                        pending.bodies = missing as u32;
                    }
                    return None;
                }
                Vec::new()
            }
        };
        let drawn = self.drawn_as_asked(project, Asked::Plans(&places));
        Some(std::mem::replace(&mut project.scenes, drawn))
    }

    /// The scenes of the open project with all that is pending, for what needs them complete at
    /// once: the preview of an AI Change Set and the comparison in 3D. `None` if nothing is
    /// pending, or without an open project. The project keeps its scenes, as the UI gets what is
    /// pending with [`Self::draw_pending`]; what was built now it then finds in memory.
    pub(crate) fn complete_scenes(&mut self) -> Option<ProjectScenes> {
        let project = self.open_project.take()?;
        let complete = project
            .scenes
            .pending
            .is_some()
            .then(|| self.drawn_as_asked(&project, Asked::Everything));
        self.open_project = Some(project);
        complete
    }
}

/// The Storey the App shows first: the Erdgeschoss at elevation 0, else the lowest.
fn first_storey(storeys: &[Storey]) -> Option<&Storey> {
    storeys
        .iter()
        .find(|storey| storey.elevation() == 0.0)
        .or_else(|| {
            storeys
                .iter()
                .min_by(|a, b| a.elevation().total_cmp(&b.elevation()))
        })
}
