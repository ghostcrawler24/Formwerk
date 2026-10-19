import type { SceneWall, WallEnd, WallEndRef } from "../backend/BackendClient";
import type { ProjectPoint, ViewportPointer } from "../viewport";

/** How close to a wall end, on the screen, the pointer snaps onto it (Fangradius). */
export const SNAP_PIXELS = 10;

/** A point the pointer snapped to: a wall end, and the wall ends that meet there. */
export interface WallEndSnap {
  /** The wall end, exactly. */
  readonly point: ProjectPoint;
  /**
   * The wall ends a new wall ending here is connected to: the end snapped to and the ends
   * already connected to it.
   */
  readonly connections: readonly WallEndRef[];
}

/**
 * The wall end of `walls` nearest to `pointer` within {@link SNAP_PIXELS} on the screen, at
 * the scale of the view; `null` if there is none. Of two ends equally near, the first in
 * the order of `walls` (start before end) wins.
 */
export function snapToWallEnd(
  pointer: ViewportPointer,
  walls: readonly SceneWall[],
): WallEndSnap | null {
  const radius = SNAP_PIXELS / pointer.pixelsPerMetre;
  let nearest: { wall: SceneWall; end: WallEnd; distance: number } | null = null;
  for (const wall of walls) {
    for (const end of ["start", "end"] as const) {
      const [x, y] = wall.axis[end === "start" ? 0 : 1];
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
  const [x, y] = wall.axis[end === "start" ? 0 : 1];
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
