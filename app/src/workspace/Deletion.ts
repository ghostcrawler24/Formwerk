import { useBackend } from "../backend/BackendContext";
import { useShortcuts } from "../shortcuts/useShortcuts";
import { doneAtOnce, useChangeAction } from "./ChangeAction";
import type { EditActionContext, EditActionDescription, EditActionInstance } from "./EditActions";

/**
 * The Edit Action „Löschen“, done at once: in the context menu, greyed out without a
 * selection; its keys Entf and Backspace hold under every tool (see {@link useDeleteAction}).
 */
export const DELETE_ACTION: EditActionDescription = {
  id: "delete",
  name: "Löschen",
  icon: "delete",
  shortcut: null,
  kinds: ["wall", "slab", "window", "door", "stair"],
  withoutTool: true,
  hotspots: [],
  contextMenu: true,
  refusal: (selection) => (selection.size === 0 ? "Nichts ausgewählt." : null),
  topbarOrder: 3,
  use: useDeleteAction,
};

/**
 * „Löschen“ of the `selection` of a view, while the calling component is mounted: as the
 * action „Löschen“, greyed out without a selection, and on Entf and Backspace (see
 * {@link useShortcuts}, so not in an input field or a dialog, and not with Ctrl). It calls
 * `deleteObjects` once with all selected IDs, without asking first, as in ArchiCAD: Strg+Z
 * brings the components back, it is one Undo Step. The core deletes what sits in them
 * through `hostRef` as well.
 *
 * It first calls `before`, so an input begun on the selection (a move) stops. The answer of
 * the backend goes to `handleCommand`. Accepted, the selection is empty; blocked or after an
 * error, it stays, since nothing was deleted. While the backend deletes, a second key press
 * does not send the same IDs again. Its start, e.g. from the context menu, deletes as well.
 */
function useDeleteAction({
  selection,
  before,
  handleCommand,
}: EditActionContext): EditActionInstance {
  const backend = useBackend();
  const deleteSelection = useChangeAction({
    action: { id: "delete", icon: DELETE_ACTION.icon, label: "Löschen", title: "Löschen (Entf)" },
    subject: selection.ids.size === 0 ? null : [...selection.ids],
    before,
    send: (entityIds) => backend.deleteObjects(entityIds),
    handleChange: handleCommand,
    after: (status) => {
      if (status === "accepted") {
        selection.clear();
      }
    },
  });
  useShortcuts({ Delete: deleteSelection.run, Backspace: deleteSelection.run });
  return doneAtOnce(deleteSelection.run);
}
