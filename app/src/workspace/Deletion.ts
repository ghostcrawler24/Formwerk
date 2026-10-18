import { useRef } from "react";

import { useBackend } from "../backend/BackendContext";
import { useAction } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { ChangeHandler } from "./Changes";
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
 * answer of the backend goes to `handleChange`. Accepted, the selection is empty; blocked
 * or after an error, it stays, since nothing was deleted. While the backend deletes, a
 * second key press does not send the same IDs again.
 */
export function useDeleteAction({
  selection,
  onDelete,
  handleChange,
}: {
  selection: Selection;
  onDelete: () => void;
  handleChange: ChangeHandler;
}): void {
  const backend = useBackend();
  // While the backend deletes.
  const deleting = useRef(false);

  async function deleteObjects(entityIds: string[]): Promise<void> {
    deleting.current = true;
    try {
      if (handleChange(await backend.deleteObjects(entityIds)) === "accepted") {
        selection.clear();
      }
    } finally {
      deleting.current = false;
    }
  }

  const deleteSelection = () => {
    if (selection.ids.size === 0 || deleting.current) {
      return;
    }
    onDelete();
    void deleteObjects([...selection.ids]);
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
