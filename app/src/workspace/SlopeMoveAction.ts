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
import { pointToMillimetres } from "./Millimetres";
import { usePointerField, type PointerField } from "./PointerField";
import { arrowPreview, clickedArrow, type ClickedArrow } from "./SlopeArrows";
import { useUnits } from "./Units";

/**
 * The Edit Action „Verschieben“ of a slope arrow (#314), on the shaft of an arrow of a
 * selected slab, the click there its reference point (see {@link useSlopeMoveAction}); the
 * first there, so a click on the arrow starts it at once.
 */
export const SLOPE_MOVE_ACTION: EditActionDescription = {
  id: "slope-move",
  name: "Verschieben",
  icon: "move",
  shortcut: null,
  kinds: ["slab"],
  hotspots: ["slopeArrow"],
  use: useSlopeMoveAction,
};

/** What the Edit Action „Verschieben“ of a slope arrow gives the tools of the floor plan. */
export interface SlopeMoveAction extends EditActionInstance {
  /** Whether a move is on: from its start until the target point or a cancel. */
  readonly active: boolean;
  /**
   * The preview while a move is on: the line from the reference point to the pointer and the
   * arrow moved by as much, with the shapes of the drawing aid at the pointer.
   */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says while a move is on; `null` otherwise. */
  readonly hint: string | null;
  /** Length and angle of the way from the reference point, as text; `null` without a move. */
  readonly live: string | null;
  /** While a move is on and a distance is typed, the Eingabefeld am Zeiger; `null` otherwise. */
  readonly field: PointerField | null;
  /** A click on the shaft of a slope arrow starts a move of that arrow; any other nothing. */
  readonly start: (from: HotspotClick | null) => void;
  /** Hands the Edit Action the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels a move; the selection stays. Whether one was on. */
  readonly cancel: () => boolean;
}

/** A move of a slope arrow: the arrow clicked and the reference point. */
interface Moving {
  readonly arrow: ClickedArrow;
  readonly reference: ProjectPoint;
}

/**
 * The Edit Action „Verschieben“ of a slope arrow (#314) of a view, outside the viewport, like
 * „Verschieben“ of the selection: the click on the shaft of an arrow of a selected slab is the
 * reference point, the next click the target point („Zielpunkt klicken, Escape bricht ab.“),
 * both set by the drawing aid among `walls` (see {@link drawingAid}); the start of the arrow
 * moves by the way between them, to the millimetre, through „Gefälle verschieben“ of
 * `BackendClient`. Typing a distance opens the Eingabefeld am Zeiger (see
 * {@link usePointerField}), and Enter moves there. A target on the reference point moves
 * nothing. The answer of the backend goes to `handleChange`.
 */
function useSlopeMoveAction({
  walls,
  slabs = [],
  aids,
  handleChange,
}: EditActionContext): SlopeMoveAction {
  const backend = useBackend();
  const units = useUnits();
  const [moving, setMoving] = useState<Moving | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  const active = moving !== null;
  const reference = moving?.reference ?? null;

  const cancel = () => {
    setMoving(null);
    setPointer(null);
    setAidPreview([]);
    setLive(null);
    typing.close();
    return active;
  };

  async function move(arrow: ClickedArrow, offset: ProjectPoint): Promise<void> {
    handleChange(
      await backend.editSlabSlope({
        slabId: arrow.slabId,
        operation: { kind: "move", index: arrow.index, offset: [offset.x, offset.y] },
      }),
    );
  }

  /** Ends the move at `target`; one on the reference point moves nothing. */
  const finish = (current: Moving, target: ProjectPoint) => {
    const offset = difference(current.reference, target);
    cancel();
    if (offset.x !== 0 || offset.y !== 0) {
      void move(current.arrow, offset);
    }
  };

  // The Eingabefeld am Zeiger; Enter moves to the typed target like a click there.
  const typing = usePointerField({
    active,
    origin: reference,
    pointer,
    walls,
    aids,
    onEnter: (typed) => {
      if (moving !== null) {
        finish(moving, typed.point.point);
      }
    },
  });
  const { typed } = typing;

  const onPointer = (event: ViewportPointer) => {
    if (moving === null) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, origin: moving.reference, aids, units });
    const { point } = aid.point;
    if (event.kind === "move") {
      setPointer(point);
      setAidPreview(aid.preview);
      setLive(aid.live?.text ?? null);
      return;
    }
    finish(moving, point);
  };

  const target = typed?.point.point ?? pointer;
  const targetPreview = typed?.preview ?? aidPreview;
  const preview = useMemo((): readonly PreviewShape[] => {
    if (moving === null || target === null) {
      return [];
    }
    const offset = difference(moving.reference, target);
    const [x, y] = moving.arrow.slope.start;
    const [dx, dy] = moving.arrow.slope.direction;
    return [
      { kind: "line", start: moving.reference, end: target },
      ...arrowPreview({ x: x + offset.x, y: y + offset.y }, { x: dx, y: dy }),
      ...targetPreview,
    ];
  }, [moving, target, targetPreview]);

  return {
    active,
    preview,
    hint: !active
      ? null
      : typing.field !== null
        ? "Enter verschiebt, Tab wechselt das Feld, Escape schließt das Feld."
        : "Zielpunkt klicken, Escape bricht ab.",
    live: active ? (typed?.live?.text ?? live) : null,
    field: typing.field,
    start: (from) => {
      const arrow = clickedArrow(from, slabs);
      if (from === null || arrow === null) {
        return;
      }
      const { point } = drawingAid({ pointer: from.pointer, walls, aids }).point;
      setMoving({ arrow, reference: point });
      setPointer(point);
    },
    onPointer,
    cancel,
  };
}

/** How far `to` lies from `from`, to the millimetre. */
function difference(from: ProjectPoint, to: ProjectPoint): ProjectPoint {
  return pointToMillimetres({ x: to.x - from.x, y: to.y - from.y });
}
