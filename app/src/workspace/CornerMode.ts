import { useMemo, useState } from "react";

import type { SceneWall, WallEnd } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { PreviewShape, ProjectPoint, ViewportHotspot, ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import { offsetOutline } from "./EdgeOffset";
import { pointToMillimetres } from "./Millimetres";

/** What the mode „Ecke verschieben“ gives the tools of the floor plan. */
export interface CornerMode {
  /** Whether a corner move is on: from its start until the new end or until it is cancelled. */
  readonly active: boolean;
  /**
   * The preview while a corner move is on: the plan of the wall with its end at the pointer,
   * a closed outline with its thickness and reference side.
   */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says: the next step of a corner move; `null` without one. */
  readonly hint: string | null;
  /**
   * „Ecke verschieben“ in the Pet Palette: starts moving the end point `hotspot` of a wall's
   * axis. Anything but an end point of a wall of the scene starts nothing.
   */
  readonly start: (hotspot: ViewportHotspot) => void;
  /** Hands the mode the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels a corner move; the selection stays. Whether one was on. */
  readonly cancel: () => boolean;
}

/** The end of a wall being moved, with the wall as it is. */
interface MovingCorner {
  readonly wall: SceneWall;
  readonly end: WallEnd;
}

/**
 * The mode „Ecke verschieben“ (Strecken) on the walls `walls` of a view, outside the
 * viewport: like in ArchiCAD, the end point of the axis that opened the Pet Palette goes to
 * the next click, rounded to millimetres, through `BackendClient` („Neues Ende klicken,
 * Escape bricht ab.“, with the wall with its new end as preview, → click); the other end
 * stays. Afterwards the mode is off and the selection stays. A click on the end itself
 * moves nothing. The answer of the backend goes to `handleChange`, which shows the message
 * of a move the kernel blocks or of an error. When the mode is started and the keys are up
 * to the tools of the floor plan (see `useTools`).
 */
export function useCornerMode({
  walls,
  handleChange,
}: {
  walls: readonly SceneWall[];
  handleChange: ChangeHandler;
}): CornerMode {
  const backend = useBackend();
  // The end being moved, and the pointer since; `null` without a corner move.
  const [corner, setCorner] = useState<MovingCorner | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const active = corner !== null;

  const cancel = () => {
    setCorner(null);
    setPointer(null);
    return active;
  };
  const start = (hotspot: ViewportHotspot) => {
    if (hotspot.kind !== "endpoint") {
      return;
    }
    const wall = walls.find((candidate) => candidate.entityId === hotspot.entityId);
    if (wall === undefined) {
      return;
    }
    const end: WallEnd = hotspot.end === 0 ? "start" : "end";
    setCorner({ wall, end });
    setPointer(pointOf(wall, end));
  };

  async function moveCorner(moving: MovingCorner, target: ProjectPoint): Promise<void> {
    handleChange(
      await backend.moveCorner({
        corner: { wallId: moving.wall.entityId, end: moving.end },
        target: [target.x, target.y],
      }),
    );
  }

  const onPointer = (event: ViewportPointer) => {
    if (corner === null) {
      return;
    }
    const point = pointToMillimetres(event.point);
    if (event.kind === "move") {
      setPointer(point);
      return;
    }
    cancel();
    const current = pointOf(corner.wall, corner.end);
    if (point.x !== current.x || point.y !== current.y) {
      void moveCorner(corner, point);
    }
  };

  const preview = useMemo((): readonly PreviewShape[] => {
    if (corner === null || pointer === null) {
      return [];
    }
    const { wall, end } = corner;
    const moved: SceneWall["axis"] = [...wall.axis];
    moved[end === "start" ? 0 : 1] = [pointer.x, pointer.y];
    // The plan of the wall with the new axis, not moved across it.
    return [offsetOutline({ ...wall, axis: moved }, { kind: "move", offset: { x: 0, y: 0 } })];
  }, [corner, pointer]);

  const hint = active ? "Neues Ende klicken, Escape bricht ab." : null;
  return { active, preview, hint, start, onPointer, cancel };
}

/** The end point `end` of the axis of `wall`. */
function pointOf(wall: SceneWall, end: WallEnd): ProjectPoint {
  const [x, y] = wall.axis[end === "start" ? 0 : 1];
  return { x, y };
}
