/**
 * Walls in plan as plain numbers, for every part of the UI that hits, previews or fakes a
 * wall: the viewport (its hotspots), the modes of the floor plan (their previews) and the mock
 * of the backend (its meshes). Where the long faces of a wall lie follows the rule of the
 * Project Kernel (`ReferenceSide::faces_across_axis` in
 * `crates/project-kernel/src/derivation.rs`), so that the UI shows what the core builds;
 * change both together. It knows neither three.js nor `BackendClient`, so the viewport and the
 * mock can both use it; a `SceneWall` of `BackendClient` is a {@link PlanWall}.
 */

/** A point in plan in project coordinates, in metres; x points right, y up. */
export interface PlanPoint {
  readonly x: number;
  readonly y: number;
}

/** One end of a wall's axis: its first or its last point. */
export type WallEnd = "start" | "end";

/** Both ends of an axis, start first. */
export const WALL_ENDS: readonly WallEnd[] = ["start", "end"];

/**
 * Which line of a wall its axis is, looking from its start to its end point: `"left"`, the
 * left long edge, the body lies to its right; `"right"` the other way round; `"center"`, the
 * axis lies in the middle of the body.
 */
export type ReferenceSide = "left" | "right" | "center";

/** Start and end point of an axis as [x, y], in project coordinates (metres). */
export type PlanAxis = readonly [readonly [number, number], readonly [number, number]];

/** A straight wall in plan: its axis, which is its reference line, and its body around it. */
export interface PlanWall {
  readonly axis: PlanAxis;
  /** Total thickness across the axis, in metres. */
  readonly thickness: number;
  readonly referenceSide: ReferenceSide;
}

/** The index of the point of `end` in an axis: 0 for the start, 1 for the end. */
export function endIndex(end: WallEnd): 0 | 1 {
  return end === "start" ? 0 : 1;
}

/** The point of `end` of `axis`, as [x, y]. */
export function axisPoint(axis: PlanAxis, end: WallEnd): readonly [number, number] {
  return axis[endIndex(end)];
}

/**
 * How far the right and the left long face of a wall of `thickness` lie from its axis,
 * measured across the axis towards its left, by its Reference Side: `[-thickness, 0]` for
 * `left`, `[0, thickness]` for `right`, `[-thickness / 2, thickness / 2]` for `center`.
 */
export function facesAcrossAxis(referenceSide: ReferenceSide, thickness: number): [number, number] {
  switch (referenceSide) {
    case "left":
      return [-thickness, 0];
    case "right":
      return [0, thickness];
    case "center":
      return [-thickness / 2, thickness / 2];
  }
}

/** The length of `axis` in plan, in metres. */
export function axisLength(axis: PlanAxis): number {
  const [[startX, startY], [endX, endY]] = axis;
  return Math.hypot(endX - startX, endY - startY);
}

/**
 * A point closer than this to the line through an axis, in metres, lies on it, as in the
 * Project Kernel (`COLLINEAR_TOLERANCE` in `crates/project-kernel/src/wall_split.rs`): a new
 * point of the wall there makes no new corner, so „Wand teilen“ is no change; change both
 * together.
 */
export const COLLINEAR_TOLERANCE = 1e-9;

/**
 * Whether `point` lies on the line through `axis`, beyond its ends as well, within
 * `tolerance` metres; by default {@link COLLINEAR_TOLERANCE}, the rule of the Project Kernel.
 */
export function onLineOfAxis(
  axis: PlanAxis,
  point: readonly [number, number],
  tolerance = COLLINEAR_TOLERANCE,
): boolean {
  const [[startX, startY], [endX, endY]] = axis;
  const across =
    ((endX - startX) * (point[1] - startY) - (endY - startY) * (point[0] - startX)) /
    axisLength(axis);
  return Math.abs(across) <= tolerance;
}

/**
 * The unit vector to the left of `axis`, looking from its start to its end point; (0, 0) for
 * an axis of length zero.
 */
export function leftOfAxis(axis: PlanAxis): PlanPoint {
  const [[startX, startY], [endX, endY]] = axis;
  const length = Math.hypot(endX - startX, endY - startY);
  return length === 0
    ? { x: 0, y: 0 }
    : { x: -(endY - startY) / length + 0, y: (endX - startX) / length + 0 };
}

/**
 * The footprint of `wall`, its four corners counter-clockwise seen from above: on the right
 * long face at the start and at the end of the axis, then on the left long face at the end and
 * at the start.
 */
export function footprint(wall: PlanWall): [PlanPoint, PlanPoint, PlanPoint, PlanPoint] {
  const [[startX, startY], [endX, endY]] = wall.axis;
  const left = leftOfAxis(wall.axis);
  const [rightFace, leftFace] = facesAcrossAxis(wall.referenceSide, wall.thickness);
  const beside = (x: number, y: number, across: number): PlanPoint => ({
    x: x + left.x * across,
    y: y + left.y * across,
  });
  return [
    beside(startX, startY, rightFace),
    beside(endX, endY, rightFace),
    beside(endX, endY, leftFace),
    beside(startX, startY, leftFace),
  ];
}
