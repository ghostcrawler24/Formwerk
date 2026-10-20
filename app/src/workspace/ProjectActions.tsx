import type { ChangeHandler } from "./Changes";
import { useHistoryActions } from "./History";
import { useModelCommitAction } from "./ModelCommitDialog";
import { useStoreysAction } from "./StoreysDialog";

/**
 * The actions of the open project itself, not of a tab, offered through the layout
 * contract while it is mounted, so that a later shell can show them elsewhere: „Rückgängig“
 * and „Wiederholen“ with the names of the Undo Steps `undoSteps` (newest first) and of the
 * next one `redo` (see {@link useHistoryActions}, which gets `onHistoryStep` and
 * `handleChange`), „Model Commit“ and „Geschosse“. It shows nothing itself.
 */
export function ProjectActions({
  undoSteps,
  redo,
  onHistoryStep,
  handleChange,
}: {
  undoSteps: readonly string[];
  redo: string | null;
  onHistoryStep: () => void;
  handleChange: ChangeHandler;
}): null {
  useHistoryActions({ undoSteps, redo, onStep: onHistoryStep, handleChange });
  useModelCommitAction();
  useStoreysAction();
  return null;
}
