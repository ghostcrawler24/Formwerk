/*
 * The Edit Actions of the slope dividers of a slab (#315): „Teilungslinie“ on the body of one
 * selected slab draws one with two clicks; at the line of a slope divider of a selected slab
 * „Verschieben“ moves it, „Drehen“ turns it about one of its ends (US 50) and „Löschen“
 * deletes it. Each sends an operation of „Gefälle“ (`editSlabSlope` of `BackendClient`):
 * „Teilungslinie setzen“, „Teilungslinie verschieben“, „Teilungslinie drehen“, „Teilungslinie
 * löschen“.
 */

import { useMemo, useState } from "react";

import type { SceneSlab, SceneSlopeDivider } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import { doneAtOnce } from "./ChangeAction";
import { drawingAid } from "./DrawingAid";
import type {
  EditActionContext,
  EditActionDescription,
  EditActionInstance,
  HotspotClick,
} from "./EditActions";
import { pointToMillimetres } from "./Millimetres";
import { usePointerField, type PointerField } from "./PointerField";
import { useUnits } from "./Units";

/**
 * The Edit Action „Teilungslinie“ (#315), on the body of one selected slab (see
 * {@link useSlopeDividerAction}); refused for a wall and for more than one component.
 */
export const SLOPE_DIVIDER_ACTION: EditActionDescription = {
  id: "slope-divider",
  name: "Teilungslinie",
  icon: "slope-divider",
  shortcut: null,
  kinds: ["slab"],
  hotspots: ["body"],
  refusal: (selection, walls) =>
    selection.size !== 1
      ? "Nur an einer Decke auf einmal lässt sich eine Teilungslinie setzen."
      : walls.some((wall) => selection.has(wall.entityId))
        ? "Nur an einer Decke lässt sich eine Teilungslinie setzen."
        : null,
  use: useSlopeDividerAction,
};

/**
 * The Edit Action „Verschieben“ of a slope divider (#315), on the line of a slope divider of
 * a selected slab, the click there its reference point (see
 * {@link useSlopeDividerMoveAction}); the first there, so a click on the line starts it at
 * once.
 */
export const SLOPE_DIVIDER_MOVE_ACTION: EditActionDescription = {
  id: "slope-divider-move",
  name: "Verschieben",
  icon: "move",
  shortcut: null,
  kinds: ["slab"],
  hotspots: ["slopeDivider"],
  use: useSlopeDividerMoveAction,
};

/**
 * The Edit Action „Drehen“ of a slope divider (US 50), on the line of a slope divider of a
 * selected slab (see {@link useSlopeDividerTurnAction}).
 */
export const SLOPE_DIVIDER_TURN_ACTION: EditActionDescription = {
  id: "slope-divider-turn",
  name: "Drehen",
  icon: "rotate",
  shortcut: null,
  kinds: ["slab"],
  hotspots: ["slopeDivider"],
  use: useSlopeDividerTurnAction,
};

/**
 * The Edit Action „Löschen“ of a slope divider (#315), done at once, on the line of a slope
 * divider of a selected slab (see {@link useSlopeDividerDeleteAction}).
 */
export const SLOPE_DIVIDER_DELETE_ACTION: EditActionDescription = {
  id: "slope-divider-delete",
  name: "Löschen",
  icon: "delete",
  shortcut: null,
  kinds: ["slab"],
  hotspots: ["slopeDivider"],
  use: useSlopeDividerDeleteAction,
};

/** A slope divider of a slab: the slab, its place in the slab's list from 0, and the line. */
export interface ClickedDivider {
  readonly slabId: string;
  readonly index: number;
  readonly divider: SceneSlopeDivider;
}

/** The slope divider among `slabs` whose line the click `from` hit; `null` for any other. */
export function clickedDivider(
  from: HotspotClick | null,
  slabs: readonly SceneSlab[],
): ClickedDivider | null {
  if (from?.hotspot.kind !== "slopeDivider") {
    return null;
  }
  const { entityId, index } = from.hotspot;
  const divider = slabs.find((slab) => slab.entityId === entityId)?.slopeDividers?.[index];
  return divider === undefined ? null : { slabId: entityId, index, divider };
}

/** What the Edit Actions „Teilungslinie“ and „Verschieben“ of a slope divider give the tools. */
export interface SlopeDividerAction extends EditActionInstance {
  /** Whether it is on: from its start until the last click or a cancel. */
  readonly active: boolean;
  /** The preview while it is on: the line drawn or moved, with the shapes of the drawing aid. */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says while it is on; `null` otherwise. */
  readonly hint: string | null;
  /** Length and angle from the point clicked before, as text; `null` before it. */
  readonly live: string | null;
  /** Hands the Edit Action the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels it; the selection stays. Whether it was on. */
  readonly cancel: () => boolean;
}

/** The steps of „Teilungslinie“ on the slab `slabId`: its first end next, or its second. */
type Drawing =
  | { readonly step: "from"; readonly slabId: string }
  | { readonly step: "to"; readonly slabId: string; readonly from: ProjectPoint };

/**
 * The Edit Action „Teilungslinie“ (#315) on the one selected slab of a view: started from the
 * Pet Palette on its body, two clicks set the ends of a slope divider, a ridge or a valley
 * („Anfang der Teilungslinie klicken“, „Ende der Teilungslinie klicken“, each with „Escape
 * bricht ab.“), both set by the drawing aid among `walls` (see {@link drawingAid}), the
 * second from the first. The second click sends „Teilungslinie setzen“ through
 * `BackendClient` as a new slope divider; one outside the outline or ending in the open the
 * kernel blocks with its message. A second click on the first point sets nothing. The
 * preview shows the line towards the pointer. The answer of the backend goes to
 * `handleChange`.
 */
function useSlopeDividerAction({
  selection,
  walls,
  aids,
  handleChange,
}: EditActionContext): SlopeDividerAction {
  const backend = useBackend();
  const units = useUnits();
  const [drawing, setDrawing] = useState<Drawing | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  const active = drawing !== null;

  const cancel = () => {
    setDrawing(null);
    setPointer(null);
    setAidPreview([]);
    setLive(null);
    return active;
  };

  async function setDivider(slabId: string, from: ProjectPoint, to: ProjectPoint): Promise<void> {
    handleChange(
      await backend.editSlabSlope({
        slabId,
        operation: { kind: "setDivider", index: null, from: [from.x, from.y], to: [to.x, to.y] },
      }),
    );
  }

  const onPointer = (event: ViewportPointer) => {
    if (drawing === null) {
      return;
    }
    const origin = drawing.step === "to" ? drawing.from : undefined;
    const aid = drawingAid({ pointer: event, walls, origin, aids, units });
    const { point } = aid.point;
    if (event.kind === "move") {
      setPointer(point);
      setAidPreview(aid.preview);
      setLive(origin === undefined ? null : (aid.live?.text ?? null));
      return;
    }
    if (drawing.step === "from") {
      setDrawing({ step: "to", slabId: drawing.slabId, from: point });
      setPointer(point);
      setAidPreview([]);
      return;
    }
    if (point.x === drawing.from.x && point.y === drawing.from.y) {
      return;
    }
    cancel();
    void setDivider(drawing.slabId, drawing.from, point);
  };

  const preview = useMemo((): readonly PreviewShape[] => {
    if (drawing === null) {
      return [];
    }
    const line: PreviewShape[] =
      drawing.step === "to" && pointer !== null
        ? [{ kind: "line", start: drawing.from, end: pointer }]
        : [];
    return [...line, ...aidPreview];
  }, [drawing, pointer, aidPreview]);

  return {
    active,
    preview,
    hint:
      drawing === null
        ? null
        : drawing.step === "from"
          ? "Anfang der Teilungslinie klicken, Escape bricht ab."
          : "Ende der Teilungslinie klicken, Escape bricht ab.",
    live,
    start: () => {
      const [slabId] = [...selection.ids];
      if (slabId === undefined) {
        return;
      }
      setPointer(null);
      setAidPreview([]);
      setLive(null);
      setDrawing({ step: "from", slabId });
    },
    onPointer,
    cancel,
  };
}

/** What „Verschieben“ of a slope divider gives the tools, with its Eingabefeld am Zeiger. */
interface SlopeDividerMoveAction extends SlopeDividerAction {
  /** While a move is on and a distance is typed, the Eingabefeld am Zeiger; `null` otherwise. */
  readonly field: PointerField | null;
}

/** A move of a slope divider: the line clicked and the reference point. */
interface Moving {
  readonly divider: ClickedDivider;
  readonly reference: ProjectPoint;
}

/**
 * The Edit Action „Verschieben“ of a slope divider (#315), like „Verschieben“ of a slope
 * arrow: the click on the line of a slope divider of a selected slab is the reference point,
 * the next click the target point („Zielpunkt klicken, Escape bricht ab.“), both set by the
 * drawing aid among `walls`; both ends of the slope divider move by the way between them, to
 * the millimetre, through „Teilungslinie verschieben“ of `BackendClient`. Typing a distance
 * opens the Eingabefeld am Zeiger, and Enter moves there. A target on the reference point
 * moves nothing. The answer of the backend goes to `handleChange`.
 */
function useSlopeDividerMoveAction({
  walls,
  slabs = [],
  aids,
  handleChange,
}: EditActionContext): SlopeDividerMoveAction {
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

  async function move(divider: ClickedDivider, offset: ProjectPoint): Promise<void> {
    handleChange(
      await backend.editSlabSlope({
        slabId: divider.slabId,
        operation: { kind: "moveDivider", index: divider.index, offset: [offset.x, offset.y] },
      }),
    );
  }

  /** Ends the move at `target`; one on the reference point moves nothing. */
  const finish = (current: Moving, target: ProjectPoint) => {
    const offset = difference(current.reference, target);
    cancel();
    if (offset.x !== 0 || offset.y !== 0) {
      void move(current.divider, offset);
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
    const { from, to } = moving.divider.divider;
    const shifted = ([x, y]: readonly [number, number]): ProjectPoint => ({
      x: x + offset.x,
      y: y + offset.y,
    });
    return [
      { kind: "line", start: moving.reference, end: target },
      { kind: "line", start: shifted(from), end: shifted(to) },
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
      const divider = clickedDivider(from, slabs);
      if (from === null || divider === null) {
        return;
      }
      const { point } = drawingAid({ pointer: from.pointer, walls, aids }).point;
      setMoving({ divider, reference: point });
      setPointer(point);
    },
    onPointer,
    cancel,
  };
}

/** A turn of a slope divider: the line clicked and the end it turns about. */
interface Turning {
  readonly divider: ClickedDivider;
  readonly centre: ProjectPoint;
}

/**
 * The Edit Action „Drehen“ of a slope divider (US 50), like „Drehen“ of a slope arrow: the
 * slope divider turns about its end farther from the click on its line, and the next click,
 * set by the drawing aid among `walls` from that end (see {@link drawingAid}), is its new
 * other end („Neues Ende der Teilungslinie klicken, Escape bricht ab.“), which goes through
 * „Teilungslinie drehen“ of `BackendClient`; one that ends in the open the kernel blocks with
 * its message. A click on the end it turns about turns nothing. The preview shows the line
 * towards the pointer. The answer of the backend goes to `handleChange`.
 */
function useSlopeDividerTurnAction({
  walls,
  slabs = [],
  aids,
  handleChange,
}: EditActionContext): SlopeDividerAction {
  const backend = useBackend();
  const units = useUnits();
  const [turning, setTurning] = useState<Turning | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  const active = turning !== null;

  const cancel = () => {
    setTurning(null);
    setPointer(null);
    setAidPreview([]);
    setLive(null);
    return active;
  };

  async function turn(current: Turning, to: ProjectPoint): Promise<void> {
    handleChange(
      await backend.editSlabSlope({
        slabId: current.divider.slabId,
        operation: {
          kind: "turnDivider",
          index: current.divider.index,
          centre: [current.centre.x, current.centre.y],
          to: [to.x, to.y],
        },
      }),
    );
  }

  const onPointer = (event: ViewportPointer) => {
    if (turning === null) {
      return;
    }
    const { centre } = turning;
    const aid = drawingAid({ pointer: event, walls, origin: centre, aids, units });
    const { point } = aid.point;
    if (event.kind === "move") {
      setPointer(point);
      setAidPreview(aid.preview);
      setLive(aid.live?.text ?? null);
      return;
    }
    if (point.x === centre.x && point.y === centre.y) {
      return;
    }
    cancel();
    void turn(turning, point);
  };

  const preview = useMemo((): readonly PreviewShape[] => {
    if (turning === null || pointer === null) {
      return [];
    }
    return [{ kind: "line", start: turning.centre, end: pointer }, ...aidPreview];
  }, [turning, pointer, aidPreview]);

  return {
    active,
    preview,
    hint: active ? "Neues Ende der Teilungslinie klicken, Escape bricht ab." : null,
    live: active ? live : null,
    start: (from) => {
      const divider = clickedDivider(from, slabs);
      if (from === null || divider === null) {
        return;
      }
      const { point } = drawingAid({ pointer: from.pointer, walls, aids }).point;
      const [start, end] = [divider.divider.from, divider.divider.to].map(
        ([x, y]): ProjectPoint => ({ x, y }),
      );
      const away = (at: ProjectPoint) => Math.hypot(at.x - point.x, at.y - point.y);
      setTurning({ divider, centre: away(start) >= away(end) ? start : end });
      setPointer(null);
      setAidPreview([]);
      setLive(null);
    },
    onPointer,
    cancel,
  };
}

/**
 * „Löschen“ of the slope divider whose line the click that opened the Pet Palette hit (#315):
 * „Teilungslinie löschen“ through `BackendClient` at once, without asking, as one Undo Step;
 * the slab and the selection stay. Without such a click nothing happens. It first calls
 * `before`, which closes the Pet Palette. The answer of the backend goes to `handleCommand`.
 */
function useSlopeDividerDeleteAction({
  slabs = [],
  before,
  handleCommand,
}: EditActionContext): EditActionInstance {
  const backend = useBackend();
  return doneAtOnce((from) => {
    const divider = clickedDivider(from, slabs);
    if (divider === null) {
      return;
    }
    before();
    void backend
      .editSlabSlope({
        slabId: divider.slabId,
        operation: { kind: "deleteDivider", index: divider.index },
      })
      .then(handleCommand);
  });
}

/** How far `to` lies from `from`, to the millimetre. */
function difference(from: ProjectPoint, to: ProjectPoint): ProjectPoint {
  return pointToMillimetres({ x: to.x - from.x, y: to.y - from.y });
}
