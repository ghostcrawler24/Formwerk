import { useMemo, useState } from "react";

import type { SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import { useCopying } from "./Copying";
import { drawingAid } from "./DrawingAid";
import type { InputAids } from "./InputAids";
import { pointToMillimetres } from "./Millimetres";
import { usePointerField, type PointerField } from "./PointerField";
import { useUnits } from "./Units";

/** What the mode „Verschieben“ gives the tools of the floor plan. */
export interface MoveMode {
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
   * A click on the body of a selected component: starts a move of the selection from the
   * reference point, that click as the drawing aid sets it.
   */
  readonly start: (reference: ViewportPointer) => void;
  /** Hands the mode the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels a move, with its reference point; the selection stays. Whether one was on. */
  readonly cancel: () => boolean;
}

/**
 * The mode „Verschieben“ on the selection `selection` of a view, outside the viewport: like
 * *Ziehen* in ArchiCAD, the reference point (the click on the body of the selection that
 * started it) and the target point (the next click) move the selected components through
 * `BackendClient` by the difference of the two points, to the millimetre („Zielpunkt
 * klicken, Escape bricht ab.“, with the preview, → click). Both points are set by the
 * drawing aid among `walls` (see {@link drawingAid}), like the points of the wall tool: they
 * snap onto wall ends, middles, crossings and reference lines, so that a wall end goes
 * exactly onto another, and the way from the reference point snaps onto the axes of the plan
 * and the directions of straight walls unless Alt is held; the switch „Fang“ (in `aids`)
 * turns both off. Length and angle of the way stand at the pointer and in
 * {@link MoveMode.live}. Typing a distance (and an angle) opens the Eingabefeld am Zeiger
 * (see {@link usePointerField}): the target lies that far from the reference point in the
 * direction of the pointer, or in the typed angle, and Enter moves there. Afterwards the
 * mode is off and the selection stays. A target on the reference point moves nothing. The
 * answer of the backend goes to `handleChange`, which shows the message of a move the kernel
 * blocks or of an error. When the mode is started and the keys are up to the tools of the
 * floor plan (see `useTools`).
 *
 * „Kopie mit Strg“ (see {@link useCopying}): after Strg the target click copies the
 * selection by the offset instead, in the change „Transformieren“ with one copy (the Undo
 * Step „Kopieren“), and the copies go to `onCopied`; after Strg+Alt each click copies it
 * once more, from the same reference point, until Escape. The mode moves or copies the
 * components selected when it started.
 */
export function useMoveMode({
  selection,
  walls,
  aids,
  handleChange,
  onCopied,
}: {
  selection: ReadonlySet<string>;
  /** The walls of the Storey, which the points snap to. */
  walls: readonly SceneWall[];
  /** The state of the input aids (Eingabehilfen), handed on unchanged to {@link drawingAid}. */
  aids: InputAids;
  handleChange: ChangeHandler;
  /** Takes the IDs of the copies of an accepted copy, e.g. to select them. */
  onCopied: (entityIds: readonly string[]) => void;
}): MoveMode {
  const backend = useBackend();
  const units = useUnits();
  // The reference point of the move, and the target since; `null` without a move.
  const [reference, setReference] = useState<ProjectPoint | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  // The shapes of the drawing aid at the pointer, and its live display.
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  // The components selected when the move started, which it moves or copies.
  const [subjects, setSubjects] = useState<readonly string[]>([]);
  const active = reference !== null;
  const copying = useCopying({ active, handleChange, onCopied });

  const cancel = () => {
    setReference(null);
    setPointer(null);
    setAidPreview([]);
    setLive(null);
    typing.close();
    copying.reset();
    return active;
  };
  const start = (event: ViewportPointer) => {
    const { point } = drawingAid({ pointer: event, walls, aids }).point;
    setReference(point);
    setPointer(point);
    setSubjects([...selection]);
  };

  async function move(entityIds: string[], offset: ProjectPoint): Promise<void> {
    handleChange(await backend.moveObjects(entityIds, [offset.x, offset.y]));
  }

  /**
   * Ends the move to `target`, or copies to it; a target on the reference point `from`
   * moves or copies nothing. With a copy per click, the mode stays on.
   */
  const finish = (from: ProjectPoint, target: ProjectPoint) => {
    const offset = difference(from, target);
    const moves = offset.x !== 0 || offset.y !== 0;
    const transformation = {
      kind: "move" as const,
      offset: [offset.x, offset.y] as [number, number],
    };
    if (copying.kind === "several") {
      typing.close();
      if (moves) {
        void copying.copy(subjects, transformation);
      }
      return;
    }
    const copy = copying.kind === "one";
    cancel();
    if (moves) {
      void (copy ? copying.copy(subjects, transformation) : move([...subjects], offset));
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
      if (reference !== null) {
        finish(reference, typed.point.point);
      }
    },
  });
  const { typed } = typing;

  const onPointer = (event: ViewportPointer) => {
    if (reference === null) {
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
      return [];
    }
    return [
      { kind: "line", start: reference, end: target },
      { kind: "outlines", entityIds: [...subjects], offset: difference(reference, target) },
      ...targetPreview,
      ...copying.preview(target),
    ];
  }, [reference, target, targetPreview, subjects, copying.kind]);

  const hint = !active
    ? null
    : typing.field !== null
      ? "Enter verschiebt, Tab wechselt das Feld, Escape schließt das Feld."
      : "Zielpunkt klicken, Escape bricht ab.";
  return {
    active,
    preview,
    hint,
    live: active ? (typed?.live?.text ?? live) : null,
    field: typing.field,
    start,
    onPointer,
    cancel,
  };
}

/** How far `to` lies from `from`, to the millimetre. */
function difference(from: ProjectPoint, to: ProjectPoint): ProjectPoint {
  return pointToMillimetres({ x: to.x - from.x, y: to.y - from.y });
}
