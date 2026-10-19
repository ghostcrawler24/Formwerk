import { useMemo, useState } from "react";

import { useBackend } from "../backend/BackendContext";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import { pointToMillimetres } from "./Millimetres";

/** What the mode „Verschieben“ gives the tools of the floor plan. */
export interface MoveMode {
  /** Whether a move is on: from its start until the target point or until it is cancelled. */
  readonly active: boolean;
  /**
   * The preview while a move is on: the line from the reference point to the pointer and
   * the outlines of the selection, moved by as much.
   */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says: the next step of a move; `null` without one. */
  readonly hint: string | null;
  /**
   * „Verschieben“ in the Pet Palette: starts a move of the selection from the reference
   * point `reference`, the click that opened the palette.
   */
  readonly start: (reference: ProjectPoint) => void;
  /** Hands the mode the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels a move, with its reference point; the selection stays. Whether one was on. */
  readonly cancel: () => boolean;
}

/**
 * The mode „Verschieben“ on the selection `selection` of a view, outside the viewport: like
 * *Ziehen* in ArchiCAD, the reference point (the click on the selection that opened the Pet
 * Palette) and the target point (the next click) move the selected components through
 * `BackendClient` by the difference of the two points, each rounded to millimetres
 * („Zielpunkt klicken, Escape bricht ab.“, with the preview, → click). Afterwards the mode
 * is off and the selection stays. A target on the reference point moves nothing. The
 * answer of the backend goes to `handleChange`, which shows the message of a move the kernel
 * blocks or of an error. When the mode is started and the keys are up to the tools of the
 * floor plan (see `useTools`).
 */
export function useMoveMode({
  selection,
  handleChange,
}: {
  selection: ReadonlySet<string>;
  handleChange: ChangeHandler;
}): MoveMode {
  const backend = useBackend();
  // The reference point of the move, and the pointer since; `null` without a move.
  const [reference, setReference] = useState<ProjectPoint | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const active = reference !== null;

  const cancel = () => {
    setReference(null);
    setPointer(null);
    return active;
  };
  const start = (point: ProjectPoint) => {
    const rounded = pointToMillimetres(point);
    setReference(rounded);
    setPointer(rounded);
  };

  async function move(entityIds: string[], offset: ProjectPoint): Promise<void> {
    handleChange(await backend.moveObjects(entityIds, [offset.x, offset.y]));
  }

  const onPointer = (event: ViewportPointer) => {
    if (reference === null) {
      return;
    }
    const point = pointToMillimetres(event.point);
    if (event.kind === "move") {
      setPointer(point);
      return;
    }
    cancel();
    const offset = difference(reference, point);
    if (offset.x !== 0 || offset.y !== 0) {
      void move([...selection], offset);
    }
  };

  const preview = useMemo((): readonly PreviewShape[] => {
    if (reference === null || pointer === null) {
      return [];
    }
    return [
      { kind: "line", start: reference, end: pointer },
      { kind: "outlines", entityIds: [...selection], offset: difference(reference, pointer) },
    ];
  }, [reference, pointer, selection]);

  const hint = active ? "Zielpunkt klicken, Escape bricht ab." : null;
  return { active, preview, hint, start, onPointer, cancel };
}

/** How far `to` lies from `from`, to the millimetre like the points themselves. */
function difference(from: ProjectPoint, to: ProjectPoint): ProjectPoint {
  return pointToMillimetres({ x: to.x - from.x, y: to.y - from.y });
}
