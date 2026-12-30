import type { ProjectSavedView, ProjectState } from "../backend/BackendClient";
import { useBackend, useLockReason } from "../backend/BackendContext";
import { useAction } from "../layout/contract";
import { SymbolButton } from "../layout/SymbolButton";
import { UnsavedMark } from "../layout/UnsavedMark";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { ChangeHandler } from "./Changes";
import "./SavedViewSaving.css";

const SAVE = "Saved View speichern";
const RESET = "Saved View zurücksetzen";

/**
 * Where the answers of the backend go: of „Speichern“ to `handleChange`, of „Zurücksetzen“ the
 * new state to `onChanged` and the message of an error to `notify`.
 */
export interface SavedViewAnswers {
  readonly handleChange: ChangeHandler;
  readonly onChanged: (state: ProjectState) => void;
  readonly notify: (message: string) => void;
}

/**
 * „Ändern heißt speichern“ (#581): saves and resets everything unsaved of `savedView`, whatever
 * its settings are; `null` for a tab that shows none. `impossible` says why there is nothing to
 * do. The one place for the head of its tab, the Navigator and the commands.
 */
function useSaving(
  savedView: ProjectSavedView | null,
  { handleChange, onChanged, notify }: SavedViewAnswers,
) {
  const backend = useBackend();
  const impossible =
    savedView === null
      ? "Der gezeigte Tab ist keine Saved View"
      : savedView.unsaved
        ? null
        : "Nichts ist ungespeichert";
  const save = async () => {
    if (savedView?.unsaved === true) {
      handleChange(await backend.saveSavedView(savedView.id));
    }
  };
  const reset = async () => {
    if (savedView?.unsaved === true) {
      const result = await backend.resetSavedView(savedView.id);
      if (result.status === "ok") {
        onChanged(result.data);
      } else {
        notify(result.error.message);
      }
    }
  };
  return { impossible, save: () => void save(), reset: () => void reset() };
}

/**
 * The part of the head of a tab ({@link ViewHead}) that belongs to its Saved View, also beside
 * its settings in the Navigator (#583): the buttons
 * „Saved View speichern“ and „Saved View zurücksetzen“, greyed out while nothing is unsaved,
 * and „Ungespeichert“ while something is; `narrow`, in the Navigator, only its sign.
 */
export function SavedViewHead({
  savedView,
  narrow = false,
  ...answers
}: { savedView: ProjectSavedView; narrow?: boolean } & SavedViewAnswers) {
  const { impossible, save, reset } = useSaving(savedView, answers);
  const locked = useLockReason();
  return (
    <div className="saved-view-saving" role="group" aria-label="Saved View">
      <SymbolButton
        icon="save"
        name={SAVE}
        shortcut="Strg+S"
        size={16}
        className="btn view-head-symbol"
        impossible={locked ?? impossible}
        onClick={save}
      />
      <SymbolButton
        icon="reset"
        name={RESET}
        size={16}
        className="btn view-head-symbol"
        impossible={locked ?? impossible}
        onClick={reset}
      />
      {savedView.unsaved ? (
        <span className="saved-view-unsaved">{narrow ? <UnsavedMark /> : "Ungespeichert"}</span>
      ) : null}
    </div>
  );
}

/**
 * Offers „Saved View speichern“, also with Strg+S, and „Saved View zurücksetzen“ in the menu
 * „Projekt“ for `savedView`, the one of the tab shown, or `null`. Strg+S never saves the page of
 * the web view.
 */
export function useSavedViewActions(
  savedView: ProjectSavedView | null,
  answers: SavedViewAnswers,
): void {
  const { impossible, save, reset } = useSaving(savedView, answers);
  const reason = impossible === null ? "" : `: ${impossible}`;
  useAction({
    id: "save-saved-view",
    label: SAVE,
    title: `${SAVE}${reason} (Strg+S)`,
    menu: "project",
    icon: "save",
    changesProject: true,
    disabled: impossible !== null,
    run: save,
  });
  useAction({
    id: "reset-saved-view",
    label: RESET,
    title: `${RESET}${reason}`,
    menu: "project",
    icon: "reset",
    changesProject: true,
    disabled: impossible !== null,
    run: reset,
  });
  useShortcuts({ "Ctrl+S": save });
}
