import { useBackend } from "../backend/BackendContext";
import { useShortcuts } from "../shortcuts/useShortcuts";
import { useChangeAction, type ChangeCommand } from "./ChangeAction";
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
 * second key press does not send the same IDs again. Returns the deletion, e.g. for the
 * context menu of the floor plan.
 */
export function useDeleteAction({
  selection,
  onDelete,
  handleChange,
}: {
  selection: Selection;
  onDelete: () => void;
  handleChange: ChangeHandler;
}): ChangeCommand {
  const backend = useBackend();
  const deleteSelection = useChangeAction({
    action: { id: "delete", icon: "delete", label: "Löschen", title: "Löschen (Entf)" },
    subject: selection.ids.size === 0 ? null : [...selection.ids],
    before: onDelete,
    send: (entityIds) => backend.deleteObjects(entityIds),
    handleChange,
    after: (status) => {
      if (status === "accepted") {
        selection.clear();
      }
    },
  });
  useShortcuts({ Delete: deleteSelection.run, Backspace: deleteSelection.run });
  return deleteSelection;
}
