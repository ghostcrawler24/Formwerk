import type { ChangeResult, ErrorMessage, ProjectState, Result } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";

/**
 * Offers Rückgängig and Wiederholen of the open project while the calling component is
 * mounted: as the actions „Rückgängig“ and „Wiederholen“, which belong to the project, not
 * to a tab, and as Strg+Z and Strg+Shift+Z (see {@link useShortcuts}, so not in an input
 * field or a dialog, where Strg+Z stays the field's own). `undo` and `redo` are the names
 * of the next Undo Steps from the project state, e.g. „Wand anlegen“; an action without a
 * step is greyed out, its title names the step otherwise, e.g. „Rückgängig: Wand anlegen
 * (Strg+Z)“. A key always asks the backend, which answers without a step with its message.
 *
 * Each Rückgängig and Wiederholen first calls `onStep`, so the views drop an input they
 * have begun; then the project state afterwards goes to `onChanged`. A blocked step (also
 * a file changed outside Formwerk) and an error of the backend go to `notify` with the
 * message of the core.
 */
export function useHistoryActions({
  undo,
  redo,
  onStep,
  onChanged,
  notify,
}: {
  undo: string | null;
  redo: string | null;
  onStep: () => void;
  onChanged: (state: ProjectState) => void;
  notify: (message: string) => void;
}): void {
  const backend = useBackend();

  async function step(change: () => Promise<Result<ChangeResult, ErrorMessage>>) {
    onStep();
    const result = await change();
    if (result.status === "error") {
      notify(result.error.message);
      return;
    }
    onChanged(result.data.state);
    if (result.data.status === "blocked" && result.data.message !== null) {
      notify(result.data.message);
    }
  }
  const undoStep = () => void step(() => backend.undo());
  const redoStep = () => void step(() => backend.redo());

  useAction({
    id: "undo",
    label: "Rückgängig",
    title: title("Rückgängig", undo, "Strg+Z"),
    disabled: undo === null,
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
