import { useMemo, useState } from "react";

import type { ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";

/**
 * Thickness of a new wall in metres. Fixed in M1 (confirmed in #15); M3 takes it from the
 * presets of the tool.
 */
export const WALL_THICKNESS = 0.24;
/** Height of a new wall above its Base Storey in metres; like {@link WALL_THICKNESS}. */
export const WALL_HEIGHT = 2.8;

/** What the wall tool gives the tools of the floor plan. */
export interface WallTool {
  /** The preview: the axis of the wall being drawn, from its first point to the pointer. */
  readonly preview: readonly PreviewShape[];
  /** While the tool is on, what the hint text says: the start values and the next step. */
  readonly hint: string | null;
  /** Hands the tool the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Drops the first point of the wall being drawn. Whether there was one. */
  readonly cancel: () => boolean;
}

/**
 * The wall tool of the floor plan of the Storey `storeyId`, outside the viewport: while
 * `active`, it turns two clicks into „Wand anlegen“ through `BackendClient`. Which tool is
 * on, and the keys, are up to the tools of the floor plan (see `useTools`).
 *
 * Its states: ready → first point → (second click) „Wand anlegen“ → ready again; it stays
 * on after a wall. Both points are rounded to millimetres. Every wall gets the Storey
 * `storeyId` and the start values {@link WALL_THICKNESS} and {@link WALL_HEIGHT}, which its
 * hint names. The state of the project after the change goes to `onChanged`, so the new
 * wall appears at once; a wall the kernel blocks, or an error of the backend, goes to
 * `notify` with the message of the core.
 */
export function useWallTool({
  active,
  storeyId,
  onChanged,
  notify,
}: {
  active: boolean;
  storeyId: string;
  onChanged: (state: ProjectState) => void;
  notify: (message: string) => void;
}): WallTool {
  const backend = useBackend();
  // The first point of the wall being drawn, and the pointer since.
  const [first, setFirst] = useState<ProjectPoint | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const drawing = first !== null;

  const cancel = () => {
    setFirst(null);
    setPointer(null);
    return drawing;
  };

  const startValues = `Wand: Dicke ${WALL_THICKNESS.toFixed(2)} m · Höhe ${WALL_HEIGHT.toFixed(2)} m`;
  const hint = !active
    ? null
    : drawing
      ? `${startValues}. Endpunkt klicken, Escape bricht ab.`
      : `${startValues}. Anfangspunkt klicken.`;

  async function createWall(start: ProjectPoint, end: ProjectPoint): Promise<void> {
    const result = await backend.createWall({
      baseStorey: storeyId,
      start: [start.x, start.y],
      end: [end.x, end.y],
      thickness: WALL_THICKNESS,
      height: WALL_HEIGHT,
    });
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
    if (!active) {
      return;
    }
    const point = roundToMillimetres(event.point);
    if (event.kind === "move") {
      if (drawing) {
        setPointer(point);
      }
      return;
    }
    if (first === null) {
      setFirst(point);
      setPointer(point);
      return;
    }
    // Ready for the next wall at once, while the backend creates this one.
    setFirst(null);
    setPointer(null);
    void createWall(first, point);
  };

  const preview = useMemo(
    (): readonly PreviewShape[] =>
      first === null || pointer === null ? [] : [{ kind: "line", start: first, end: pointer }],
    [first, pointer],
  );
  return { preview, hint, onPointer, cancel };
}

/** `point` rounded to millimetres, without −0. */
export function roundToMillimetres(point: ProjectPoint): ProjectPoint {
  const round = (metres: number) => Math.round(metres * 1000) / 1000 || 0;
  return { x: round(point.x), y: round(point.y) };
}
