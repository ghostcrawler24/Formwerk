import { useBackend } from "../backend/BackendContext";
import type { ProjectSavedView } from "../backend/BackendClient";
import { createdIds, type ChangeHandler } from "./Changes";
import type { ContextMenuItem } from "./ContextMenu";
import { useRenameSavedViewDialog } from "./RenameSavedViewDialog";

/** Why a Saved View whose View is missing neither opens nor is duplicated. */
export const VIEW_MISSING = "Die View, die sie zeigt, fehlt im Projekt";

/** Of an entry of the Navigator: „Öffnen“, greyed out with the reason `impossible`. */
function openItem(run: () => void, impossible?: string): ContextMenuItem {
  return { id: "open", label: "Öffnen", impossible, run };
}

/**
 * The context menu of a View in the Navigator (#582): it opens, but is not deleted; `reason` says
 * why, e.g. that a floor plan goes with its Storey.
 */
export function viewItems(onOpen: () => void, reason: string): readonly ContextMenuItem[] {
  return [
    openItem(onOpen),
    { id: "delete", label: "Löschen", impossible: reason, run: () => undefined },
  ];
}

/**
 * The context menu of a Saved View in the Navigator (#582): „Öffnen“ with `onOpen`, `null` while
 * its View is missing, „Umbenennen…“ with a dialog, „Duplizieren“ and „Löschen“, each one Undo
 * Step. The answers of the core go to `handleChange`, the ID of a copy to `onCreated`. Its tab
 * follows the state of the project: it takes the new name, and closes with the Saved View.
 */
export function useSavedViewItems(
  handleChange: ChangeHandler,
  onCreated: (id: string) => void,
): (savedView: ProjectSavedView, onOpen: (() => void) | null) => readonly ContextMenuItem[] {
  const backend = useBackend();
  const askForName = useRenameSavedViewDialog(handleChange);
  const duplicate = async (id: string) => {
    const result = await backend.duplicateSavedView(id);
    if (handleChange(result) === "accepted") {
      createdIds(result).forEach(onCreated);
    }
  };
  const remove = async (id: string) => {
    handleChange(await backend.deleteSavedView(id));
  };
  return (savedView, onOpen) => [
    onOpen === null ? openItem(() => undefined, VIEW_MISSING) : openItem(onOpen),
    {
      id: "rename",
      label: "Umbenennen…",
      changesProject: true,
      run: () => askForName(savedView),
    },
    {
      id: "duplicate",
      label: "Duplizieren",
      changesProject: true,
      impossible: onOpen === null ? VIEW_MISSING : undefined,
      run: () => void duplicate(savedView.id),
    },
    {
      id: "delete",
      label: "Löschen",
      changesProject: true,
      run: () => void remove(savedView.id),
    },
  ];
}
