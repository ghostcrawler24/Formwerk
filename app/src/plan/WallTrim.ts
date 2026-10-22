/**
 * „Stutzen“ in plan, by the rule of the Project Kernel (`crates/project-kernel/src/wall_trim.rs`):
 * the part of a straight wall around a point on it lies between the nearest crossings of its
 * reference line (the axis) with the reference lines of the other straight walls of its
 * Storey, or between the nearest crossing and its end. A crossing counts strictly between the
 * ends of the trimmed wall and anywhere on the other reference line, its ends included. The
 * preview of the floor plan and the mock of the backend both use it; change both together
 * with the kernel.
 */

import { axisArc, axisLength, type PlanAxis, type PlanWall } from "./WallPlan";

/** Like `CONNECTION_TOLERANCE` of the kernel, in metres. */
const TOLERANCE = 1e-9;

/** Below this sine of the angle between two axes they count as parallel and do not cross. */
const PARALLEL_SINE = 1e-9;

/** A wall of the scene that can trim or be trimmed. */
export type TrimmableWall = PlanWall & { readonly entityId: string };

/** Where the reference line of another wall crosses the trimmed axis. */
export interface TrimCut {
  /** Distance from the start of the trimmed axis, in metres. */
  readonly along: number;
  /** The crossing in plan, `[x, y]`, rounded to 1e-9 m like the kernel. */
  readonly point: [number, number];
  /** IDs of the walls whose reference lines cross there. */
  readonly wallIds: readonly string[];
}

/**
 * The part cut off: from the cut `from` (the start of the axis without one) to the cut `to`
 * (its end without one). With both it is a middle piece, which leaves two walls.
 */
export interface TrimmedPart {
  readonly from: TrimCut | null;
  readonly to: TrimCut | null;
}

/** Why a wall cannot be trimmed at a point. */
export type TrimRefusal = "arc" | "outside" | "uncrossed";

/**
 * The part of `wall` that „Stutzen“ at `point` cuts off, crossed by the other walls among
 * `walls` (those of its Storey), or why there is none: an arc wall, a point whose foot does
 * not lie between the ends of the axis, or no crossing wall.
 */
export function trimmedPart(
  wall: TrimmableWall,
  point: readonly [number, number],
  walls: readonly TrimmableWall[],
): TrimmedPart | TrimRefusal {
  if (axisArc(wall) !== null) {
    return "arc";
  }
  const [[startX, startY], [endX, endY]] = wall.axis;
  const length = axisLength(wall.axis);
  const [ux, uy] = [(endX - startX) / length, (endY - startY) / length];
  const at = (point[0] - startX) * ux + (point[1] - startY) * uy;
  if (!(at > 0 && at < length)) {
    return "outside";
  }
  const cuts = crossings(wall, walls);
  const before = cuts.filter((cut) => cut.along < at).at(-1) ?? null;
  const beyond = cuts.find((cut) => cut.along > at) ?? null;
  if (before === null && beyond === null) {
    return "uncrossed";
  }
  return { from: before, to: beyond };
}

/** The crossings of the axis of `wall` with the other straight walls of `walls`, in order. */
function crossings(wall: TrimmableWall, walls: readonly TrimmableWall[]): TrimCut[] {
  const [[startX, startY], [endX, endY]] = wall.axis;
  const length = axisLength(wall.axis);
  const own = [endX - startX, endY - startY] as const;
  const cross = (u: readonly number[], v: readonly number[]) => u[0] * v[1] - u[1] * v[0];
  const round = (metres: number) => Math.round(metres * 1e9) / 1e9 + 0;
  const found: { along: number; wallId: string }[] = [];
  for (const other of walls) {
    if (other.entityId === wall.entityId || axisArc(other) !== null) {
      continue;
    }
    const [[ax, ay], [bx, by]] = other.axis;
    const direction = [bx - ax, by - ay];
    const otherLength = axisLength(other.axis as PlanAxis);
    const denominator = cross(own, direction);
    if (Math.abs(denominator) <= PARALLEL_SINE * length * otherLength) {
      continue;
    }
    const offset = [ax - startX, ay - startY];
    const along = round((cross(offset, direction) / denominator) * length);
    const share = cross(offset, own) / denominator;
    const tolerance = TOLERANCE / otherLength;
    const onOther = share >= -tolerance && share <= 1 + tolerance;
    if (onOther && along > TOLERANCE && round(length - along) > TOLERANCE) {
      found.push({ along, wallId: other.entityId });
    }
  }
  found.sort((a, b) => a.along - b.along);
  const cuts: TrimCut[] = [];
  for (const { along, wallId } of found) {
    const last = cuts.at(-1);
    if (last !== undefined && Math.abs(last.along - along) <= TOLERANCE) {
      cuts[cuts.length - 1] = { ...last, wallIds: [...last.wallIds, wallId] };
      continue;
    }
    cuts.push({
      along,
      point: [round(startX + (along / length) * own[0]), round(startY + (along / length) * own[1])],
      wallIds: [wallId],
    });
  }
  return cuts;
}
