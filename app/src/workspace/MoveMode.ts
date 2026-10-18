import { useMemo, useState } from "react";

import type { ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import { roundToMillimetres } from "./WallTool";

/** What the mode „Verschieben“ gives the tools of the floor plan. */
export interface MoveMode {
  /** Whether a move is on: from its start until the target point or until it is cancelled. */
  readonly active: boolean;
  /**
   * The preview once the reference point is set: the line from it to the pointer and the
   * outlines of the selection, moved by as much.
   */
  readonly preview: readonly PreviewShape[];
  /**
   * What the hint text says: the next step of a move, or „Zuerst Bauteile auswählen.“ after a
   * start without a selection, until the selection changes or the next click.
   */
  readonly hint: string | null;
  /** G or the action „Verschieben“: starts a move of the selection; without one, the hint. */
  readonly start: () => void;
  /** Hands the mode the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels a move, with its reference point; the selection stays. Whether one was on. */
  readonly cancel: () => boolean;
}

/** The hint text after G without a selection. */
const NOTHING_SELECTED = "Zuerst Bauteile auswählen.";

/**
 * The mode „Verschieben“ on the selection `selection` of a view, outside the viewport: like
 * *Ziehen* in ArchiCAD, two clicks, the reference point and the target point, move the
 * selected components through `BackendClient` by the difference of the two points, each
 * rounded to millimetres („Bezugspunkt klicken.“ → click → preview → „Zielpunkt klicken,
 * Escape bricht ab.“ → click). Afterwards the mode is off and the selection stays. Two clicks
 * on the same point move nothing. The state of the project after the move goes to
 * `onChanged`; a move the kernel blocks, or an error of the backend, goes to `notify` with
 * the message of the core. When the mode is started and the keys are up to the tools of the
 * floor plan (see `useTools`).
 */
export function useMoveMode({
  selection,
  onChanged,
  notify,
}: {
  selection: ReadonlySet<string>;
  onChanged: (state: ProjectState) => void;
  notify: (message: string) => void;
}): MoveMode {
  const backend = useBackend();
  const [active, setActive] = useState(false);
  // The reference point of the move, and the pointer since.
  const [reference, setReference] = useState<ProjectPoint | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  // The selection G found empty, while the hint says so.
  const [refused, setRefused] = useState<ReadonlySet<string> | null>(null);
  if (refused !== null && refused !== selection) {
    setRefused(null);
  }

  const stop = () => {
    setActive(false);
    setReference(null);
    setPointer(null);
  };
  const cancel = () => {
    setRefused(null);
    stop();
    return active;
  };
  const start = () => {
    if (selection.size === 0) {
      setRefused(selection);
      return;
    }
    setRefused(null);
    setActive(true);
  };

  async function move(entityIds: string[], offset: ProjectPoint): Promise<void> {
    const result = await backend.moveObjects(entityIds, [offset.x, offset.y]);
    if (result.status === "error") {
      notify(result.error.message);
      return;
    }
    onChanged(result.data.state);
    if (result.data.status === "blocked" && result.data.message !== null) {
      notify(result.data.message);
    }
  }

  const onPointer = (event: ViewportPointer) => {
    if (event.kind === "click") {
      setRefused(null);
    }
    if (!active) {
      return;
    }
    const point = roundToMillimetres(event.point);
    if (event.kind === "move") {
      if (reference !== null) {
        setPointer(point);
      }
      return;
    }
    if (reference === null) {
      setReference(point);
      setPointer(point);
      return;
    }
    stop();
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

  const hint = active
    ? reference === null
      ? "Bezugspunkt klicken."
      : "Zielpunkt klicken, Escape bricht ab."
    : refused !== null
      ? NOTHING_SELECTED
      : null;
  return { active, preview, hint, start, onPointer, cancel };
}

/** How far `to` lies from `from`, to the millimetre like the points themselves. */
function difference(from: ProjectPoint, to: ProjectPoint): ProjectPoint {
  return roundToMillimetres({ x: to.x - from.x, y: to.y - from.y });
}
