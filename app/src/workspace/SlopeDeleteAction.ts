import { useBackend } from "../backend/BackendContext";
import { doneAtOnce } from "./ChangeAction";
import type { EditActionContext, EditActionDescription, EditActionInstance } from "./EditActions";
import { clickedArrow } from "./SlopeArrows";

/**
 * The Edit Action „Löschen“ of a slope arrow (#314), done at once, on the shaft of an arrow
 * of a selected slab (see {@link useSlopeDeleteAction}).
 */
export const SLOPE_DELETE_ACTION: EditActionDescription = {
  id: "slope-delete",
  name: "Löschen",
  icon: "delete",
  shortcut: null,
  kinds: ["slab"],
  hotspots: ["slopeArrow"],
  use: useSlopeDeleteAction,
};

/**
 * „Löschen“ of the slope arrow whose shaft the click that opened the Pet Palette hit (#314):
 * „Gefälle löschen“ through `BackendClient` at once, without asking, as one Undo Step; the
 * slab and the selection stay. Without such a click nothing happens. It first calls `before`,
 * which closes the Pet Palette. The answer of the backend goes to `handleCommand`.
 */
function useSlopeDeleteAction({
  slabs = [],
  before,
  handleCommand,
}: EditActionContext): EditActionInstance {
  const backend = useBackend();
  return doneAtOnce((from) => {
    const arrow = clickedArrow(from, slabs);
    if (arrow === null) {
      return;
    }
    before();
    void backend
      .editSlabSlope({
        slabId: arrow.slabId,
        operation: { kind: "delete", index: arrow.index },
      })
      .then(handleCommand);
  });
}
