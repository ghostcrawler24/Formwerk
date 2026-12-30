//! Full Access (#222): the valid entries of an AI Change Set are applied in order through
//! „Änderung anwenden“ with the Herkunft KI, together one Undo Step „KI: <Auftrag gekürzt>“.
//! The kernel gives each change its own Rückgängig and Wiederholen; they are joined into one
//! per direction, so one Rückgängig takes the whole set back. In a branch each entry creates
//! the Branch IDs its check gave it (#462).

use std::path::PathBuf;

use project_kernel::{ChangeStatus, ProjectChange, RecordRestoration};

use super::OrderStep;
use super::change_set::{ChangeSet, EntryCheck, blocked};
use super::provenance::OrderRecord;
use crate::projects::kernel_error;
use crate::{Orchestrator, OrchestratorError};

/// Most characters of the order in the name of its Undo Step.
const STEP_NAME_LENGTH: usize = 40;

impl Orchestrator {
    /// Applies the valid entries of `set` to the open project in order, each checked again
    /// on the project as it is now, with the components the user allowed once (#226): one
    /// the kernel blocks now, or refuses, becomes blocked with its message. The entries
    /// applied are one Undo Step of the order `record`, named after it; then the state after
    /// them becomes the open one. Returns whether a file changed.
    pub(crate) fn apply_ai_change_set(
        &mut self,
        set: &mut ChangeSet,
        record: &OrderRecord,
    ) -> Result<bool, OrchestratorError> {
        let valid: Vec<usize> = (0..set.entries().len())
            .filter(|&index| set.entries()[index].is_valid())
            .collect();
        Ok(self.apply_ai_entries(set, &valid, record)?.changed)
    }

    /// Applies the valid ones of the entries `which` of `set` in their order, as
    /// [`Self::apply_ai_change_set`] does with all (Approval, #223: those the user accepts in
    /// one decision): one Undo Step. The project is loaded once, before the first entry; each
    /// further one goes on the state after the one before (#499).
    pub(crate) fn apply_ai_entries(
        &mut self,
        set: &mut ChangeSet,
        which: &[usize],
        record: &OrderRecord,
    ) -> Result<AppliedEntries, OrchestratorError> {
        let folder = self.open_folder()?;
        let before = self.current_project()?.snapshot.clone();
        let source = set.source();
        let mut disk = self
            .load_for_change(&folder)
            .map_err(|error| kernel_error(&folder, error))?;
        let mut undo = Vec::new();
        let mut redo = Vec::new();
        let mut applied = Vec::new();
        for &index in which {
            if !set.entries()[index].is_valid() {
                continue;
            }
            let change = self
                .state_of_disk(&mut disk)
                .map_err(|error| EntryCheck::Invalid {
                    message: error.to_string(),
                })
                .and_then(|on_disk| set.change_for(index, on_disk));
            let change = match change {
                Ok(change) => change,
                Err(check) => {
                    set.refused(index, check);
                    continue;
                }
            };
            let random_parts = &set.entries()[index].random_parts;
            match self.apply_to_disk(&mut disk, &change, &source, random_parts) {
                Ok(outcome) if outcome.status() == ChangeStatus::Accepted => {
                    if let (
                        Some(ProjectChange::RestoreRecords(undone)),
                        Some(ProjectChange::RestoreRecords(redone)),
                    ) = (outcome.undo(), outcome.redo())
                    {
                        undo.push(undone.clone());
                        redo.push(redone.clone());
                    }
                    applied.push((index, outcome.entries().to_vec()));
                }
                Ok(outcome) => set.refused(index, blocked(&outcome)),
                Err(error) => set.refused(
                    index,
                    EntryCheck::Invalid {
                        message: error.to_string(),
                    },
                ),
            }
        }
        let (undo, redo) = (joined(&undo, Joined::Undo), joined(&redo, Joined::Redo));
        let changed = !undo.is_empty();
        let indices: Vec<usize> = applied.iter().map(|(index, _)| *index).collect();
        if changed {
            let place = record.place.as_ref();
            self.history.record(
                &step_name(&record.request),
                ProjectChange::RestoreRecords(undo),
                ProjectChange::RestoreRecords(redo),
                place.map(|place| OrderStep::new(place, &indices)),
            );
        }
        self.adopt(disk)?;
        // The Change Entries as applied, named by the project now or, if deleted, before.
        let after = &self.current_project()?.snapshot;
        for (index, applied) in applied {
            set.applied(index, applied, &[after, &before]);
        }
        Ok(AppliedEntries {
            applied: indices,
            changed,
        })
    }
}

/// What applying entries of an AI Change Set did.
pub(crate) struct AppliedEntries {
    /// The entries applied, by index; the others of those asked for are blocked now.
    pub(crate) applied: Vec<usize>,
    /// Whether a file changed.
    pub(crate) changed: bool,
}

/// Which way restorations are joined.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Joined {
    Undo,
    Redo,
}

/// The restorations `parts` of changes applied in order, joined into one per record:
/// Rückgängig expects the text after the last change and restores the one before the
/// first, Wiederholen the other way round. A record the changes leave as it was is left out.
fn joined(parts: &[Vec<RecordRestoration>], direction: Joined) -> Vec<RecordRestoration> {
    let mut paths: Vec<PathBuf> = Vec::new();
    for restoration in parts.iter().flatten() {
        if !paths.contains(&restoration.path) {
            paths.push(restoration.path.clone());
        }
    }
    paths
        .into_iter()
        .filter_map(|path| {
            let mut touching = parts.iter().flatten().filter(|part| part.path == path);
            let first = touching.next()?;
            let last = touching.next_back().unwrap_or(first);
            let (expected, target) = match direction {
                Joined::Undo => (last.expected.clone(), first.target.clone()),
                Joined::Redo => (first.expected.clone(), last.target.clone()),
            };
            (expected != target).then_some(RecordRestoration {
                path,
                expected,
                target,
            })
        })
        .collect()
}

/// The name of the Undo Step of an order: „KI: “ and its text on one line, cut after
/// [`STEP_NAME_LENGTH`] characters with „…“.
fn step_name(order_text: &str) -> String {
    let text = order_text.split_whitespace().collect::<Vec<_>>().join(" ");
    let shortened = if text.chars().count() > STEP_NAME_LENGTH {
        let cut: String = text.chars().take(STEP_NAME_LENGTH - 1).collect();
        format!("{}…", cut.trim_end())
    } else {
        text
    };
    format!("KI: {shortened}")
}
