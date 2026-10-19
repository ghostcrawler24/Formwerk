import type { SceneWall, WallEnd, WallEndRef } from "../backend/BackendClient";
import { WALL_ENDS, axisPoint } from "../plan/WallPlan";
import type { ProjectPoint, ViewportPointer } from "../viewport";
import { pointToMillimetres } from "./Millimetres";

/** How close to a wall end, on the screen, the pointer snaps onto it (Fangradius). */
export const SNAP_PIXELS = 10;

/**
 * A point a tool sets, e.g. an end of the wall being drawn or the new place of a corner, and
 * the wall ends it is connected to there (Verknüpfung).
 */
export interface ConnectedPoint {
  readonly point: ProjectPoint;
  /** The wall ends a wall ending here is connected to; none beside every wall end. */
  readonly connections: readonly WallEndRef[];
}

/**
 * The wall end of `walls` nearest to `pointer` within {@link SNAP_PIXELS} on the screen, at
 * the scale of the view: the end exactly, connected to that end and the ends already
 * connected to it; `null` if there is none. Of two ends equally near, the first in the order
 * of `walls` (start before end) wins.
 */
export function snapToWallEnd(
  pointer: ViewportPointer,
  walls: readonly SceneWall[],
): ConnectedPoint | null {
  const radius = SNAP_PIXELS / pointer.pixelsPerMetre;
  let nearest: { wall: SceneWall; end: WallEnd; distance: number } | null = null;
  for (const wall of walls) {
    for (const end of WALL_ENDS) {
      const [x, y] = axisPoint(wall.axis, end);
      const distance = Math.hypot(x - pointer.point.x, y - pointer.point.y);
      if (distance <= radius && (nearest === null || distance < nearest.distance)) {
        nearest = { wall, end, distance };
      }
    }
  }
  if (nearest === null) {
    return null;
  }
  const { wall, end } = nearest;
  const [x, y] = axisPoint(wall.axis, end);
  const connections = [{ wallId: wall.entityId, end }, ...wall.connections[end]];
  return {
    point: { x, y },
    connections: connections.filter(
      (connection, index) =>
        connections.findIndex(
          (other) => other.wallId === connection.wallId && other.end === connection.end,
        ) === index,
    ),
  };
}

/**
 * The point a click of `pointer` sets among `walls`: the wall end it snaps to (see
 * {@link snapToWallEnd}), or else the pointer to the millimetre, connected to nothing.
 */
export function pointerPoint(
  pointer: ViewportPointer,
  walls: readonly SceneWall[],
): ConnectedPoint {
  return (
    snapToWallEnd(pointer, walls) ?? { point: pointToMillimetres(pointer.point), connections: [] }
  );
}
