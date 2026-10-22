import { useMemo, useState } from "react";

import type { SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import { useCopying } from "./Copying";
import { drawingAid } from "./DrawingAid";
import type { InputAids } from "./InputAids";
import { rowOf, useMultiplying, type Multiplication, type StartRow } from "./Multiplying";
import { usePointerField, type PointerField } from "./PointerField";
import { useUnits } from "./Units";

/** What the mode „Spiegeln“ gives the tools of the floor plan. */
export interface MirrorMode {
  /** Whether a mirroring is on: from its start until the second point of the axis or a cancel. */
  readonly active: boolean;
  /**
   * The preview while a mirroring is on: the snap marker of the point being set, and from
   * the first point on the axis to the pointer and the outlines of the selection mirrored
   * at it; while a copy is on, its sign „+“ or „++“ at the pointer.
   */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says: the next point of the axis; `null` without a mirroring. */
  readonly hint: string | null;
  /** While the second point is set, its distance and angle from the first as text. */
  readonly live: string | null;
  /** While the second point is set and a value is typed, the tracker; `null` otherwise. */
  readonly field: PointerField | null;
  /**
   * „Spiegeln“ from the Pet Palette: the click on the selection that opened it, as the
   * drawing aid sets it, is the first point of the axis; the next click is the second.
   */
  readonly start: (first: ViewportPointer) => void;
  /**
   * „Multiplizieren“ with Spiegeln after its dialog: a mirroring of `entityIds` whose
   * second point makes the one mirrored copy of the row instead, from the click `from` as
   * the first point, or from the next click without one.
   */
  readonly multiply: StartRow;
  /** Hands the mode the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels a mirroring; the selection stays. Whether one was on. */
  readonly cancel: () => boolean;
}

/**
 * The points of the axis a mirroring has so far: none yet (Strg+M, the next click is the
 * first), or the first.
 */
type Phase =
  | { readonly step: "first" }
  | { readonly step: "second"; readonly first: ProjectPoint };

/**
 * The mode „Spiegeln“ on the selection `selection` of a view, like in ArchiCAD: Strg+M
 * (while `startable`, with a selection) starts it, and two clicks set the axis of the
 * mirror image („Ersten Punkt der Spiegelachse klicken“, „Zweiten Punkt der Spiegelachse
 * klicken“, each with „Escape bricht ab.“); from the Pet Palette (see
 * {@link MirrorMode.start}) the click on the selection is the first point. Both points are
 * set by the drawing aid among `walls` (see {@link drawingAid}), with every snap, the second
 * from the first, so Shift snaps the axis onto the angle list. Typing a digit opens the
 * tracker from the first point (see {@link usePointerField}), and Enter takes the typed
 * point as the second. The second click mirrors the selected components through
 * `BackendClient` at the axis, in the change „Transformieren“ without copies; a second
 * point on the first sets no axis. The preview shows the axis and the outlines mirrored.
 * The answer of the backend goes to `handleChange`. `onStart` runs before Strg+M starts it,
 * e.g. to cancel another mode.
 *
 * „Kopie mit Strg“ (see {@link useCopying}): after Strg the second click makes a mirrored
 * copy of the selection instead (the change „Transformieren“ with one copy, the Undo Step
 * „Kopieren“), and the copies go to `onCopied`; after Strg+Alt each second point makes one
 * more, at an axis from the same first point, until Escape. The mode mirrors or copies the
 * components selected when it started.
 *
 * „Multiplizieren“ (see {@link MirrorMode.multiply}): after the dialog the first point is the
 * click on the Pet Palette or, after Strg+U, the next click; the second point makes one
 * mirrored copy, in the change „Multiplizieren“, the copy to `onCopied`.
 */
export function useMirrorMode({
  selection,
  walls,
  aids,
  startable,
  onStart,
  handleChange,
  onCopied,
}: {
  selection: ReadonlySet<string>;
  /** The walls of the Storey, which the points snap to. */
  walls: readonly SceneWall[];
  /** The state of the input aids (Eingabehilfen), handed on unchanged to {@link drawingAid}. */
  aids: InputAids;
  /** Whether Strg+M may start a mirroring now, e.g. with „Auswahl“ on. */
  startable: boolean;
  onStart: () => void;
  handleChange: ChangeHandler;
  /** Takes the IDs of the copies of an accepted copy, e.g. to select them. */
  onCopied: (entityIds: readonly string[]) => void;
}): MirrorMode {
  const backend = useBackend();
  const units = useUnits();
  const [phase, setPhase] = useState<Phase | null>(null);
  // The pointer as the drawing aid sets it, with the shapes and the live display there.
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  // The components selected when the mirroring started, which it mirrors or copies.
  const [subjects, setSubjects] = useState<readonly string[]>([]);
  // The row of „Multiplizieren“ the second point makes; `null` for a mirroring.
  const [multiplication, setMultiplication] = useState<Multiplication | null>(null);
  const active = phase !== null;
  const copying = useCopying({ active: active && multiplication === null, handleChange, onCopied });
  const multiplyRow = useMultiplying({ handleChange, onCopied });
  const first = phase?.step === "second" ? phase.first : null;

  const cancel = () => {
    setPhase(null);
    setMultiplication(null);
    setPointer(null);
    setAidPreview([]);
    setLive(null);
    typing.close();
    copying.reset();
    return active;
  };
  const start = (event: ViewportPointer) => {
    const { point } = drawingAid({ pointer: event, walls, aids }).point;
    setPhase({ step: "second", first: point });
    setPointer(point);
    setSubjects([...selection]);
  };
  const multiply: StartRow = (row, entityIds, from) => {
    const point = from === null ? null : drawingAid({ pointer: from, walls, aids }).point.point;
    setAidPreview([]);
    setLive(null);
    setMultiplication(row);
    setSubjects(entityIds);
    setPointer(point);
    setPhase(point === null ? { step: "first" } : { step: "second", first: point });
  };
  useShortcuts({
    "Ctrl+M": () => {
      if (!startable || selection.size === 0) {
        return;
      }
      onStart();
      setPointer(null);
      setAidPreview([]);
      setLive(null);
      setPhase({ step: "first" });
      setSubjects([...selection]);
    },
  });

  async function mirror(entityIds: string[], from: ProjectPoint, to: ProjectPoint): Promise<void> {
    handleChange(
      await backend.transformObjects({
        entityIds,
        transformation: {
          kind: "mirror",
          axis: [
            [from.x, from.y],
            [to.x, to.y],
          ],
        },
        copies: 0,
      }),
    );
  }

  /**
   * Ends the mirroring at the axis from `from` to `to`, or copies at it; equal points set no
   * axis. With a copy per click, the mode stays on.
   */
  const finish = (from: ProjectPoint, to: ProjectPoint) => {
    if (from.x === to.x && from.y === to.y) {
      return;
    }
    const transformation = {
      kind: "mirror" as const,
      axis: [
        [from.x, from.y],
        [to.x, to.y],
      ] as [[number, number], [number, number]],
    };
    if (multiplication !== null) {
      cancel();
      void multiplyRow(subjects, rowOf(multiplication, transformation));
      return;
    }
    if (copying.kind === "several") {
      typing.close();
      void copying.copy(subjects, transformation);
      return;
    }
    const copy = copying.kind === "one";
    cancel();
    void (copy ? copying.copy(subjects, transformation) : mirror([...subjects], from, to));
  };

  // The tracker of the second point; Enter takes the typed point.
  const typing = usePointerField({
    active: first !== null,
    origin: first,
    pointer,
    walls,
    aids,
    onEnter: (typed) => {
      if (first !== null) {
        finish(first, typed.point.point);
      }
    },
  });
  const { typed } = typing;

  const onPointer = (event: ViewportPointer) => {
    if (phase === null) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, origin: first ?? undefined, aids, units });
    const { point } = aid.point;
    if (event.kind === "move") {
      setPointer(point);
      setAidPreview(aid.preview);
      setLive(first === null ? null : (aid.live?.text ?? null));
      return;
    }
    if (phase.step === "first") {
      setPhase({ step: "second", first: point });
      setPointer(point);
      setAidPreview([]);
      return;
    }
    finish(phase.first, point);
  };

  // The point the typed values set stands for the pointer in the preview.
  const target = typed?.point.point ?? pointer;
  const targetPreview = typed?.preview ?? aidPreview;
  const preview = useMemo((): readonly PreviewShape[] => {
    if (phase === null) {
      return [];
    }
    if (first === null || target === null) {
      return [...aidPreview, ...copying.preview(pointer)];
    }
    const axis: PreviewShape[] =
      target.x === first.x && target.y === first.y
        ? []
        : [
            { kind: "line", start: first, end: target },
            {
              kind: "outlines",
              entityIds: [...subjects],
              offset: { x: 0, y: 0 },
              mirror: { start: first, end: target },
            },
          ];
    return [...axis, ...targetPreview, ...copying.preview(target)];
  }, [phase, first, target, pointer, aidPreview, targetPreview, subjects, copying.kind]);

  const hint =
    phase === null
      ? null
      : phase.step === "first"
        ? "Ersten Punkt der Spiegelachse klicken, Escape bricht ab."
        : typing.field !== null
          ? "Enter spiegelt, Tab wechselt das Feld, Escape schließt das Feld."
          : "Zweiten Punkt der Spiegelachse klicken, Escape bricht ab.";
  return {
    active,
    preview,
    hint,
    live: first === null ? null : (typed?.live?.text ?? live),
    field: typing.field,
    start,
    multiply,
    onPointer,
    cancel,
  };
}
