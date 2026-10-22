/**
 * Walls in plan as plain numbers, for every part of the UI that hits, previews or fakes a
 * wall: the viewport (its hotspots), the modes of the floor plan (their previews) and the mock
 * of the backend (its meshes). Where the long faces of a wall lie comes from the scene: its
 * total thickness and where its reference line lies from its left face, which the Project
 * Kernel resolves from the Reference Side; the UI does not repeat that rule. It knows neither
 * three.js nor `BackendClient`, so the viewport and the mock can both use it; a `SceneWall` of
 * `BackendClient` is a {@link PlanWall}.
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

/** Start and end point of an axis as [x, y], in project coordinates (metres). */
export type PlanAxis = readonly [readonly [number, number], readonly [number, number]];

/**
 * A wall in plan: its axis, which is its reference line, and its body around it. The axis runs
 * straight between its two points, or on a circular arc for an `arcAngle` other than 0.
 */
export interface PlanWall {
  readonly axis: PlanAxis;
  /**
   * Central angle of the arc the axis runs on, in degrees: positive bulges to the left, seen
   * from the start to the end point, negative to the right; 0 or none for a straight wall.
   */
  readonly arcAngle?: number;
  /** Total thickness across the axis, in metres. */
  readonly thickness: number;
  /**
   * Where the axis, the reference line, lies in the body: its distance from the left long face
   * across the axis, from 0 to `thickness`, looking from its start to its end point (metres).
   */
  readonly referenceOffset: number;
}

/**
 * `metres` rounded to 1e-9 m like a coordinate the Project Kernel writes
 * (`round_coordinate` in `crates/project-kernel/src/numerical_interpretation.rs`), without
 * a negative zero.
 */
export function roundCoordinate(metres: number): number {
  return Math.round(metres * 1e9) / 1e9 + 0;
}

/** `point` with both coordinates rounded by {@link roundCoordinate}; `null` stays `null`. */
export function roundedPoint(point: readonly [number, number] | null): [number, number] | null {
  return point === null ? null : [roundCoordinate(point[0]), roundCoordinate(point[1])];
}

/**
 * Parallel within this sine of the angle between two lines, as in the Project Kernel
 * (`PARALLEL_SINE` in `crates/project-kernel/src/corner_join.rs`): for the intersection snap,
 * „Messen“ between two walls, „Schnittpunkt“, „Anpassen“, „Versetzen“ and „Stutzen“.
 */
export const PARALLEL_SINE = 1e-9;

/**
 * Where the straight lines through the points of `a` and of `b`, e.g. the axes of two walls,
 * extended without end, cross, as [x, y]; `null` for lines parallel within
 * {@link PARALLEL_SINE} or an axis of length zero. Where the kernel puts a corner there, it
 * rounds it (see {@link roundedPoint}).
 */
export function lineCrossing(a: PlanAxis, b: PlanAxis): [number, number] | null {
  const [[ax, ay], [aEndX, aEndY]] = a;
  const [[bx, by], [bEndX, bEndY]] = b;
  const [adx, ady] = [aEndX - ax, aEndY - ay];
  const [bdx, bdy] = [bEndX - bx, bEndY - by];
  const cross = adx * bdy - ady * bdx;
  if (Math.abs(cross) <= PARALLEL_SINE * Math.hypot(adx, ady) * Math.hypot(bdx, bdy)) {
    return null;
  }
  const share = ((bx - ax) * bdy - (by - ay) * bdx) / cross;
  return [ax + share * adx, ay + share * ady];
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
 * How far the right and the left long face of `wall` lie from its axis, measured across the
 * axis towards its left: `[referenceOffset - thickness, referenceOffset]`.
 */
export function facesAcrossAxis(
  wall: Pick<PlanWall, "thickness" | "referenceOffset">,
): [number, number] {
  return [wall.referenceOffset - wall.thickness, wall.referenceOffset];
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
 * The footprint of `wall`, its corners counter-clockwise seen from above: on the right long
 * face from the start to the end of the axis, then on the left long face from the end to the
 * start. A straight wall has four corners; on an arc wall the long faces are arcs, split into
 * chords no farther than {@link CHORD_TOLERANCE} from them.
 */
export function footprint(wall: PlanWall): PlanPoint[] {
  const [rightFace, leftFace] = facesAcrossAxis(wall);
  const arc = axisArc(wall);
  // Both faces at the same positions along the arc, those of the outer face, which needs
  // the most; so each corner on the right face has its partner on the left one.
  const [right, left] = [rightFace, leftFace].map((across) =>
    arc === null ? [0, axisLength(wall.axis)] : arcStations(arc, across),
  );
  const stations = right.length >= left.length ? right : left;
  const beside = (along: number, across: number): PlanPoint => {
    const [x, y] = pointBeside(wall, along, across);
    return { x, y };
  };
  return [
    ...stations.map((along) => beside(along, rightFace)),
    ...[...stations].reverse().map((along) => beside(along, leftFace)),
  ];
}

/**
 * Largest distance of a chord from its arc when an arc wall is drawn as a polyline (metres),
 * like the core's plan cut (`CHORD_TOLERANCE` in `crates/geometry/src/lib.rs`).
 */
export const CHORD_TOLERANCE = 0.001;

/**
 * The circular arc of the axis of an arc wall, as the Project Kernel works it out (`AxisArc`
 * in `crates/project-kernel/src/axis_arc.rs`); change both together. Angles in radians.
 */
export interface PlanArc {
  readonly centre: PlanPoint;
  readonly radius: number;
  /** Angle of the start point, seen from the centre. */
  readonly startAngle: number;
  /** Signed angle from start to end, positive counter-clockwise; bulging left runs clockwise. */
  readonly sweep: number;
}

/** The axis of a wall and its arc angle, all that its reference line needs. */
export type PlanLine = Pick<PlanWall, "axis" | "arcAngle">;

/**
 * The arc of `wall`'s axis; `null` for a straight wall (an arc angle of 0 or none, or not a
 * number with a magnitude below 360) and for an axis of length zero.
 */
export function axisArc(wall: PlanLine): PlanArc | null {
  const arcAngle = wall.arcAngle ?? 0;
  const length = axisLength(wall.axis);
  if (arcAngle === 0 || !(Math.abs(arcAngle) < 360) || !(length > 0)) {
    return null;
  }
  const [[startX, startY], [endX, endY]] = wall.axis;
  const half = (arcAngle * Math.PI) / 360;
  const left = leftOfAxis(wall.axis);
  // The centre lies behind the chord, seen from the arc, for less than a half circle.
  const behind = ((length / 2) * Math.cos(half)) / Math.sin(half);
  const centre = {
    x: (startX + endX) / 2 - left.x * behind,
    y: (startY + endY) / 2 - left.y * behind,
  };
  return {
    centre,
    radius: length / 2 / Math.abs(Math.sin(half)),
    startAngle: Math.atan2(startY - centre.y, startX - centre.x),
    sweep: (-arcAngle * Math.PI) / 180,
  };
}

/**
 * The arc angle (degrees, as `arcAngle`) of the arc from the start to the end of `axis` that
 * runs through `point`: 360° less twice the angle at `point` between the ends, positive if
 * `point` lies to the left of the chord, like the Project Kernel (`AxisArc::angle_through`
 * in `crates/project-kernel/src/axis_arc.rs`); change both together. 0 for a point on the
 * line through the ends, through which no arc runs.
 */
export function arcAngleThrough(axis: PlanAxis, point: readonly [number, number]): number {
  const [[startX, startY], [endX, endY]] = axis;
  const side = (endX - startX) * (point[1] - startY) - (endY - startY) * (point[0] - startX);
  if (side === 0 || !Number.isFinite(side)) {
    return 0;
  }
  const [ax, ay] = [startX - point[0], startY - point[1]];
  const [bx, by] = [endX - point[0], endY - point[1]];
  const inscribed = Math.atan2(Math.abs(ax * by - ay * bx), ax * bx + ay * by);
  return Math.sign(side) * (360 - (2 * inscribed * 180) / Math.PI);
}

/** The length of `wall`'s reference line in plan: of the arc, or of the straight axis. */
export function wallLength(wall: PlanLine): number {
  const arc = axisArc(wall);
  return arc === null ? axisLength(wall.axis) : arc.radius * Math.abs(arc.sweep);
}

/** The radius of `arc` `across` metres beside it towards its left: larger outside the bend. */
function radiusAcross(arc: PlanArc, across: number): number {
  return arc.radius - Math.sign(arc.sweep) * across;
}

/**
 * The point `along` metres along `wall`'s reference line from its start and `across` metres
 * beside it towards its left, as [x, y].
 */
export function pointBeside(wall: PlanLine, along: number, across: number): [number, number] {
  const arc = axisArc(wall);
  if (arc === null) {
    const [[startX, startY], [endX, endY]] = wall.axis;
    const length = axisLength(wall.axis);
    const share = length === 0 ? 0 : along / length;
    const left = leftOfAxis(wall.axis);
    return [
      startX + share * (endX - startX) + left.x * across,
      startY + share * (endY - startY) + left.y * across,
    ];
  }
  const angle = arc.startAngle + (Math.sign(arc.sweep) * along) / arc.radius;
  const radius = radiusAcross(arc, across);
  return [arc.centre.x + radius * Math.cos(angle), arc.centre.y + radius * Math.sin(angle)];
}

/**
 * The unit vector to the left of `wall`'s reference line at the start and at the end of its
 * axis: across the straight axis, or radial on an arc.
 */
export function leftAtEnds(wall: PlanLine): [PlanPoint, PlanPoint] {
  const arc = axisArc(wall);
  if (arc === null) {
    const left = leftOfAxis(wall.axis);
    return [left, left];
  }
  const outwards = -Math.sign(arc.sweep);
  const leftAt = (angle: number): PlanPoint => ({
    x: outwards * Math.cos(angle),
    y: outwards * Math.sin(angle),
  });
  return [leftAt(arc.startAngle), leftAt(arc.startAngle + arc.sweep)];
}

/**
 * Where `point` lies from `wall` in plan: how far along its reference line from its start
 * (`along`), how far beside it towards its left (`across`, as {@link facesAcrossAxis}
 * measures), and the length of the line. On an arc, `along` is measured on the arc: from 0 to
 * the length between the ends, beyond the length elsewhere. For an axis of length zero,
 * `along` is 0.
 */
export function alongAndAcross(
  wall: PlanLine,
  point: PlanPoint,
): { along: number; across: number; length: number } {
  const arc = axisArc(wall);
  if (arc === null) {
    const [[startX, startY], [endX, endY]] = wall.axis;
    const length = axisLength(wall.axis);
    const left = leftOfAxis(wall.axis);
    const [dx, dy] = [point.x - startX, point.y - startY];
    const along = length === 0 ? 0 : (dx * (endX - startX) + dy * (endY - startY)) / length;
    return { along, across: dx * left.x + dy * left.y, length };
  }
  const direction = Math.sign(arc.sweep);
  const [dx, dy] = [point.x - arc.centre.x, point.y - arc.centre.y];
  const turned = direction * (Math.atan2(dy, dx) - arc.startAngle);
  const angle = ((turned % (2 * Math.PI)) + 2 * Math.PI) % (2 * Math.PI);
  return {
    along: angle * arc.radius,
    across: -direction * (Math.hypot(dx, dy) - arc.radius),
    length: arc.radius * Math.abs(arc.sweep),
  };
}

/**
 * The positions along `arc`, from 0 to its length, of the corners of the polyline that follows
 * it `across` metres beside it, no farther than {@link CHORD_TOLERANCE} from it.
 */
function arcStations(arc: PlanArc, across: number): number[] {
  const radius = Math.max(radiusAcross(arc, across), CHORD_TOLERANCE);
  const length = arc.radius * Math.abs(arc.sweep);
  // A chord over the angle φ lies r · (1 − cos(φ / 2)) from the arc.
  const largestStep = 2 * Math.acos(1 - CHORD_TOLERANCE / radius);
  const steps = Math.max(1, Math.ceil(Math.abs(arc.sweep) / largestStep));
  return Array.from({ length: steps + 1 }, (_, step) => (length * step) / steps);
}

/**
 * The reference line of `wall` as a polyline from the start to the end point of its axis: the
 * two points of a straight axis, or the arc split into chords no farther than
 * {@link CHORD_TOLERANCE} from it, its ends exactly the points of the axis.
 */
export function referenceLinePoints(wall: PlanLine): PlanPoint[] {
  const [start, end] = wall.axis.map(([x, y]) => ({ x, y }));
  const arc = axisArc(wall);
  if (arc === null) {
    return [start, end];
  }
  const inner = arcStations(arc, 0)
    .slice(1, -1)
    .map((along) => {
      const [x, y] = pointBeside(wall, along, 0);
      return { x, y };
    });
  return [start, ...inner, end];
}
