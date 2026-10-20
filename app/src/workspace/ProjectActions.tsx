import { useAttributeActions } from "./AttributeEditor";
import type { ChangeHandler } from "./Changes";
import { useHistoryActions } from "./History";
import { useModelCommitAction } from "./ModelCommitDialog";
import { useProjectSettingsAction } from "./ProjectSettingsDialog";
import { useStoreysAction } from "./StoreysDialog";
import { useThreeDAction } from "./ThreeDView";

/**
 * The actions of the open project itself, not of a tab, offered through the layout
 * contract while it is mounted, so that a later shell can show them elsewhere: „Rückgängig“
 * and „Wiederholen“ with the names of the next Undo Steps `undo` and `redo` (see
 * {@link useHistoryActions}, which gets `onHistoryStep` and `handleChange`), „Model Commit“,
 * „Projekt-Einstellungen“ and „Geschosse“ (both of the menu „Projekt“), the attribute
 * editors (menu „Attribute“) and „3D“. It shows nothing itself.
 */
export function ProjectActions({
  undo,
  redo,
  onHistoryStep,
  handleChange,
}: {
  undo: string | null;
  redo: string | null;
  onHistoryStep: () => void;
  handleChange: ChangeHandler;
}): null {
  useHistoryActions({ undo, redo, onStep: onHistoryStep, handleChange });
  useModelCommitAction();
  useProjectSettingsAction();
  useStoreysAction();
  useAttributeActions();
  useThreeDAction();
  return null;
}
