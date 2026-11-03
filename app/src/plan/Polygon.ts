/*
 * 2D polygons in plan (#303, #304), e.g. the outline of a slab: a closed ring of corners, the
 * last one joined back to the first, each with the bulge of the piece to the next corner (0
 * straight, else a circular arc). Its area, its polyline, whether it crosses itself and where
 * two of its pieces meet, by the same rules as the Project Kernel
 * (`crates/project-kernel/src/polygon.rs`) and the same tolerance; change both together. The
 * mock of the backend checks a new slab with it.
 */

import { PLANE_TOLERANCE } from "./Plane";
import { CHORD_TOLERANCE } from "./WallPlan";

type Corner = readonly [number, number];

/**
 * A corner of a ring and the bulge of the piece from it to the next corner: the tangent of a
 * quarter of the arc's central angle, positive counter-clockwise (as in DXF), 0 straight. A
 * circle is a ring of two corners with bulge 1.
 */
export interface Vertex {
  readonly point: Corner;
  readonly bulge: number;
}

/** The arc of a piece: its circle, the angle of its start and the signed angle it sweeps. */
export interface Arc {
  readonly centre: Corner;
  readonly radius: number;
  readonly startAngle: number;
  /** Radians, positive counter-clockwise. */
  readonly sweep: number;
}

/** One piece of a ring, from one corner to the next; `arc` `null` for a straight one. */
export interface Piece {
  readonly from: Corner;
  readonly to: Corner;
  readonly arc: Arc | null;
}

const TAU = 2 * Math.PI;
const add = (a: Corner, b: Corner): Corner => [a[0] + b[0], a[1] + b[1]];
const sub = (a: Corner, b: Corner): Corner => [a[0] - b[0], a[1] - b[1]];
const scale = (a: Corner, factor: number): Corner => [a[0] * factor, a[1] * factor];
const cross = (a: Corner, b: Corner): number => a[0] * b[1] - a[1] * b[0];
const dot = (a: Corner, b: Corner): number => a[0] * b[0] + a[1] * b[1];
const length = (a: Corner): number => Math.hypot(a[0], a[1]);
const distance = (a: Corner, b: Corner): number => length(sub(a, b));

/**
 * The arc from `from` to `to` with `bulge`; `null` for a bulge of 0, ends closer than
 * {@link PLANE_TOLERANCE} or a number that is not finite.
 */
export function arcOf(from: Corner, to: Corner, bulge: number): Arc | null {
  const chord = distance(from, to);
  if (bulge === 0 || !Number.isFinite(bulge) || !(chord > PLANE_TOLERANCE && Number.isFinite(chord))) {
    return null;
  }
  const along = sub(to, from);
  const left: Corner = [-along[1], along[0]];
  // The centre lies left of the chord by half of it times (1 - b²) / 2b, the cotangent of half
  // the sweep.
  const centre = add(scale(add(from, to), 0.5), scale(left, (1 - bulge * bulge) / (4 * bulge)));
  return {
    centre,
    radius: (chord * (1 + bulge * bulge)) / (4 * Math.abs(bulge)),
    startAngle: Math.atan2(from[1] - centre[1], from[0] - centre[0]),
    sweep: 4 * Math.atan(bulge),
  };
}

/** The middle of the piece from `from` to `to` with `bulge`: of its arc, or of the straight piece. */
export function arcMiddle(from: Corner, to: Corner, bulge: number): Corner {
  const along = sub(to, from);
  // Right of the chord for a positive bulge, as far as half the chord times the bulge.
  return add(scale(add(from, to), 0.5), scale([along[1], -along[0]], bulge / 2));
}

/**
 * The bulge of a piece drawn as a wall with the arc angle `arcAngle` (degrees, positive
 * bulging left, see `placement.arcAngle`): a quarter of the central angle the other way round,
 * rounded to 12 places so that a half circle is 1; 0 for a straight one.
 */
export function bulgeOfArcAngle(arcAngle: number): number {
  return Math.round(Math.tan((-arcAngle * Math.PI) / 720) * 1e12) / 1e12 + 0;
}

/** The point of the circle of `arc` at `angle`, seen from its centre. */
function pointAt(arc: Arc, angle: number): [number, number] {
  return [arc.centre[0] + arc.radius * Math.cos(angle), arc.centre[1] + arc.radius * Math.sin(angle)];
}

/** Whether `point`, a point of the circle of `arc`, lies on it, its ends included. */
function arcContains(arc: Arc, point: Corner): boolean {
  const angle = Math.atan2(point[1] - arc.centre[1], point[0] - arc.centre[0]);
  const turned = remEuclid((angle - arc.startAngle) * Math.sign(arc.sweep), TAU);
  const tolerance = PLANE_TOLERANCE / arc.radius;
  return turned <= Math.abs(arc.sweep) + tolerance || turned >= TAU - tolerance;
}

/** `value` modulo `modulus`, never negative, like Rust's `rem_euclid`. */
function remEuclid(value: number, modulus: number): number {
  const rest = value % modulus;
  return rest < 0 ? rest + modulus : rest;
}

/** Whether `point`, a point of the line or circle of `piece`, lies on it, its ends included. */
function pieceContains(piece: Piece, point: Corner): boolean {
  if (piece.arc !== null) {
    return arcContains(piece.arc, point);
  }
  const along = sub(piece.to, piece.from);
  const span = length(along);
  const share = dot(sub(point, piece.from), along) / (span * span);
  const tolerance = PLANE_TOLERANCE / span;
  return share >= -tolerance && share <= 1 + tolerance;
}

/** The direction the arc runs in at `angle` (not of unit length). */
function tangentAt(arc: Arc, angle: number): Corner {
  return scale([-Math.sin(angle), Math.cos(angle)], Math.sign(arc.sweep));
}

function leaving(piece: Piece): Corner {
  return piece.arc === null ? sub(piece.to, piece.from) : tangentAt(piece.arc, piece.arc.startAngle);
}

function arriving(piece: Piece): Corner {
  return piece.arc === null
    ? sub(piece.to, piece.from)
    : tangentAt(piece.arc, piece.arc.startAngle + piece.arc.sweep);
}

/** The pieces of the ring `vertices`, from each corner to the next, the last back to the first. */
export function ringPieces(vertices: readonly Vertex[]): Piece[] {
  return vertices.map(({ point, bulge }, index) => {
    const to = vertices[(index + 1) % vertices.length].point;
    return { from: point, to, arc: arcOf(point, to, bulge) };
  });
}

/**
 * The points the pieces `a` and `b` have in common: where they cross or touch; of pieces on one
 * line or one circle, the ends of each that lie on the other.
 */
export function crossings(a: Piece, b: Piece): Corner[] {
  let candidates: Corner[];
  if (a.arc === null && b.arc === null) {
    const shares = lineShares(a.from, a.to, b.from, b.to);
    candidates =
      shares !== null
        ? [add(a.from, scale(sub(a.to, a.from), shares))]
        : distanceFromLine(a.from, a.to, b.from) <= PLANE_TOLERANCE &&
            distanceFromLine(a.from, a.to, b.to) <= PLANE_TOLERANCE
          ? [a.from, a.to, b.from, b.to]
          : [];
  } else if (a.arc === null || b.arc === null) {
    const line = a.arc === null ? a : b;
    const arc = (a.arc ?? b.arc) as Arc;
    candidates = lineCircleCrossings(line.from, line.to, arc);
  } else if (onOneCircle(a.arc, b.arc)) {
    candidates = [a.from, a.to, b.from, b.to];
  } else {
    candidates = circleCrossings(a.arc, b.arc);
  }
  return candidates.filter((point) => pieceContains(a, point) && pieceContains(b, point));
}

/**
 * Where the lines through `a`–`b` and `c`–`d` cross, as the share of the way from `a` to `b`,
 * like `plane::line_shares`; `null` if they are parallel.
 */
function lineShares(a: Corner, b: Corner, c: Corner, d: Corner): number | null {
  const [first, second] = [sub(b, a), sub(d, c)];
  const denominator = cross(first, second);
  if (Number.isNaN(denominator) || Math.abs(denominator) <= PLANE_TOLERANCE * length(first) * length(second)) {
    return null;
  }
  const share = cross(sub(c, a), second) / denominator;
  return Number.isFinite(share) ? share : null;
}

/**
 * Where the line through `from` and `to` crosses the circle of `arc`, like
 * `plane::line_circle_crossings`: a touching line once, twice.
 */
function lineCircleCrossings(from: Corner, to: Corner, arc: Arc): Corner[] {
  const span = distance(from, to);
  if (!(span > 0 && Number.isFinite(span))) {
    return [];
  }
  const unit = scale(sub(to, from), 1 / span);
  const toCentre = sub(arc.centre, from);
  const foot = dot(toCentre, unit);
  const beside = cross(unit, toCentre);
  const halfChordSquared = arc.radius * arc.radius - beside * beside;
  if (Number.isNaN(halfChordSquared) || halfChordSquared < -PLANE_TOLERANCE) {
    return [];
  }
  const halfChord = Math.sqrt(Math.max(halfChordSquared, 0));
  return [foot - halfChord, foot + halfChord].map((at) => add(from, scale(unit, at)));
}

/** Where the circles of `a` and `b` cross, like `plane::circle_crossings`. */
function circleCrossings(a: Arc, b: Arc): Corner[] {
  const gap = distance(a.centre, b.centre);
  if (!(gap >= PLANE_TOLERANCE && Number.isFinite(gap))) {
    return [];
  }
  const along = (a.radius * a.radius - b.radius * b.radius + gap * gap) / (2 * gap);
  const heightSquared = a.radius * a.radius - along * along;
  if (Number.isNaN(heightSquared) || heightSquared < -PLANE_TOLERANCE) {
    return [];
  }
  const height = Math.sqrt(Math.max(heightSquared, 0));
  const unit = scale(sub(b.centre, a.centre), 1 / gap);
  const foot = add(a.centre, scale(unit, along));
  const left: Corner = [-unit[1], unit[0]];
  return [add(foot, scale(left, height)), add(foot, scale(left, -height))];
}

function distanceFromLine(from: Corner, to: Corner, point: Corner): number {
  const along = sub(to, from);
  return Math.abs(cross(along, sub(point, from)) / length(along));
}

function onOneCircle(a: Arc, b: Arc): boolean {
  return (
    distance(a.centre, b.centre) <= PLANE_TOLERANCE && Math.abs(a.radius - b.radius) <= PLANE_TOLERANCE
  );
}

/**
 * The area the ring `vertices` encloses, in square metres, its arcs counted exactly: positive
 * counter-clockwise seen from above, negative clockwise; 0 for fewer than two corners.
 */
export function signedArea(vertices: readonly Vertex[]): number {
  if (vertices.length < 2) {
    return 0;
  }
  return ringPieces(vertices).reduce((sum, { from, to, arc }) => {
    const chord = cross(from, to) / 2;
    return (
      sum +
      chord +
      (arc === null ? 0 : ((arc.radius * arc.radius) / 2) * (arc.sweep - Math.sin(arc.sweep)))
    );
  }, 0);
}

/** Whether the ring `vertices` has an arc, or three corners that do not lie on one line. */
export function enclosesArea(vertices: readonly Vertex[]): boolean {
  if (vertices.length >= 2 && ringPieces(vertices).some((piece) => piece.arc !== null)) {
    return true;
  }
  const corners = vertices.map(({ point }) => point);
  const first = corners[0];
  if (first === undefined) {
    return false;
  }
  const farthest = corners.reduce((best, corner) =>
    length(sub(corner, first)) > length(sub(best, first)) ? corner : best,
  );
  const span = length(sub(farthest, first));
  if (span <= PLANE_TOLERANCE) {
    return false;
  }
  const direction = sub(farthest, first);
  return corners.some(
    (corner) => Math.abs(cross(direction, sub(corner, first)) / span) > PLANE_TOLERANCE,
  );
}

/**
 * Whether the ring `vertices` crosses or touches itself: two pieces that are not neighbours
 * meet, two neighbours meet beyond their common corner, a piece leaves a corner the way the
 * piece before arrived, or a piece has no length.
 */
export function crossesItself(vertices: readonly Vertex[]): boolean {
  const count = vertices.length;
  if (count < 2) {
    return false;
  }
  const pieces = ringPieces(vertices);
  if (pieces.some(({ from, to }) => distance(from, to) <= PLANE_TOLERANCE)) {
    return true;
  }
  if (pieces.some((piece, index) => foldsBack(pieces[(index + count - 1) % count], piece))) {
    return true;
  }
  for (let first = 0; first < count; first += 1) {
    for (let second = first + 1; second < count; second += 1) {
      const [a, b] = [pieces[first], pieces[second]];
      // The corners the two pieces share: both of a ring of two.
      const shared = [
        ...(second === first + 1 ? [b.from] : []),
        ...(first === 0 && second === count - 1 ? [a.from] : []),
      ];
      const meet = shared.length === 0 ? crossings(a, b).length > 0 : meetBeyond(a, b, shared);
      if (meet) {
        return true;
      }
    }
  }
  return false;
}

/** Whether `next` leaves the corner where `before` ends the way `before` came from. */
function foldsBack(before: Piece, next: Piece): boolean {
  const back = scale(arriving(before), -1);
  const on = leaving(next);
  return Math.abs(cross(back, on)) <= PLANE_TOLERANCE * length(back) * length(on) && dot(back, on) > 0;
}

/**
 * Whether the neighbours `a` and `b`, which share the corners `shared`, meet anywhere else;
 * worked out from their first common corner, so that a tangent does not meet twice there.
 */
function meetBeyond(a: Piece, b: Piece, shared: readonly Corner[]): boolean {
  const corner = shared[0];
  let candidates: Corner[];
  if (a.arc === null && b.arc === null) {
    candidates = [];
  } else if (a.arc === null || b.arc === null) {
    const line = a.arc === null ? a : b;
    const arc = (a.arc ?? b.arc) as Arc;
    // The line through the corner leaves the circle again at its second crossing.
    const away =
      distance(line.from, corner) <= distance(line.to, corner)
        ? sub(line.to, line.from)
        : sub(line.from, line.to);
    const unit = scale(away, 1 / length(away));
    candidates = [add(corner, scale(unit, -2 * dot(sub(corner, arc.centre), unit)))];
  } else if (onOneCircle(a.arc, b.arc)) {
    candidates = [a.from, a.to, b.from, b.to];
  } else {
    // Two circles through the corner cross again at its mirror image across their centres.
    const axis = sub(b.arc.centre, a.arc.centre);
    const foot = add(
      a.arc.centre,
      scale(axis, dot(sub(corner, a.arc.centre), axis) / dot(axis, axis)),
    );
    candidates = [sub(scale(foot, 2), corner)];
  }
  return candidates.some(
    (point) =>
      shared.every((sharedCorner) => distance(point, sharedCorner) > PLANE_TOLERANCE) &&
      pieceContains(a, point) &&
      pieceContains(b, point),
  );
}

/**
 * The ring `vertices` as a polygon, its arcs split into chords no farther than
 * {@link CHORD_TOLERANCE} from them, from its first corner on, without repeating it: like the
 * contour of a slab in the core (`Profile::polyline` in `crates/geometry/src/solid.rs`).
 */
export function ringPolyline(vertices: readonly Vertex[]): [number, number][] {
  return ringPieces(vertices).flatMap(({ from, arc }): [number, number][] => {
    const start: [number, number] = [from[0], from[1]];
    if (arc === null) {
      return [start];
    }
    // A chord over the angle φ lies r · (1 − cos(φ / 2)) from the arc.
    const largestStep = 2 * Math.acos(1 - Math.min(CHORD_TOLERANCE / arc.radius, 1));
    const steps = Math.max(1, Math.ceil(Math.abs(arc.sweep) / largestStep));
    return [
      start,
      ...Array.from({ length: steps - 1 }, (_, step) =>
        pointAt(arc, arc.startAngle + (arc.sweep * (step + 1)) / steps),
      ),
    ];
  });
}
