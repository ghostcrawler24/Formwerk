import { useMemo, useState } from "react";

import type { ReferenceSide, SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import { pointerPoint, type ConnectedPoint } from "./Snapping";

/**
 * Thickness of a new wall in metres while the project is open, until it is changed in the
 * infobox; M3 takes it from the presets of the tool per user.
 */
export const WALL_THICKNESS = 0.24;
/** Height of a new wall above its Base Storey in metres; like {@link WALL_THICKNESS}. */
export const WALL_HEIGHT = 2.8;

/** The values of the next wall the tool draws; thickness and height in metres. */
export interface NextWall {
  readonly thickness: number;
  readonly height: number;
  readonly referenceSide: ReferenceSide;
}

/** What the wall tool gives the tools of the floor plan. */
export interface WallTool {
  /** The values of the next wall; they live in the tool while it is mounted. */
  readonly nextWall: NextWall;
  /** Changes some values of the next wall; nothing goes to the backend. */
  readonly changeNextWall: (values: Partial<NextWall>) => void;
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
 * on after a wall. Both points are rounded to millimetres, unless the pointer is within the
 * snap radius of an end of one of `walls` (see {@link pointerPoint}): then the point is
 * exactly that end, the preview shows it, and the new wall is connected there to that end
 * and the ends already connected to it (Verknüpfung). Every wall gets the Storey
 * `storeyId` and the values of the next wall (see {@link NextWall}), at first
 * {@link WALL_THICKNESS}, {@link WALL_HEIGHT} and the Reference Side `center`; the hint
 * names thickness and height. The answer of the backend goes to `handleChange`, so the new wall appears at
 * once, and a wall the kernel blocks, or an error of the backend, shows its message.
 */
export function useWallTool({
  active,
  storeyId,
  walls,
  handleChange,
}: {
  active: boolean;
  storeyId: string;
  /** The walls of the Storey, whose ends the points snap to. */
  walls: readonly SceneWall[];
  handleChange: ChangeHandler;
}): WallTool {
  const backend = useBackend();
  // The first point of the wall being drawn, and the pointer since.
  const [first, setFirst] = useState<ConnectedPoint | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [nextWall, setNextWall] = useState<NextWall>({
    thickness: WALL_THICKNESS,
    height: WALL_HEIGHT,
    referenceSide: "center",
  });
  const drawing = first !== null;

  const cancel = () => {
    setFirst(null);
    setPointer(null);
    return drawing;
  };

  const changeNextWall = (values: Partial<NextWall>) =>
    setNextWall((current) => ({ ...current, ...values }));

  const startValues = `Wand: Dicke ${nextWall.thickness.toFixed(2)} m · Höhe ${nextWall.height.toFixed(2)} m`;
  const hint = !active
    ? null
    : drawing
      ? `${startValues}. Endpunkt klicken, Escape bricht ab.`
      : `${startValues}. Anfangspunkt klicken.`;

  async function createWall(start: ConnectedPoint, end: ConnectedPoint): Promise<void> {
    handleChange(
      await backend.createWall({
        baseStorey: storeyId,
        start: [start.point.x, start.point.y],
        end: [end.point.x, end.point.y],
        thickness: nextWall.thickness,
        height: nextWall.height,
        referenceSide: nextWall.referenceSide,
        connections: { start: [...start.connections], end: [...end.connections] },
      }),
    );
  }

  const onPointer = (event: ViewportPointer) => {
    if (!active) {
      return;
    }
    const point = pointerPoint(event, walls);
    if (event.kind === "move") {
      if (drawing) {
        setPointer(point.point);
      }
      return;
    }
    if (first === null) {
      setFirst(point);
      setPointer(point.point);
      return;
    }
    // Ready for the next wall at once, while the backend creates this one.
    setFirst(null);
    setPointer(null);
    void createWall(first, point);
  };

  const preview = useMemo(
    (): readonly PreviewShape[] =>
      first === null || pointer === null
        ? []
        : [{ kind: "line", start: first.point, end: pointer }],
    [first, pointer],
  );
  return { nextWall, changeNextWall, preview, hint, onPointer, cancel };
}
