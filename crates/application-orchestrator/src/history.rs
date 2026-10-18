//! The history of the open project: its Undo Steps for Rückgängig and Wiederholen, in
//! memory only, as long as the project is open (ADR 0005). It survives every reload of the
//! project after a change; creating, opening and closing a project empty it.

use project_kernel::ProjectChange;

/// Most Undo Steps kept; with one more, the oldest falls out.
const MAX_UNDO_STEPS: usize = 100;

/// Rückgängig or Wiederholen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    Undo,
    Redo,
}

/// An accepted change: its name for the UI and the two changes of the Project Kernel that
/// take it back and apply it again.
pub(crate) struct UndoStep {
    name: &'static str,
    undo: ProjectChange,
    redo: ProjectChange,
}

impl UndoStep {
    /// The change of the kernel that goes one step in `direction`.
    pub(crate) fn change(&self, direction: Direction) -> &ProjectChange {
        match direction {
            Direction::Undo => &self.undo,
            Direction::Redo => &self.redo,
        }
    }
}

/// Both stacks, the latest step of each last.
#[derive(Default)]
pub(crate) struct History {
    undo: Vec<UndoStep>,
    redo: Vec<UndoStep>,
}

impl History {
    /// Puts an accepted change on top for Rückgängig, as `name` with the kernel's changes
    /// `undo` and `redo`, and empties Wiederholen, which would now apply to another state.
    /// Beyond [`MAX_UNDO_STEPS`] the oldest step falls out.
    pub(crate) fn record(&mut self, name: &'static str, undo: ProjectChange, redo: ProjectChange) {
        self.undo.push(UndoStep { name, undo, redo });
        if self.undo.len() > MAX_UNDO_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// The step the next Rückgängig or Wiederholen applies.
    pub(crate) fn next(&self, direction: Direction) -> Option<&UndoStep> {
        self.stack(direction).last()
    }

    /// The name of [`Self::next`].
    pub(crate) fn next_name(&self, direction: Direction) -> Option<&'static str> {
        self.next(direction).map(|step| step.name)
    }

    /// Moves the step that went in `direction` to the other stack.
    pub(crate) fn stepped(&mut self, direction: Direction) {
        let (from, to) = match direction {
            Direction::Undo => (&mut self.undo, &mut self.redo),
            Direction::Redo => (&mut self.redo, &mut self.undo),
        };
        to.extend(from.pop());
    }

    /// Empties both stacks.
    pub(crate) fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    fn stack(&self, direction: Direction) -> &[UndoStep] {
        match direction {
            Direction::Undo => &self.undo,
            Direction::Redo => &self.redo,
        }
    }
}
