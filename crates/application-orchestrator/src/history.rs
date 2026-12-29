//! The history of the open project: its Undo Steps for Rückgängig and Wiederholen, in
//! memory only, as long as the project is open (ADR 0005). It survives every reload of the
//! project after a change; creating, opening and closing a project empty it.

use project_kernel::ProjectChange;

use crate::ai::OrderStep;

/// Most Undo Steps kept; with one more, the oldest falls out.
const MAX_UNDO_STEPS: usize = 100;

/// Rückgängig or Wiederholen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    Undo,
    Redo,
}

impl Direction {
    /// `undo` for Rückgängig, `redo` for Wiederholen.
    pub(crate) fn pick<T>(self, undo: T, redo: T) -> T {
        match self {
            Self::Undo => undo,
            Self::Redo => redo,
        }
    }

    /// The other direction: where a step goes once it went in this one.
    fn opposite(self) -> Self {
        self.pick(Self::Redo, Self::Undo)
    }
}

/// An accepted change: its name for the UI and the two changes of the Project Kernel that
/// take it back and apply it again. The name is fixed by the operation (e.g. „Wand
/// anlegen“) or, for „Attribute ändern“, given by the caller (e.g. „Layer ändern“, #174).
pub(crate) struct UndoStep {
    name: String,
    undo: ProjectChange,
    redo: ProjectChange,
    /// The order to the AI it belongs to; `None` for a change of the user.
    order: Option<OrderStep>,
}

impl UndoStep {
    /// The change of the kernel that goes one step in `direction`.
    pub(crate) fn change(&self, direction: Direction) -> &ProjectChange {
        direction.pick(&self.undo, &self.redo)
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
    /// Beyond [`MAX_UNDO_STEPS`] the oldest step falls out. `order` is the order to the AI the
    /// change belongs to, if it does.
    pub(crate) fn record(
        &mut self,
        name: &str,
        undo: ProjectChange,
        redo: ProjectChange,
        order: Option<OrderStep>,
    ) {
        self.undo.push(UndoStep {
            name: name.to_string(),
            undo,
            redo,
            order,
        });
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
    pub(crate) fn next_name(&self, direction: Direction) -> Option<&str> {
        self.next(direction).map(|step| step.name.as_str())
    }

    /// The names of the steps in `direction`, the next one first.
    pub(crate) fn names(&self, direction: Direction) -> Vec<String> {
        self.stack(direction)
            .iter()
            .rev()
            .map(|step| step.name.clone())
            .collect()
    }

    /// Moves the step that went in `direction` to the other stack; returns the order to the AI
    /// it belongs to, if it does.
    pub(crate) fn stepped(&mut self, direction: Direction) -> Option<OrderStep> {
        let step = self.stack_mut(direction).pop()?;
        let order = step.order.clone();
        self.stack_mut(direction.opposite()).push(step);
        order
    }

    /// Empties both stacks.
    pub(crate) fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    fn stack(&self, direction: Direction) -> &[UndoStep] {
        direction.pick(&self.undo, &self.redo)
    }

    fn stack_mut(&mut self, direction: Direction) -> &mut Vec<UndoStep> {
        direction.pick(&mut self.undo, &mut self.redo)
    }
}
