import type { ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { Selection } from "./Selection";

/**
 * „Löschen“ of the `selection` of a view, while the calling component is mounted: as the
 * action „Löschen“, greyed out without a selection, and on Entf and Backspace (see
 * {@link useShortcuts}, so not in an input field or a dialog, and not with Ctrl). It calls
 * `deleteObjects` once with all selected IDs, without asking first, as in ArchiCAD: Strg+Z
 * brings the components back, it is one Undo Step. The core deletes what sits in them
 * through `hostRef` as well.
 *
 * It first calls `onDelete`, so an input begun on the selection (a move) stops. The
 * selection is cleared at once, so a second key press does not delete the same IDs again.
 * The project state afterwards goes to `onChanged`; a blocked deletion and an error of the
 * backend go to `notify` with the message of the core.
 */
export function useDeleteAction({
  selection,
  onDelete,
  onChanged,
  notify,
}: {
  selection: Selection;
  onDelete: () => void;
  onChanged: (state: ProjectState) => void;
  notify: (message: string) => void;
}): void {
  const backend = useBackend();

  async function deleteObjects(entityIds: string[]): Promise<void> {
    const result = await backend.deleteObjects(entityIds);
    if (result.status === "error") {
      notify(result.error.message);
      return;
    }
    onChanged(result.data.state);
    if (result.data.status === "blocked" && result.data.message !== null) {
      notify(result.data.message);
    }
  }

  const deleteSelection = () => {
    if (selection.ids.size === 0) {
      return;
    }
    const entityIds = [...selection.ids];
    onDelete();
    selection.clear();
    void deleteObjects(entityIds);
  };

  useAction({
    id: "delete",
    label: "Löschen",
    title: "Löschen (Entf)",
    disabled: selection.ids.size === 0,
    run: deleteSelection,
  });
  useShortcuts({ Delete: deleteSelection, Backspace: deleteSelection });
}
