import type { ProjectPoint } from "../viewport";

/*
 * Plain vector arithmetic in plan for the drawing aid (`DrawingAid.ts`) and the grid snap
 * (`GridSnap.ts`): points and directions in project coordinates, in metres.
 */

/** A straight line without end through `origin` along `direction`, a unit vector. */
export interface DirectedLine {
  readonly origin: ProjectPoint;
  readonly direction: ProjectPoint;
}

/**
 * A point closer than this to a line, in metres, lies on it: e.g. a snap point on the
 * direction snapped with Shift, or a crossing on a line of the construction grid.
 */
export const ON_LINE_METRES = 1e-6;

export function dot(a: ProjectPoint, b: ProjectPoint): number {
  return a.x * b.x + a.y * b.y;
}

/** The distance between `a` and `b`. */
export function distanceBetween(a: ProjectPoint, b: ProjectPoint): number {
  return Math.hypot(a.x - b.x, a.y - b.y);
}

/** The distance of `point` from `line`, across it. */
export function distanceFromLine(line: DirectedLine, point: ProjectPoint): number {
  const { origin, direction } = line;
  return Math.abs((point.x - origin.x) * direction.y - (point.y - origin.y) * direction.x);
}
