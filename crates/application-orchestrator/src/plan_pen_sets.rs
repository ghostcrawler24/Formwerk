//! The Pen Set of each floor plan (#185): which Pen Set the scene of a Storey is drawn with.
//! The choice holds for the session, not in the project: it writes nothing and is no Undo
//! Step, and it ends when a project is opened or closed. Without one, and for a Pen Set the
//! project does not have (any more), a floor plan shows the first Pen Set of
//! `cad/pen-sets.json`. With Saved Views (M14) the view chooses it.

use std::collections::HashMap;

use project_kernel::{CadAttributeKind, ProjectSnapshot};

use crate::progress::Progress;
use crate::state_scene::StatePainter;
use crate::{Orchestrator, OrchestratorError, ProjectState};

/// The Pen Set chosen for the floor plan of each Storey, by the ID of the Storey.
#[derive(Debug, Default)]
pub(crate) struct PlanPenSets {
    chosen: HashMap<String, String>,
}

impl PlanPenSets {
    /// ID of the Pen Set of `snapshot` the floor plan of the Storey `storey_id` is drawn
    /// with: the one chosen for it if the project has it, else the first; `None` without a
    /// Pen Set.
    pub(crate) fn of<'s>(&self, snapshot: &'s ProjectSnapshot, storey_id: &str) -> Option<&'s str> {
        let mut pen_sets = snapshot
            .cad_attributes()
            .iter()
            .filter(|entry| entry.kind() == CadAttributeKind::PenSet)
            .map(|entry| entry.id());
        let first = pen_sets.clone().next();
        match self.chosen.get(storey_id) {
            Some(chosen) => pen_sets.find(|id| id == chosen).or(first),
            None => first,
        }
    }

    /// Forgets every choice, e.g. when a project is opened.
    pub(crate) fn clear(&mut self) {
        self.chosen.clear();
    }
}

impl Orchestrator {
    /// Draws the floor plan of the Storey `storey_id` with the Pen Set `pen_set_id`, with
    /// `None` with the first one again (#185). Only the scene changes: its pens are those of
    /// that Pen Set, without the engine; nothing is written and there is no Undo Step. The
    /// choice holds through every change until another one, and a changed pen of the Pen
    /// Set shows in the next state at once.
    pub fn choose_plan_pen_set(
        &mut self,
        storey_id: &str,
        pen_set_id: Option<&str>,
    ) -> Result<ProjectState, OrchestratorError> {
        let project = self
            .open_project
            .as_mut()
            .ok_or(OrchestratorError::NoOpenProject)?;
        let hidden_statuses = project_kernel::hidden_renovation_statuses(
            &project.snapshot,
            self.renovation_filter.as_deref(),
        );
        let options = project_kernel::model_view_settings(
            &project.snapshot,
            self.model_view_options.as_deref(),
        );
        match pen_set_id {
            Some(id) => {
                self.plan_pen_sets
                    .chosen
                    .insert(storey_id.to_string(), id.to_string());
            }
            None => {
                self.plan_pen_sets.chosen.remove(storey_id);
            }
        }
        project.scenes = self.mesh_cache.scenes(
            &StatePainter {
                engine: self.geometry_engine.as_ref(),
                sources: &self.component_sources,
                pen_sets: &self.plan_pen_sets,
                hidden_statuses,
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
}
