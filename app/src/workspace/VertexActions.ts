/*
 * The Edit Actions on the points and edges of a selected slab (#309), „Umriss bearbeiten“ of
 * the kernel with one operation each: at a point „Punkt verschieben“ (a click there starts it
 * at once) and „Punkt löschen“, at an edge „Punkt einfügen“, on the outline and on every
 * cut-out alike. #310, #311 and #313 add their operations as further actions on the same
 * hotspots.
 */

import { useBackend } from "../backend/BackendContext";
import type { EditActionContext, EditActionDescription, EditActionInstance } from "./EditActions";
import {
  ringAt,
  useSlabPointAction,
  type SlabPointAction,
  type SlabPointRule,
} from "./SlabPointAction";

/** The hint while the Eingabefeld am Zeiger of a point is open. */
const TYPING_HINT = "Enter setzt den Punkt, Tab wechselt das Feld, Escape schließt das Feld.";

/** „Punkt verschieben“: the point goes to the next click, measured from where it was. */
const MOVE_RULE: SlabPointRule<"vertex"> = {
  kind: "vertex",
  origin: (hotspot) => hotspot.point,
  operation: (hotspot, to) => ({ kind: "movePoint", index: hotspot.index, to }),
  hint: "Neue Lage des Punkts klicken, Escape bricht ab.",
  typingHint: TYPING_HINT,
};

/** „Punkt einfügen“: a new point at the next click, measured from the click on the edge. */
const INSERT_RULE: SlabPointRule<"edge"> = {
  kind: "edge",
  origin: (hotspot) => hotspot.point,
  operation: (hotspot, point) => ({ kind: "insertPoint", edge: hotspot.edge, point }),
  hint: "Lage des neuen Punkts klicken, Escape bricht ab.",
  typingHint: TYPING_HINT,
};

/**
 * The Edit Action „Punkt verschieben“, at a point of a selected slab, where a click starts it
 * at once: the point goes to the next click, its edges keep their bulges (see
 * `useSlabPointAction`).
 */
export const VERTEX_MOVE_ACTION: EditActionDescription = {
  id: "vertex-move",
  name: "Punkt verschieben",
  icon: "corner",
  shortcut: null,
  kinds: ["slab"],
  hotspots: ["vertex"],
  use: useVertexMoveAction,
};

function useVertexMoveAction(context: EditActionContext): SlabPointAction {
  return useSlabPointAction(context, MOVE_RULE);
}

/**
 * The Edit Action „Punkt einfügen“, at an edge of a selected slab, where a click starts it at
 * once: a new point after the start of the edge, at the next click (see `useSlabPointAction`).
 */
export const VERTEX_INSERT_ACTION: EditActionDescription = {
  id: "vertex-insert",
  name: "Punkt einfügen",
  icon: "vertex-insert",
  shortcut: null,
  kinds: ["slab"],
  hotspots: ["edge"],
  use: useVertexInsertAction,
};

function useVertexInsertAction(context: EditActionContext): SlabPointAction {
  return useSlabPointAction(context, INSERT_RULE);
}

/** Why „Punkt löschen“ is refused at a point of a ring with no more than three points. */
export const LAST_THREE_POINTS = "Ein Punkt lässt sich nur löschen, solange drei Punkte bleiben.";

/**
 * The Edit Action „Punkt löschen“, at a point of a selected slab, done at once: the point
 * goes, its edges become one. Refused, greyed out with the reason, while the ring has no more
 * than three points.
 */
export const VERTEX_DELETE_ACTION: EditActionDescription = {
  id: "vertex-delete",
  name: "Punkt löschen",
  icon: "vertex-delete",
  shortcut: null,
  kinds: ["slab"],
  hotspots: ["vertex"],
  refusal: (_selection, _walls, place) => {
    const found = place === undefined ? null : ringAt(place.slabs, place.hotspot);
    return found !== null && found.ring.length <= 3 ? LAST_THREE_POINTS : null;
  },
  use: useVertexDeleteAction,
};

/**
 * „Punkt löschen“ for one render: started from a point of a slab, it first calls `before`, which
 * closes the Pet Palette, and sends the change at once; the answer goes to `handleCommand`.
 */
function useVertexDeleteAction({
  slabs = [],
  before,
  handleCommand,
}: EditActionContext): EditActionInstance {
  const backend = useBackend();
  return {
    active: false,
    preview: [],
    hint: null,
    start: (from) => {
      const hotspot = from?.hotspot;
      if (hotspot?.kind !== "vertex" || ringAt(slabs, hotspot) === null) {
        return;
      }
      before();
      void (async () => {
        handleCommand(
          await backend.editSlabOutline({
            slabId: hotspot.entityId,
            ring: hotspot.ring,
            operation: { kind: "deletePoint", index: hotspot.index },
          }),
        );
      })();
    },
    onPointer: () => {},
    cancel: () => false,
  };
}
