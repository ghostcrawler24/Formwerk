import type { OpeningFlip } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { doneAtOnce } from "./ChangeAction";
import type { EditActionContext, EditActionDescription, EditActionInstance } from "./EditActions";

/**
 * The Edit Action „Links/rechts spiegeln“ (#342), done at once, on the body of the selected
 * windows and doors: a door swaps its hinge side, a window the hinge of its fields (see
 * {@link useFlipAction}).
 */
export const FLIP_HINGE_ACTION: EditActionDescription = {
  id: "flip-hinge",
  name: "Links/rechts spiegeln",
  icon: "flip-hinge",
  shortcut: null,
  hotspots: ["body"],
  forOpenings: true,
  use: useFlipHingeAction,
};

/**
 * The Edit Action „Aufschlag wechseln“ (#342), done at once, on the body of the selected
 * doors: they swing to the other side of the wall. A window has none, so the Pet Palette
 * leaves it out there.
 */
export const FLIP_SWING_ACTION: EditActionDescription = {
  id: "flip-swing",
  name: "Aufschlag wechseln",
  icon: "flip-swing",
  shortcut: null,
  hotspots: ["body"],
  forOpenings: true,
  openingKind: "door",
  use: useFlipSwingAction,
};

/**
 * `flip` of the windows and doors selected in a view, as one change through `flipOpenings`,
 * one Undo Step with the title of the flip; the DIN direction of a door follows from its
 * sides. It first calls `before`, so an input begun on the selection stops; the answer of the
 * backend goes to `handleCommand`, the selection stays.
 */
function useFlipAction(
  { selection, openings = [], before, handleCommand }: EditActionContext,
  flip: OpeningFlip["flip"],
): EditActionInstance {
  const backend = useBackend();
  return doneAtOnce(() => {
    const entityIds = openings
      .map(({ entityId }) => entityId)
      .filter((entityId) => selection.ids.has(entityId));
    if (entityIds.length === 0) {
      return;
    }
    before();
    void backend.flipOpenings({ entityIds, flip }).then(handleCommand);
  });
}

function useFlipHingeAction(context: EditActionContext): EditActionInstance {
  return useFlipAction(context, "hinge");
}

function useFlipSwingAction(context: EditActionContext): EditActionInstance {
  return useFlipAction(context, "swing");
}
