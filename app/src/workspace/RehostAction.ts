import { useState } from "react";

import { useBackend } from "../backend/BackendContext";
import { alongAndAcross } from "../plan/WallPlan";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import type {
  EditActionContext,
  EditActionDescription,
  EditActionInstance,
  HotspotClick,
} from "./EditActions";
import { roundToMillimetres } from "./Millimetres";
import { wallUnder } from "./Track";

/**
 * The Edit Action „In andere Wand verschieben“ (#338), on the body of a selected window or
 * door, next to „Entlang der Wand verschieben“ (see {@link useRehostAction}). One opening at
 * a time.
 */
export const REHOST_ACTION: EditActionDescription = {
  id: "rehost",
  name: "In andere Wand verschieben",
  icon: "rehost",
  shortcut: null,
  kinds: ["window", "door"],
  hotspots: ["body"],
  refusal: (selection) =>
    selection.size === 1 ? null : "Nur eine Öffnung lässt sich in eine andere Wand verschieben.",
  use: useRehostAction,
};

/** What the Edit Action „In andere Wand verschieben“ gives the tools of the floor plan. */
export interface RehostAction extends EditActionInstance {
  /** Whether a move is on: from its start until the click in a wall or until it is cancelled. */
  readonly active: boolean;
  /** The preview while a move is on: the line from the reference point to the pointer. */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says: the next step of a move; `null` without one. */
  readonly hint: string | null;
  /** Hands the Edit Action the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels a move; the selection stays. Whether one was on. */
  readonly cancel: () => boolean;
}

/**
 * The Edit Action „In andere Wand verschieben“ on the one opening selected in a view, outside
 * the viewport: the click on its body is the reference point; the next click in another wall
 * of the Storey puts the opening there, its centre where the click projects onto the axis of
 * that wall, to the millimetre, through `BackendClient` in one change. The opening keeps ID
 * and values; the backend moves its file and swaps the sides where the new wall runs the other
 * way. A click in the wall it stands in or beside every wall does nothing, Escape cancels.
 * With a Markierungsbereich it starts only for an opening in it (#473).
 * Afterwards the Edit Action is off and the selection stays; an overlap with an opening of the
 * new wall is blocked, and the answer of the backend goes to `handleChange`.
 */
function useRehostAction({
  selection,
  walls,
  openings = [],
  handleChange,
  subjects: limited,
}: EditActionContext): RehostAction {
  const backend = useBackend();
  // The reference point and the opening of the move; `null` without a move.
  const [move, setMove] = useState<{ from: ProjectPoint; entityId: string } | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const active = move !== null;

  const cancel = () => {
    setMove(null);
    setPointer(null);
    return active;
  };
  const start = (from: HotspotClick | null) => {
    if (from === null) {
      return;
    }
    const selected = openings.filter(({ entityId }) => selection.ids.has(entityId));
    if (selected.length !== 1 || selection.ids.size !== 1) {
      return;
    }
    if (limited() === null) {
      return false;
    }
    setMove({ from: from.pointer.point, entityId: selected[0].entityId });
    setPointer(from.pointer.point);
  };

  const onPointer = (event: ViewportPointer) => {
    if (move === null) {
      return;
    }
    if (event.kind === "move") {
      setPointer(event.point);
      return;
    }
    const opening = openings.find(({ entityId }) => entityId === move.entityId);
    const wallId = wallUnder(event.point, 0, walls, true);
    const wall = walls.find((candidate) => candidate.entityId === wallId);
    if (opening === undefined || wall === undefined || wall.entityId === opening.hostId) {
      return;
    }
    const { along } = alongAndAcross(wall, event.point);
    cancel();
    void backend
      .rehostOpening({
        entityId: opening.entityId,
        hostRef: wall.entityId,
        centerDistance: roundToMillimetres(along),
      })
      .then(handleChange);
  };

  return {
    active,
    preview:
      move === null || pointer === null ? [] : [{ kind: "line", start: move.from, end: pointer }],
    hint: active ? "In die andere Wand klicken, Escape bricht ab." : null,
    start,
    onPointer,
    cancel,
  };
}
