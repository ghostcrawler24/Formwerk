/**
 * „Versetzen“ in plan, by the rule of the Project Kernel
 * (`crates/project-kernel/src/wall_offset.rs`): both axis points of the wall go the distance
 * across to its left, radially on an arc, which keeps its arc angle; at each end the straight
 * neighbours connected there follow to where their line crosses the new one (the first places
 * the end; on an arc only a radial neighbour, through the new end). The preview of the floor
 * plan and the mock of the backend both use it; change them together with the kernel.
 */

import {
  axisArc,
  axisPoint,
  endIndex,
  leftAtEnds,
  lineCrossing,
  onLineOfAxis,
  roundCoordinate,
  roundedPoint,
  WALL_ENDS,
  type PlanAxis,
  type PlanWall,
  type WallEnd,
} from "./WallPlan";

/** A wall of the scene with the wall ends connected to each of its ends. */
export type OffsetWall = PlanWall & {
  readonly entityId: string;
  readonly connections: Readonly<
    Record<WallEnd, readonly { readonly wallId: string; readonly end: WallEnd }[]>
  >;
};

/** How near the new end of an arc wall must lie to the line of a radial neighbour, in metres. */
const RADIAL_TOLERANCE = 1e-6;

/**
 * The new axes of the walls that change when `wall` of `walls` goes `distance` metres to its
 * left (negative to its right), by ID: first the neighbours that follow, the offset wall last,
 * every point rounded to 1e-9 m like the kernel.
 */
export function offsetAxes(
  wall: OffsetWall,
  distance: number,
  walls: readonly OffsetWall[],
): ReadonlyMap<string, PlanAxis> {
  const lefts = leftAtEnds(wall);
  const axis: [[number, number], [number, number]] = [
    [
      roundCoordinate(wall.axis[0][0] + lefts[0].x * distance),
      roundCoordinate(wall.axis[0][1] + lefts[0].y * distance),
    ],
    [
      roundCoordinate(wall.axis[1][0] + lefts[1].x * distance),
      roundCoordinate(wall.axis[1][1] + lefts[1].y * distance),
    ],
  ];
  const arc = axisArc(wall);
  const moved = new Map<string, PlanAxis>();
  for (const end of WALL_ENDS) {
    let placed = false;
    for (const partner of wall.connections[end]) {
      const other = walls.find((candidate) => candidate.entityId === partner.wallId);
      if (other === undefined || other.entityId === wall.entityId || (other.arcAngle ?? 0) !== 0) {
        continue;
      }
      const point = axisPoint(axis, end);
      const corner =
        arc === null
          ? roundedPoint(lineCrossing(axis, other.axis))
          : onLineOfAxis(other.axis, point, RADIAL_TOLERANCE)
            ? ([point[0], point[1]] as [number, number])
            : null;
      if (corner === null) {
        continue;
      }
      if (!placed) {
        axis[endIndex(end)] = corner;
        placed = true;
      }
      const otherAxis = moved.get(other.entityId) ?? other.axis;
      const next: [readonly [number, number], readonly [number, number]] = [
        otherAxis[0],
        otherAxis[1],
      ];
      next[endIndex(partner.end)] = corner;
      moved.set(other.entityId, next);
    }
  }
  moved.set(wall.entityId, axis);
  return moved;
}
