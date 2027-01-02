//! The answer to another setting of a view (#666, ADR 0024): Pen Set, Umbau-Filter, options,
//! Override-Regeln, style, Layer Combination, and the Umbau-Filter of 3D. None of them changes the
//! project, so the answer is not its whole state but what is drawn otherwise: the tables, the
//! colours and what is shown, with the data of a component only where the UI lacks it.
//!
//! The UI puts it into the state it has (`app/src/backend/DisplayChange.ts`), which then is the
//! one [`Orchestrator::project_state`] gives. Whether it is the state the change was made for, the
//! UI sees by the `sceneRevision` (`based_on`, `known_since`), e.g. while a Pull answers beside.
//! What of the scenes was not computed yet comes as such a change too (#667, `pending_scenes.rs`).

use serde::Serialize;

use crate::profile::Stage;
use crate::scene::{KnownComponents, ProjectScenes};
use crate::state::{renovation_filter_of, storeys_of, views_of};
use crate::{
    GeometryHint, ModelDisplay, Orchestrator, OrchestratorError, PendingScenes, ProjectSavedView,
    ProjectStorey, ProjectView, SceneDisplay, ScenePlace,
};

/// What is drawn otherwise since the last answer with a state of the project, and what the views
/// are shown with now.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DisplayChange {
    /// The `sceneRevision` of the state with this change.
    pub scene_revision: u32,
    /// The `sceneRevision` of the state it changes: a UI that has another one cannot use it and
    /// reads the whole state.
    pub based_on: u32,
    /// The `sceneRevision` of the whole `ProjectState` that went out last. What the UI knows of
    /// the components is what that state has, and what every `DisplayChange` since then named.
    pub known_since: u32,
    /// The floor plans drawn otherwise, in the order of `ProjectState`; all others are as before.
    pub scenes: Vec<SceneDisplay>,
    /// Those that are no longer there: what shows through is the floor plan of its own Storey
    /// again.
    pub gone: Vec<ScenePlace>,
    /// The 3D scene, if it is shown otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub model: Option<ModelDisplay>,
    /// As `ProjectState.pending`, after this change; left out when nothing is missing any more.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub pending: Option<PendingScenes>,
    /// As in `ProjectState`, like the fields below: a Layer Combination can have other joins.
    pub geometry_hints: Vec<GeometryHint>,
    pub storeys: Vec<ProjectStorey>,
    pub views: Vec<ProjectView>,
    pub saved_views: Vec<ProjectSavedView>,
    pub renovation_filter: String,
}

impl Orchestrator {
    /// Draws the open project and the preview of an open AI Change Set anew, as
    /// [`Self::redraw`], and gives only what is drawn otherwise. An error means there is no open
    /// project.
    pub(crate) fn redraw_display(&mut self) -> Result<DisplayChange, OrchestratorError> {
        let mut project = self
            .open_project
            .take()
            .ok_or(OrchestratorError::NoOpenProject)?;
        let drawn = self.drawn(&project);
        let before = std::mem::replace(&mut project.scenes, drawn);
        self.open_project = Some(project);
        self.redraw_ai_preview();
        self.display_change(&before)
    }

    /// What of the open project is drawn otherwise than in the scenes `before`, those that went
    /// out last. An error means there is no open project.
    pub(crate) fn display_change(
        &self,
        before: &ProjectScenes,
    ) -> Result<DisplayChange, OrchestratorError> {
        let project = self.current_project()?;
        self.scene_tools
            .mesh_store
            .project_goes_out(&project.scenes.geometry);
        Ok(self.profiler.time(Stage::State, || {
            let mut known = self.known_components.borrow_mut();
            let known = known.get_or_insert_with(|| KnownComponents::of(before));
            let changed = known.change(before, &project.scenes);
            DisplayChange {
                scene_revision: project.scenes.revision,
                based_on: before.revision,
                known_since: known.since(),
                scenes: changed.scenes,
                gone: changed.gone,
                model: changed.model,
                pending: project.scenes.pending.clone(),
                geometry_hints: project.scenes.geometry_hints.clone(),
                storeys: storeys_of(project, &self.view_sessions),
                views: views_of(project, &self.view_sessions),
                saved_views: self.view_sessions.listed(&project.snapshot),
                renovation_filter: renovation_filter_of(project, self.renovation_filter.as_deref()),
            }
        }))
    }

    /// Nothing is drawn otherwise. An error means there is no open project.
    pub(crate) fn unchanged_display(&self) -> Result<DisplayChange, OrchestratorError> {
        self.display_change(&self.current_project()?.scenes)
    }
}
