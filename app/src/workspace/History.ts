import type { ChangeResult, ErrorMessage, Result } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { ChangeHandler } from "./Changes";

/**
 * Offers Rückgängig and Wiederholen of the open project while the calling component is
 * mounted: as the actions „Rückgängig“ and „Wiederholen“, which belong to the project, not
 * to a tab, and as Strg+Z and Strg+Shift+Z (see {@link useShortcuts}, so not in an input
 * field or a dialog, where Strg+Z stays the field's own). `undoSteps` names every Undo Step
 * of Rückgängig, the newest first, and `redo` the next one of Wiederholen, from the project
 * state, e.g. „Wand anlegen“; an action without a step is greyed out, its title names the
 * next step otherwise, e.g. „Rückgängig: Wand anlegen (Strg+Z)“. A key always asks the
 * backend, which answers without a step with its message.
 *
 * „Rückgängig“ has the steps as its menu (`Action.menu`), the newest first: an entry takes
 * back its step and all newer ones in one call to the backend, which stops at a step it
 * cannot take back and gives its message. The steps taken back are then next for
 * Wiederholen, one by one.
 *
 * Each Rückgängig and Wiederholen first calls `onStep`, so the views drop an input they
 * have begun; then the answer of the backend goes to `handleChange`, which shows the
 * message of a blocked step (also a file changed outside Formwerk) or of an error.
 */
export function useHistoryActions({
  undoSteps,
  redo,
  onStep,
  handleChange,
}: {
  undoSteps: readonly string[];
  redo: string | null;
  onStep: () => void;
  handleChange: ChangeHandler;
}): void {
  const backend = useBackend();

  async function step(change: () => Promise<Result<ChangeResult, ErrorMessage>>) {
    onStep();
    handleChange(await change());
  }
  const undoStep = () => void step(() => backend.undo());
  const redoStep = () => void step(() => backend.redo());
  const undo = undoSteps[0] ?? null;

  useAction({
    id: "undo",
    label: "Rückgängig",
    title: title("Rückgängig", undo, "Strg+Z"),
    disabled: undo === null,
    menu: undoSteps.map((name, index) => ({
      id: `undo-${index + 1}`,
      label: name,
      run: () => void step(() => backend.undo(index + 1)),
    })),
    run: undoStep,
  });
  useAction({
    id: "redo",
    label: "Wiederholen",
    title: title("Wiederholen", redo, "Strg+Shift+Z"),
    disabled: redo === null,
    run: redoStep,
  });
  useShortcuts({ "Ctrl+Z": undoStep, "Ctrl+Shift+Z": redoStep });
}

/** E.g. „Rückgängig: Wand anlegen (Strg+Z)“, without a step „Rückgängig (Strg+Z)“. */
function title(label: string, step: string | null, keys: string): string {
  return step === null ? `${label} (${keys})` : `${label}: ${step} (${keys})`;
}
