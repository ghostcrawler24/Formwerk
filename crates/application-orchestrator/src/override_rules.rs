//! The Override-Regeln of the floor plan (#590): which rules of the project draw, and in which
//! order. They are named entries in `cad/override-rules.json` (see `override_rules.rs` of the
//! kernel), each a Criteria Set with a look for what it hits. Like the Umbau-Filter
//! (`renovation_filter.rs`) the choice holds for the session and not in the project: it writes
//! nothing, is no Undo Step and ends when a project is opened or closed; without a choice no
//! rule draws. A Saved View (#593) will keep it. How a rule changes the drawing is in
//! `scene/appearance.rs`, what it hides in `scene/visibility.rs`.

use std::collections::BTreeSet;

use crate::scene::OverrideDisplay;
use crate::{Orchestrator, OrchestratorError, ProjectState};

impl Orchestrator {
    /// Draws every floor plan with the Override-Regeln `rule_ids` of the project (#590), in
    /// this order: where two rules say something different of the same component, the later one
    /// wins, field by field. None draws without rules; an ID the project does not have is passed
    /// over, one named twice counts where it stands first. Only the scenes change: nothing is
    /// written and there is no Undo Step. The choice holds through every change until another
    /// one, so a changed rule or Criteria Set shows in the next state at once.
    pub fn choose_override_rules(
        &mut self,
        rule_ids: &[String],
    ) -> Result<ProjectState, OrchestratorError> {
        if self.open_project.is_none() {
            return Err(OrchestratorError::NoOpenProject);
        }
        let mut seen = BTreeSet::new();
        self.override_rules = rule_ids
            .iter()
            .filter(|id| seen.insert(id.as_str()))
            .cloned()
            .collect();
        self.redraw()
    }

    /// What the Override-Regeln of the session and the View Overrides do, see
    /// [`OverrideDisplay`]; nothing without an open project. A view of another state (a commit, a
    /// branch) is drawn with the same rules.
    pub(crate) fn override_display(&self) -> OverrideDisplay {
        self.open_project
            .as_ref()
            .map_or_else(OverrideDisplay::default, |open| {
                OverrideDisplay::of(&open.snapshot, &self.override_rules, &open.id_aliases)
            })
    }
}
