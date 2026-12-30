import type { BackendClient, ChangeResult, ErrorMessage, Result } from "../backend/BackendClient";
import { useBackend, useBackendActivity } from "../backend/BackendContext";
import { useAction } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import { refused, type ChangeHandler } from "./Changes";

/**
 * Offers Rückgängig and Wiederholen of the open project while the calling component is
 * mounted: as the actions „Rückgängig“ and „Wiederholen“, which belong to the project, not
 * to a tab, and as Strg+Z and Strg+Shift+Z (see {@link useShortcuts}, so not in an input
 * field or a dialog, where Strg+Z stays the field's own). `undo` and `redo` are the names
 * of the next Undo Steps from the project state, e.g. „Wand anlegen“; an action without a
 * step is greyed out, its title names the step otherwise, e.g. „Rückgängig: Wand anlegen
 * (Strg+Z)“. A key always asks the backend, which answers without a step with its message.
 *
 * „Rückgängig“ has every Undo Step `undoSteps` (newest first) as its `items`: an entry
 * takes back its step and all newer ones, as many single Rückgängig one after the other;
 * it stops at the first step the backend does not accept and gives its message. The steps
 * taken back are then next for Wiederholen, one by one.
 *
 * Each Rückgängig and Wiederholen first calls `onStep`, so the views drop an input they
 * have begun; then the answer of the backend goes to `handleChange`, which shows the
 * message of a blocked step (also a file changed outside Formwerk) or of an error.
 */
export function useHistoryActions({
  undo,
  undoSteps,
  redo,
  onStep,
  handleChange,
}: {
  undo: string | null;
  undoSteps: readonly string[];
  redo: string | null;
  onStep: () => void;
  handleChange: ChangeHandler;
}): void {
  const backend = useBackend();
  const activity = useBackendActivity();

  async function step(change: () => Promise<Result<ChangeResult, ErrorMessage>>) {
    if (refused(activity.refusal(), handleChange)) {
      return;
    }
    onStep();
    handleChange(await change());
  }
  const undoStep = () => void step(() => backend.undo());

  /**
   * Rückgängig `count` times, so that the history ends below the step `count`. Only the
   * last answer goes to `handleChange`; after an error, the state of the last step taken
   * back goes there first, so the views show what the backend now has. The steps are one in the
   * order of the user: a change sent meanwhile comes after the last of them.
   */
  const undoTimes = (count: number) => activity.inOrder((inTurn) => undoSeveral(inTurn, count));
  async function undoSeveral(inTurn: BackendClient, count: number) {
    onStep();
    let last: Result<ChangeResult, ErrorMessage> | null = null;
    for (let taken = 0; taken < count; taken += 1) {
      const result = await inTurn.undo();
      if (result.status === "error" && last !== null) {
        handleChange(last);
      }
      last = result;
      if (result.status !== "ok" || result.data.status !== "accepted") {
        break;
      }
    }
    if (last !== null) {
      handleChange(last);
    }
  }
  const redoStep = () => void step(() => backend.redo());

  useAction({
    id: "undo",
    icon: "undo",
    label: "Rückgängig",
    title: title("Rückgängig", undo, "Strg+Z"),
    disabled: undo === null,
    changesProject: true,
    itemsLabel: "Rückgängig-Verlauf",
    items: undoSteps.map((name, index) => ({
      id: `undo-${index + 1}`,
      label: name,
      run: () => void undoTimes(index + 1),
    })),
    run: undoStep,
  });
  useAction({
    id: "redo",
    icon: "redo",
    label: "Wiederholen",
    title: title("Wiederholen", redo, "Strg+Shift+Z"),
    disabled: redo === null,
    changesProject: true,
    run: redoStep,
  });
  useShortcuts({ "Ctrl+Z": undoStep, "Ctrl+Shift+Z": redoStep });
}

/** E.g. „Rückgängig: Wand anlegen (Strg+Z)“, without a step „Rückgängig (Strg+Z)“. */
function title(label: string, step: string | null, keys: string): string {
  return step === null ? `${label} (${keys})` : `${label}: ${step} (${keys})`;
}
