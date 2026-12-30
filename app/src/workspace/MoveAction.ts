import { useMemo, useState } from "react";

import { useBackend } from "../backend/BackendContext";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import { useCopying } from "./Copying";
import { drawingAid } from "./DrawingAid";
import type {
  EditActionContext,
  EditActionDescription,
  EditActionInstance,
  HotspotClick,
} from "./EditActions";
import { pointToMillimetres } from "./Millimetres";
import { rowOf, rowPreview, useMultiplying, type Multiplication, type StartRow } from "./Multiplying";
import { usePointerField, type PointerField } from "./PointerField";
import { endTransformation } from "./Transforming";
import { useUnits } from "./Units";

/**
 * The Edit Action „Verschieben“, on every hotspot of the selection, the click there its
 * reference point (see {@link useMoveAction}); it lays out the rows of „Multiplizieren“ with
 * Verschieben.
 */
export const MOVE_ACTION: EditActionDescription = {
  id: "move",
  name: "Verschieben",
  icon: "move",
  shortcut: null,
  kinds: ["wall", "slab", "stair"],
  hotspots: ["endpoint", "referenceLine", "body"],
  multiply: "move",
  use: useMoveAction,
};

/** What the Edit Action „Verschieben“ gives the tools of the floor plan. */
export interface MoveAction extends EditActionInstance {
  /** Whether a move is on: from its start until the target point or until it is cancelled. */
  readonly active: boolean;
  /**
   * The preview while a move is on: the line from the reference point to the pointer and
   * the outlines of the selection, moved by as much, with the shapes of the drawing aid at
   * the pointer (snap marker or guide line, and the label with length and angle), and while
   * a copy is on its sign „+“ or „++“ there.
   */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says: the next step of a move; `null` without one. */
  readonly hint: string | null;
  /**
   * While a move is on, length and angle of the way from the reference point to the pointer
   * as text for the status bar (Live-Anzeige), e.g. „0.30 m · 0.0°“; `null` otherwise.
   */
  readonly live: string | null;
  /** While a move is on and a distance is typed, the Eingabefeld am Zeiger; `null` otherwise. */
  readonly field: PointerField | null;
  /**
   * A click on a hotspot of a selected component: starts a move of the selection from the
   * reference point, that click as the drawing aid sets it. Without a click nothing starts.
   */
  readonly start: (from: HotspotClick | null) => void;
  /**
   * „Multiplizieren“ with Verschieben after its dialog: a move of `entityIds` whose target
   * click lays out the row instead, from the click `from` as the reference point, or from
   * the next click without one.
   */
  readonly multiply: StartRow;
  /** Hands the Edit Action the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels a move, with its reference point; the selection stays. Whether one was on. */
  readonly cancel: () => boolean;
}

/**
 * The Edit Action „Verschieben“ on the selection `selection` of a view, outside the viewport: like
 * *Ziehen* in ArchiCAD, the reference point (the click on the body of the selection that
 * started it) and the target point (the next click) move the selected components through
 * `BackendClient` by the difference of the two points, to the millimetre („Zielpunkt
 * klicken, Escape bricht ab.“, with the preview, → click). Both points are set by the
 * drawing aid among `walls` (see {@link drawingAid}), like the points of the wall tool: they
 * snap onto wall ends, middles, crossings and reference lines, so that a wall end goes
 * exactly onto another, and the way from the reference point snaps onto the axes of the plan
 * and the directions of straight walls unless Alt is held; the switch „Fang“ (in `aids`)
 * turns both off. Length and angle of the way stand at the pointer and in
 * {@link MoveAction.live}. Typing a distance (and an angle) opens the Eingabefeld am Zeiger
 * (see {@link usePointerField}): the target lies that far from the reference point in the
 * direction of the pointer, or in the typed angle, and Enter moves there. Afterwards the
 * Edit Action is off and the selection stays. A target on the reference point moves nothing. The
 * answer of the backend goes to `handleChange`, which shows the message of a move the kernel
 * blocks or of an error. When it is started and the keys are up to the tools of the
 * floor plan (see `useEditActions`).
 *
 * „Kopie mit Strg“ (see {@link useCopying}): after Strg the target click copies the
 * selection by the offset instead, in the change „Transformieren“ with one copy (the Undo
 * Step „Kopieren“), and the copies go to `onCopied`; after Strg+Alt each click copies it
 * once more, from the same reference point, until Escape. It moves or copies the
 * components selected when it started, with a Markierungsbereich only those in it (#473).
 *
 * „Multiplizieren“ (see {@link MoveAction.multiply}): after the dialog the reference point is
 * the click on the Pet Palette or, after Strg+U, the next click („Bezugspunkt klicken,
 * Escape bricht ab.“), and the target click lays out the row the dialog sets with the way
 * from the reference point (see {@link rowOf}), in the change „Multiplizieren“ (one Undo
 * Step), the copies to `onCopied`. The preview shows the outlines of every copy of the row;
 * Strg makes no copy then.
 */
function useMoveAction({
  selection,
  walls,
  aids,
  handleChange,
  subjects: limited,
}: EditActionContext): MoveAction {
  // The copies are selected afterwards.
  const onCopied = selection.selectNew;
  const backend = useBackend();
  const units = useUnits();
  // The reference point of the move, and the target since; `null` without a move.
  const [reference, setReference] = useState<ProjectPoint | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  // The shapes of the drawing aid at the pointer, and its live display.
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  // The components selected when the move started, in the Markierungsbereich if there is one,
  // which it moves or copies.
  const [subjects, setSubjects] = useState<readonly string[]>([]);
  // The row of „Multiplizieren“ the target click lays out; `null` for a move.
  const [multiplication, setMultiplication] = useState<Multiplication | null>(null);
  const active = reference !== null || multiplication !== null;
  const copying = useCopying({ active: active && multiplication === null, handleChange, onCopied });
  const multiplyRow = useMultiplying({ handleChange, onCopied });

  const cancel = () => {
    setReference(null);
    setMultiplication(null);
    setPointer(null);
    setAidPreview([]);
    setLive(null);
    typing.close();
    copying.reset();
    return active;
  };
  const start = (from: HotspotClick | null) => {
    if (from === null) {
      return;
    }
    const inside = limited();
    if (inside === null) {
      return false;
    }
    const { point } = drawingAid({ pointer: from.pointer, walls, aids }).point;
    setReference(point);
    setPointer(point);
    setSubjects(inside);
  };
  const multiply: StartRow = (row, entityIds, from) => {
    const point = from === null ? null : drawingAid({ pointer: from, walls, aids }).point.point;
    setMultiplication(row);
    setReference(point);
    setPointer(point);
    setAidPreview([]);
    setLive(null);
    setSubjects(entityIds);
  };

  async function move(entityIds: string[], offset: ProjectPoint): Promise<void> {
    handleChange(await backend.moveObjects(entityIds, [offset.x, offset.y]));
  }

  /**
   * Ends the move to `target`, or copies to it; a target on the reference point `from`
   * moves or copies nothing. With a copy per click, the Edit Action stays on.
   */
  const finish = (from: ProjectPoint, target: ProjectPoint) => {
    const offset = difference(from, target);
    const moves = offset.x !== 0 || offset.y !== 0;
    const transformation = {
      kind: "move" as const,
      offset: [offset.x, offset.y] as [number, number],
    };
    endTransformation({
      transformation,
      subjects,
      changes: moves,
      multiplication,
      copying,
      multiplyRow,
      end: cancel,
      keepOn: typing.close,
      transform: () => move([...subjects], offset),
    });
  };

  // The Eingabefeld am Zeiger; Enter moves to the typed target like a click there.
  const typing = usePointerField({
    active: reference !== null,
    origin: reference,
    pointer,
    walls,
    aids,
    onEnter: (typed) => {
      if (reference !== null) {
        finish(reference, typed.point.point);
      }
    },
  });
  const { typed } = typing;

  const onPointer = (event: ViewportPointer) => {
    if (reference === null) {
      if (multiplication === null) {
        return;
      }
      // The reference point of the row, with every snap.
      const aid = drawingAid({ pointer: event, walls, aids, units });
      setPointer(aid.point.point);
      setAidPreview(event.kind === "move" ? aid.preview : []);
      if (event.kind !== "move") {
        setReference(aid.point.point);
      }
      return;
    }
    const aid = drawingAid({ pointer: event, walls, origin: reference, aids, units });
    const { point } = aid.point;
    if (event.kind === "move") {
      setPointer(point);
      setAidPreview(aid.preview);
      setLive(aid.live?.text ?? null);
      return;
    }
    finish(reference, point);
  };

  // The target the typed values set stands for the pointer in the preview.
  const target = typed?.point.point ?? pointer;
  const targetPreview = typed?.preview ?? aidPreview;
  const preview = useMemo((): readonly PreviewShape[] => {
    if (reference === null || target === null) {
      return multiplication === null ? [] : aidPreview;
    }
    const offset = difference(reference, target);
    return [
      { kind: "line", start: reference, end: target },
      ...(multiplication === null
        ? [{ kind: "outlines" as const, entityIds: [...subjects], offset }]
        : rowPreview(
            subjects,
            rowOf(multiplication, { kind: "move", offset: [offset.x, offset.y] }),
          )),
      ...targetPreview,
      ...copying.preview(target),
    ];
  }, [reference, target, targetPreview, aidPreview, subjects, copying.kind, multiplication]);

  const hint = !active
    ? null
    : reference === null
      ? "Bezugspunkt klicken, Escape bricht ab."
      : typing.field !== null
        ? "Enter verschiebt, Tab wechselt das Feld, Escape schließt das Feld."
        : "Zielpunkt klicken, Escape bricht ab.";
  return {
    active,
    preview,
    hint,
    live: reference !== null ? (typed?.live?.text ?? live) : null,
    field: typing.field,
    start,
    multiply,
    onPointer,
    cancel,
  };
}

/** How far `to` lies from `from`, to the millimetre. */
function difference(from: ProjectPoint, to: ProjectPoint): ProjectPoint {
  return pointToMillimetres({ x: to.x - from.x, y: to.y - from.y });
}
