/*
 * The 2D arithmetic of the frontend in project coordinates (metres): a point, the distance,
 * the dot and the cross product, the crossing of two lines and of a line with a circle, and
 * the tolerances that decide when two of them are the same. The preview, the input aids, the
 * marquee and the edit actions use it instead of their own helpers and epsilon literals. It
 * knows neither walls nor three.js.
 */

/** A point in plan in project coordinates, in metres; x points right, y up. Also a vector. */
export interface Point {
  readonly x: number;
  readonly y: number;
}

/** A straight line without end through `origin` along `direction`, a unit vector. */
export interface DirectedLine {
  readonly origin: Point;
  readonly direction: Point;
}

/** A circle, `radius` in metres. */
export interface Circle {
  readonly centre: Point;
  readonly radius: number;
}

/**
 * The tolerance of plan geometry: two lines whose angle has a sine up to this are parallel, a
 * point up to this many metres from a line, a point or a cut lies on it. As in the Project
 * Kernel (`plane::TOLERANCE` in `crates/project-kernel/src/plane.rs`, `CONNECTION_TOLERANCE` and `COLLINEAR_TOLERANCE` there); change
 * both together.
 */
export const PLANE_TOLERANCE = 1e-9;

/**
 * The coarser tolerance of the snaps, in metres: a point closer than this to a line lies on
 * it, e.g. a snap point on the direction snapped with Shift, a crossing on a line of the
 * construction grid, or a point on the circle of an arc.
 */
export const SNAP_TOLERANCE = 1e-6;

/** The dot product of the vectors `a` and `b`. */
export function dot(a: Point, b: Point): number {
  return a.x * b.x + a.y * b.y;
}

/** The cross product of the vectors `a` and `b`: positive if `b` lies counter-clockwise of `a`. */
export function cross(a: Point, b: Point): number {
  return a.x * b.y - a.y * b.x;
}

/**
 * Below this, the cross product of two vectors in m² counts as zero: the points lie on one
 * line.
 */
export const AREA_TOLERANCE = 1e-12;

/** The distance between `a` and `b`. */
export function distance(a: Point, b: Point): number {
  return Math.hypot(a.x - b.x, a.y - b.y);
}

/** The cross product of `b − a` and `c − a`: positive if `c` lies left of the way to `b`. */
export function orientation(a: Point, b: Point, c: Point): number {
  return (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
}

/** Whether `a` and `b` are the same point, within {@link PLANE_TOLERANCE} on both axes. */
export function samePoint(a: Point, b: Point): boolean {
  return Math.abs(a.x - b.x) < PLANE_TOLERANCE && Math.abs(a.y - b.y) < PLANE_TOLERANCE;
}

/** Whether `point` lies on the segment from `a` to `b`, its ends included. */
export function onSegment(point: Point, a: Point, b: Point): boolean {
  return (
    Math.abs(orientation(a, b, point)) <= AREA_TOLERANCE &&
    point.x >= Math.min(a.x, b.x) - PLANE_TOLERANCE &&
    point.x <= Math.max(a.x, b.x) + PLANE_TOLERANCE &&
    point.y >= Math.min(a.y, b.y) - PLANE_TOLERANCE &&
    point.y <= Math.max(a.y, b.y) + PLANE_TOLERANCE
  );
}

/** The distance of `point` from `line`, across it. */
export function distanceFromLine(line: DirectedLine, point: Point): number {
  const { origin, direction } = line;
  return Math.abs((point.x - origin.x) * direction.y - (point.y - origin.y) * direction.x);
}

/** Where two lines cross: the point and how far along each, as a share of its two points. */
export interface LineCrossing {
  readonly point: Point;
  /** From the first point of the first line (0) to its second (1); beyond them outside. */
  readonly along: number;
  /** The same on the second line. */
  readonly alongOther: number;
}

/**
 * Where the straight lines through the points of `a` and through those of `b`, extended
 * without end, cross; `null` for lines parallel within {@link PLANE_TOLERANCE} or a line of
 * length zero.
 */
export function lineCrossing(
  a: readonly [Point, Point],
  b: readonly [Point, Point],
): LineCrossing | null {
  const [adx, ady] = [a[1].x - a[0].x, a[1].y - a[0].y];
  const [bdx, bdy] = [b[1].x - b[0].x, b[1].y - b[0].y];
  const sine = adx * bdy - ady * bdx;
  if (Math.abs(sine) <= PLANE_TOLERANCE * Math.hypot(adx, ady) * Math.hypot(bdx, bdy)) {
    return null;
  }
  const [ox, oy] = [b[0].x - a[0].x, b[0].y - a[0].y];
  const along = (ox * bdy - oy * bdx) / sine;
  return {
    point: { x: a[0].x + along * adx, y: a[0].y + along * ady },
    along,
    alongOther: (ox * ady - oy * adx) / sine,
  };
}

/**
 * Where the straight line through `from` and `to`, extended without end, crosses `circle`:
 * how far from `from` towards `to`, in metres, in increasing order. Two crossings, none if the
 * line only touches the circle or misses it, or if `from` and `to` are the same point.
 */
export function circleLineCrossings(circle: Circle, from: Point, to: Point): number[] {
  const length = distance(from, to);
  if (!(length > 0)) {
    return [];
  }
  const unit = { x: (to.x - from.x) / length, y: (to.y - from.y) / length };
  const toCentre = { x: circle.centre.x - from.x, y: circle.centre.y - from.y };
  const foot = dot(toCentre, unit);
  const beside = cross(unit, toCentre);
  const halfChordSquared = circle.radius * circle.radius - beside * beside;
  return halfChordSquared > 0
    ? [foot - Math.sqrt(halfChordSquared), foot + Math.sqrt(halfChordSquared)]
    : [];
}
