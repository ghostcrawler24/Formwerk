import type { SceneWall, WallEnd, WallEndRef } from "../backend/BackendClient";
import { WALL_ENDS, alongAndAcross, axisPoint, pointBeside } from "../plan/WallPlan";
import type { ProjectPoint, ViewportPointer } from "../viewport";
import { pointToMillimetres } from "./Millimetres";

/**
 * How close to a wall end, or to the reference line of a wall, on the screen, the pointer
 * snaps onto it (Fangradius).
 */
export const SNAP_PIXELS = 10;

/**
 * A point a tool sets, e.g. an end of the wall being drawn or the new place of a corner, and
 * the wall ends it is connected to there (Verknüpfung).
 */
export interface ConnectedPoint {
  readonly point: ProjectPoint;
  /** The wall ends a wall ending here is connected to; none beside every wall end. */
  readonly connections: readonly WallEndRef[];
  /**
   * IDs of the walls on whose reference line the point lies, between their ends: a wall
   * ending here is connected to their body (T). None, or left out, beside every line.
   */
  readonly bodies?: readonly string[];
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
 * The point on the reference line of one of `walls` nearest to `pointer`, strictly between
 * its ends and within {@link SNAP_PIXELS} on the screen, at the scale of the view, on the
 * straight axis or on the arc, connected there to the body of that wall (T); `null` if there
 * is none. Of two lines equally near, the first in the order of `walls` wins.
 */
export function snapToReferenceLine(
  pointer: ViewportPointer,
  walls: readonly SceneWall[],
): ConnectedPoint | null {
  const radius = SNAP_PIXELS / pointer.pixelsPerMetre;
  let nearest: { wall: SceneWall; along: number; distance: number } | null = null;
  for (const wall of walls) {
    const { along, across, length } = alongAndAcross(wall, pointer.point);
    const distance = Math.abs(across);
    if (
      along > 0 &&
      along < length &&
      distance <= radius &&
      (nearest === null || distance < nearest.distance)
    ) {
      nearest = { wall, along, distance };
    }
  }
  if (nearest === null) {
    return null;
  }
  const [x, y] = pointBeside(nearest.wall, nearest.along, 0);
  // To 1e-9 m like the kernel, which keeps the point on the line within its tolerance;
  // `+ 0` turns −0 into 0.
  const round = (metres: number) => Math.round(metres * 1e9) / 1e9 + 0;
  return {
    point: { x: round(x), y: round(y) },
    connections: [],
    bodies: [nearest.wall.entityId],
  };
}

/**
 * The point a click of `pointer` sets among `walls`: the wall end it snaps to (see
 * {@link snapToWallEnd}), else the point on a reference line it snaps to (see
 * {@link snapToReferenceLine}), or else the pointer to the millimetre, connected to nothing.
 */
export function pointerPoint(
  pointer: ViewportPointer,
  walls: readonly SceneWall[],
): ConnectedPoint {
  return (
    snapToWallEnd(pointer, walls) ??
    snapToReferenceLine(pointer, walls) ?? {
      point: pointToMillimetres(pointer.point),
      connections: [],
    }
  );
}
