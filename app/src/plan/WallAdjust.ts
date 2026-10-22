/**
 * „Anpassen“ in plan, by the rule of the Project Kernel
 * (`crates/project-kernel/src/wall_adjust.rs`): the end of each straight wall nearer to the
 * line through the reference line of a straight target wall goes onto that line, where the
 * axes cross, and is connected to the target as a T strictly between its ends, as a corner on
 * one of its ends, and else not at all. A wall parallel to the target stays. The preview of
 * the floor plan and the mock of the backend both use it, the mock its {@link intersection}
 * also for „Ecken zusammenfügen“ and „Versetzen“; change them together with the kernel.
 */

import { axisPoint, WALL_ENDS, type PlanAxis, type PlanWall, type WallEnd } from "./WallPlan";

/** Like `CONNECTION_TOLERANCE` of the kernel, in metres. */
const TOLERANCE = 1e-9;

/**
 * Where the lines through the axes `a` and `b` cross, rounded to 1e-9 m like the kernel;
 * `null` if they are parallel by its tolerance (or an axis has no length).
 */
export function intersection(a: PlanAxis, b: PlanAxis): [number, number] | null {
  const [ax, ay] = [a[1][0] - a[0][0], a[1][1] - a[0][1]];
  const [bx, by] = [b[1][0] - b[0][0], b[1][1] - b[0][1]];
  const denominator = ax * by - ay * bx;
  if (Math.abs(denominator) <= 1e-9 * Math.hypot(ax, ay) * Math.hypot(bx, by)) {
    return null;
  }
  const along = ((b[0][0] - a[0][0]) * by - (b[0][1] - a[0][1]) * bx) / denominator;
  const round = (metres: number) => Math.round(metres * 1e9) / 1e9 + 0;
  return [round(a[0][0] + along * ax), round(a[0][1] + along * ay)];
}

/** The end of `axis` nearer to `point`; at the same distance the end, like the kernel. */
export function nearerEnd(axis: PlanAxis, point: readonly [number, number]): WallEnd {
  const distance = ([x, y]: readonly number[]) => Math.hypot(x - point[0], y - point[1]);
  return distance(axis[0]) < distance(axis[1]) ? "start" : "end";
}

/** A wall of the scene that can be adjusted or be the target. */
export type AdjustableWall = PlanWall & { readonly entityId: string };

/** How an adjusted end is connected to the target: as a T, as a corner on its end, or not. */
export type AdjustJoint =
  | { readonly kind: "tee" }
  | { readonly kind: "corner"; readonly end: WallEnd }
  | null;

/** One wall of „Anpassen“ that is not parallel to the target. */
export interface AdjustedWall {
  readonly wall: AdjustableWall;
  /** The end that goes onto the target's line. */
  readonly end: WallEnd;
  /** Its axis afterwards; the same as before if the end lies on the line already. */
  readonly axis: PlanAxis;
  /** Whether the end moves. */
  readonly moved: boolean;
  readonly joint: AdjustJoint;
}

/**
 * „Anpassen“ of `walls` to `target`, both straight: the walls that go up to it, in their
 * order, and the IDs of those parallel to it, which stay.
 */
export function adjustedWalls(
  walls: readonly AdjustableWall[],
  target: AdjustableWall,
): { readonly adjusted: readonly AdjustedWall[]; readonly parallel: readonly string[] } {
  const adjusted: AdjustedWall[] = [];
  const parallel: string[] = [];
  for (const wall of walls) {
    const point = intersection(wall.axis, target.axis);
    if (point === null) {
      parallel.push(wall.entityId);
      continue;
    }
    const end = nearerEnd(wall.axis, point);
    const [x, y] = axisPoint(wall.axis, end);
    const axis: PlanAxis = end === "start" ? [point, wall.axis[1]] : [wall.axis[0], point];
    adjusted.push({
      wall,
      end,
      axis,
      moved: x !== point[0] || y !== point[1],
      joint: jointAt(point, target),
    });
  }
  return { adjusted, parallel };
}

/** How an end at `point`, on the line of `target`, is connected to it. */
function jointAt(point: readonly [number, number], target: AdjustableWall): AdjustJoint {
  const corner = WALL_ENDS.find((end) => {
    const [x, y] = axisPoint(target.axis, end);
    return Math.hypot(x - point[0], y - point[1]) <= TOLERANCE;
  });
  if (corner !== undefined) {
    return { kind: "corner", end: corner };
  }
  const [[startX, startY], [endX, endY]] = target.axis;
  const length = Math.hypot(endX - startX, endY - startY);
  const along =
    ((point[0] - startX) * (endX - startX) + (point[1] - startY) * (endY - startY)) / length;
  const round = (metres: number) => Math.round(metres * 1e9) / 1e9 + 0;
  return round(along) > TOLERANCE && round(length - along) > TOLERANCE ? { kind: "tee" } : null;
}
