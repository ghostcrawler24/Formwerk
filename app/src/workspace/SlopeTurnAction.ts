import { useMemo, useState } from "react";

import { useBackend } from "../backend/BackendContext";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import { drawingAid } from "./DrawingAid";
import type {
  EditActionContext,
  EditActionDescription,
  EditActionInstance,
  HotspotClick,
} from "./EditActions";
import { arrowPreview, clickedArrow, type ClickedArrow } from "./SlopeArrows";
import { useUnits } from "./Units";

/**
 * The Edit Action „Drehen“ of a slope arrow (#314), on the shaft of an arrow of a selected
 * slab (see {@link useSlopeTurnAction}).
 */
export const SLOPE_TURN_ACTION: EditActionDescription = {
  id: "slope-turn",
  name: "Drehen",
  icon: "rotate",
  shortcut: null,
  kinds: ["slab"],
  hotspots: ["slopeArrow"],
  use: useSlopeTurnAction,
};

/** What the Edit Action „Drehen“ of a slope arrow gives the tools of the floor plan. */
export interface SlopeTurnAction extends EditActionInstance {
  /** Whether a turn is on: from its start until the new direction or a cancel. */
  readonly active: boolean;
  /** The preview while a turn is on: the arrow towards the pointer, with the drawing aid there. */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says while a turn is on; `null` otherwise. */
  readonly hint: string | null;
  /** Length and angle from the start of the arrow to the pointer, as text; `null` without a turn. */
  readonly live: string | null;
  /** A click on the shaft of a slope arrow starts a turn of that arrow; any other nothing. */
  readonly start: (from: HotspotClick | null) => void;
  /** Hands the Edit Action the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels a turn; the selection stays. Whether one was on. */
  readonly cancel: () => boolean;
}

/**
 * The Edit Action „Drehen“ of a slope arrow (#314) of a view, outside the viewport: the arrow
 * turns about its start point; the next click, set by the drawing aid among `walls` from the
 * start point (see {@link drawingAid}), gives the new way the slab falls („Neue Richtung des
 * Gefälles klicken, Escape bricht ab.“), which goes through „Gefälle drehen“ of
 * `BackendClient`. A click on the start point sets no direction. The preview shows the arrow
 * towards the pointer. The answer of the backend goes to `handleChange`.
 */
function useSlopeTurnAction({
  walls,
  slabs = [],
  aids,
  handleChange,
}: EditActionContext): SlopeTurnAction {
  const backend = useBackend();
  const units = useUnits();
  const [arrow, setArrow] = useState<ClickedArrow | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  const active = arrow !== null;
  const centre = arrow === null ? null : { x: arrow.slope.start[0], y: arrow.slope.start[1] };

  const cancel = () => {
    setArrow(null);
    setPointer(null);
    setAidPreview([]);
    setLive(null);
    return active;
  };

  async function turn(turned: ClickedArrow, direction: ProjectPoint): Promise<void> {
    handleChange(
      await backend.editSlabSlope({
        slabId: turned.slabId,
        operation: { kind: "turn", index: turned.index, direction: [direction.x, direction.y] },
      }),
    );
  }

  const onPointer = (event: ViewportPointer) => {
    if (arrow === null || centre === null) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, origin: centre, aids, units });
    const { point } = aid.point;
    if (event.kind === "move") {
      setPointer(point);
      setAidPreview(aid.preview);
      setLive(aid.live?.text ?? null);
      return;
    }
    const direction = { x: point.x - centre.x, y: point.y - centre.y };
    if (direction.x === 0 && direction.y === 0) {
      return;
    }
    cancel();
    void turn(arrow, direction);
  };

  const preview = useMemo((): readonly PreviewShape[] => {
    if (arrow === null || pointer === null) {
      return [];
    }
    const [x, y] = arrow.slope.start;
    return [...arrowPreview({ x, y }, { x: pointer.x - x, y: pointer.y - y }), ...aidPreview];
  }, [arrow, pointer, aidPreview]);

  return {
    active,
    preview,
    hint: active ? "Neue Richtung des Gefälles klicken, Escape bricht ab." : null,
    live: active ? live : null,
    start: (from) => {
      const clicked = clickedArrow(from, slabs);
      if (clicked === null) {
        return;
      }
      setArrow(clicked);
      setPointer(null);
      setAidPreview([]);
      setLive(null);
    },
    onPointer,
    cancel,
  };
}
