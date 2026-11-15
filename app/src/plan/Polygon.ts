/*
 * 2D polygons in plan (#303, #304), e.g. the outline of a slab: a closed ring of corners, the
 * last one joined back to the first, each with the bulge of the piece to the next corner (0
 * straight, else a circular arc). Its area, its polyline, whether it crosses itself and where
 * two of its pieces meet, by the same rules as the Project Kernel
 * (`crates/project-kernel/src/polygon.rs`) and the same tolerance; change both together. The
 * mock of the backend checks a new slab with it. How two rings lie to each other
 * ({@link relation}), their {@link union} and their {@link difference} (#307, #308) cut each
 * ring where the other meets it, arcs exactly: a part of an arc keeps its circle. A ring or one
 * of its pieces offset ({@link offsetRing}, {@link offsetEdge}, #311) moves straight pieces in
 * parallel and arcs round their centres and finds its corners anew. The slope areas of a slab
 * (#315) are a ring {@link split} by straight lines.
 */

import { PLANE_TOLERANCE } from "./Plane";
import { CHORD_TOLERANCE, roundCoordinate } from "./WallPlan";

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
  const turned = turnedTo(arc, point);
  const tolerance = PLANE_TOLERANCE / arc.radius;
  return turned <= Math.abs(arc.sweep) + tolerance || turned >= TAU - tolerance;
}

/** How far `point`, a point of the circle of `arc`, lies along it: the angle turned from its start. */
function turnedTo(arc: Arc, point: Corner): number {
  const angle = Math.atan2(point[1] - arc.centre[1], point[0] - arc.centre[0]);
  return remEuclid((angle - arc.startAngle) * Math.sign(arc.sweep), TAU);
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

/**
 * Whether `piece` lies along `other`: on its line or circle within `tolerance` metres, with its
 * middle on `other`, like `Piece::lies_along` (#313).
 */
export function liesAlong(piece: Piece, other: Piece, tolerance: number): boolean {
  if (piece.arc === null && other.arc === null) {
    const along = sub(other.to, other.from);
    const span = length(along);
    const offLine = (point: Corner) => Math.abs(cross(along, sub(point, other.from)) / span);
    const middle: Corner = [(piece.from[0] + piece.to[0]) / 2, (piece.from[1] + piece.to[1]) / 2];
    return offLine(piece.from) <= tolerance && offLine(piece.to) <= tolerance && pieceContains(other, middle);
  }
  if (piece.arc !== null && other.arc !== null) {
    const { arc } = piece;
    return (
      length(sub(arc.centre, other.arc.centre)) <= tolerance &&
      Math.abs(arc.radius - other.arc.radius) <= tolerance &&
      pieceContains(other, pointAt(arc, arc.startAngle + arc.sweep / 2))
    );
  }
  return false;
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

/** The length of `piece`: of its arc along the arc. */
export function pieceLength({ from, to, arc }: Piece): number {
  return arc === null ? distance(from, to) : arc.radius * Math.abs(arc.sweep);
}

/**
 * The length of the ring `vertices` along its pieces, arcs by their length, like the kernel's
 * `polygon::perimeter` (#318).
 */
export function perimeter(vertices: readonly Vertex[]): number {
  return ringPieces(vertices).reduce((sum, piece) => sum + pieceLength(piece), 0);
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

/** The ring `vertices` run the other way round, from the same first corner, its bulges turned round. */
export function reversed(vertices: readonly Vertex[]): Vertex[] {
  const count = vertices.length;
  return vertices.map((_, index) => ({
    point: vertices[(count - index) % count].point,
    bulge: -vertices[(2 * count - index - 1) % count].bulge + 0,
  }));
}

/**
 * The ring `vertices` with all its pieces offset by `distance` metres (#311), away from the
 * area it encloses for a positive distance, like `polygon::offset`; see {@link offsetEdge}.
 * `null` where an arc would shrink to its centre or vanish.
 */
export function offsetRing(vertices: readonly Vertex[], distance: number): Vertex[] | null {
  return offsetPieces(vertices, () => distance)?.ring ?? null;
}

/**
 * The ring `vertices` with its piece `edge` offset by `distance` metres (#311), away from the
 * area it encloses for a positive distance, like `polygon::offset_edge`: a straight piece in
 * parallel, an arc concentrically. Each corner of the piece goes to where the line or circle of
 * its neighbour crosses it now, nearest to both; without a crossing, or where the neighbour went
 * on from it without a kink, a straight piece joins them, right before the corner it leads to.
 * Coordinates rounded to 1e-9 m, bulges to 12 places. `null` without that piece or where an arc
 * would shrink to its centre or vanish.
 */
export function offsetEdge(vertices: readonly Vertex[], edge: number, distance: number): Vertex[] | null {
  return edge < vertices.length
    ? (offsetPieces(vertices, (index) => (index === edge ? distance : 0))?.ring ?? null)
    : null;
}

/** A ring offset piece by piece, and for each of its corners the corner of the original it is. */
export interface OffsetRing {
  readonly ring: Vertex[];
  /** The corner of the original each corner is, `null` for the start of a joining piece. */
  readonly origins: (number | null)[];
}

/**
 * The ring `vertices` with each piece `i` offset by `distances[i]` metres (0 beyond the end of
 * the list), like `polygon::offset_each` (#313), and the corner of `vertices` each corner of it
 * is; `null` where an arc would shrink to its centre or vanish.
 */
export function offsetEach(vertices: readonly Vertex[], distances: readonly number[]): OffsetRing | null {
  return offsetPieces(vertices, (index) => distances[index] ?? 0);
}

function offsetPieces(vertices: readonly Vertex[], shift: (index: number) => number): OffsetRing | null {
  const count = vertices.length;
  // Away from the area is to the right of a ring running counter-clockwise.
  const outwards = signedArea(vertices) < 0 ? 1 : -1;
  const shifts = vertices.map((_, index) => shift(index) * outwards);
  const originals = ringPieces(vertices);
  const pieces: Piece[] = [];
  for (const [index, piece] of originals.entries()) {
    const moved = shifted(piece, shifts[index]);
    if (moved === null) {
      return null;
    }
    pieces.push(moved);
  }
  // The corners each piece starts at: one, or the end of the piece before and the start of this
  // one with a straight piece between them.
  const corners = vertices.map((vertex, index): Corner[] => {
    const before = (index + count - 1) % count;
    return shifts[before] === 0 && shifts[index] === 0
      ? [vertex.point]
      : cornerOf(pieces[before], pieces[index], goesOn(originals[before], originals[index]));
  });
  const rounded = (point: Corner): Corner => [roundCoordinate(point[0]), roundCoordinate(point[1])];
  const ring: Vertex[] = [];
  const origins: (number | null)[] = [];
  for (const [index, piece] of pieces.entries()) {
    const starts = corners[index];
    if (starts.length === 2) {
      ring.push({ point: rounded(starts[0]), bulge: 0 });
      origins.push(null);
    }
    const from = starts[starts.length - 1];
    const to = corners[(index + 1) % count][0];
    let bulge = 0;
    if (piece.arc !== null) {
      const same =
        from[0] === piece.from[0] && from[1] === piece.from[1] && to[0] === piece.to[0] && to[1] === piece.to[1];
      const between = same ? vertices[index].bulge : sweepBetween(piece.arc, from, to);
      if (between === null) {
        return null;
      }
      bulge = between;
    }
    ring.push({ point: rounded(from), bulge });
    origins.push(index);
  }
  return { ring, origins };
}

/** `piece` moved `left` metres to its left, like `polygon::shifted`; `null` where an arc would reach its centre. */
function shifted(piece: Piece, left: number): Piece | null {
  if (left === 0) {
    return piece;
  }
  if (piece.arc === null) {
    const along = sub(piece.to, piece.from);
    const across = scale([-along[1], along[0]], left / Math.hypot(along[0], along[1]));
    return { from: add(piece.from, across), to: add(piece.to, across), arc: null };
  }
  // Left of an arc running counter-clockwise is towards its centre.
  const radius = piece.arc.radius - left * Math.sign(piece.arc.sweep);
  if (radius <= PLANE_TOLERANCE) {
    return null;
  }
  const arc = { ...piece.arc, radius };
  return { from: pointAt(arc, arc.startAngle), to: pointAt(arc, arc.startAngle + arc.sweep), arc };
}

/** Whether `next` leaves the corner where `before` ends in the direction `before` arrived in. */
function goesOn(before: Piece, next: Piece): boolean {
  const [a, b] = [arriving(before), leaving(next)];
  return Math.abs(cross(a, b)) <= PLANE_TOLERANCE * length(a) * length(b) && dot(a, b) > 0;
}

/** The corner between the moved pieces `before` and `after`, like `polygon::corner`. */
function cornerOf(before: Piece, after: Piece, tangent: boolean): Corner[] {
  const [end, start] = [before.to, after.from];
  if (distance(end, start) <= PLANE_TOLERANCE) {
    return [end];
  }
  if (tangent) {
    return [end, start];
  }
  let candidates: Corner[];
  if (before.arc === null && after.arc === null) {
    const share = lineShares(before.from, before.to, after.from, after.to);
    candidates = share === null ? [] : [add(before.from, scale(sub(before.to, before.from), share))];
  } else if (before.arc === null || after.arc === null) {
    const line = before.arc === null ? before : after;
    candidates = lineCircleCrossings(line.from, line.to, (before.arc ?? after.arc) as Arc);
  } else {
    candidates = circleCrossings(before.arc, after.arc);
  }
  const near = scale(add(end, start), 0.5);
  const nearest = candidates.reduce<Corner | null>(
    (best, candidate) => (best === null || distance(candidate, near) < distance(best, near) ? candidate : best),
    null,
  );
  return nearest === null ? [end, start] : [nearest];
}

/**
 * The bulge of the part of the circle of `arc` from `from` to `to` that runs its way and sweeps
 * nearest to its sweep, like `polygon::sweep_between`; `null` where the arc vanished.
 */
function sweepBetween(arc: Arc, from: Corner, to: Corner): number | null {
  const angle = (point: Corner) => Math.atan2(point[1] - arc.centre[1], point[0] - arc.centre[0]);
  const change = angle(to) - angle(from) - arc.sweep;
  const sweep = arc.sweep + (change - TAU * Math.round(change / TAU));
  return sweep * arc.sweep > 0 && Math.abs(sweep) < TAU - PLANE_TOLERANCE
    ? Math.round(Math.tan(sweep / 4) * 1e12) / 1e12 + 0
    : null;
}

/** How the ring `a` lies to the ring `b`, see {@link relation}. */
export interface Relation {
  /** Part of the boundary of `a` lies inside `b`. */
  readonly inside: boolean;
  /** Part of the boundary of `a` lies outside `b`. */
  readonly outside: boolean;
  /** The boundaries of `a` and `b` have a point in common. */
  readonly touches: boolean;
}

/**
 * How the ring `a` lies to the ring `b`, like `polygon::relation`: whether parts of its
 * boundary lie inside or outside `b` and whether the two boundaries touch.
 */
export function relation(a: readonly Vertex[], b: readonly Vertex[]): Relation {
  const others = ringPieces(b);
  const sides = cut(a, b).map((piece) => side(piece, b));
  return {
    inside: sides.includes("inside"),
    outside: sides.includes("outside"),
    touches: ringPieces(a).some((piece) => others.some((other) => crossings(piece, other).length > 0)),
  };
}

/**
 * The area inside either of the rings `a` and `b`, like `polygon::union`: rings
 * counter-clockwise around it and clockwise around its holes, without corners where a piece goes
 * on along the same line or circle.
 */
export function union(a: readonly Vertex[], b: readonly Vertex[]): Vertex[][] {
  const [first, second] = [counterClockwise(a), counterClockwise(b)];
  return rings([
    ...keptPieces(first, second, (where) => where === "outside" || where === "along"),
    ...keptPieces(second, first, (where) => where === "outside"),
  ]);
}

/** The area inside the ring `a` and outside the ring `b`, like `polygon::difference`. */
export function difference(a: readonly Vertex[], b: readonly Vertex[]): Vertex[][] {
  const [first, second] = [counterClockwise(a), counterClockwise(b)];
  return rings([
    ...keptPieces(first, second, (where) => where === "outside" || where === "against"),
    ...keptPieces(second, first, (where) => where === "inside").map(reversedPiece),
  ]);
}

/**
 * The area inside any of the rings `all`, like `polygon::union_all` (#317): rings
 * counter-clockwise around each piece of it and clockwise around its holes. Each ring is cut where
 * any other meets it; a stretch several share the same way counts once (for the first of them),
 * one they share opposite ways not at all.
 */
export function unionAll(all: readonly (readonly Vertex[])[]): Vertex[][] {
  const counted = all.map(counterClockwise);
  const pieces = counted.map(ringPieces);
  return rings(
    pieces.flatMap((own, index) =>
      own.flatMap((piece) =>
        cutAt(
          piece,
          pieces.flatMap((others, other) =>
            other === index ? [] : others.flatMap((boundary) => crossings(piece, boundary)),
          ),
        ).filter((part) =>
          counted.every((ring, other) => {
            if (other === index) {
              return true;
            }
            const where = side(part, ring);
            return where === "outside" || (where === "along" && other > index);
          }),
        ),
      ),
    ),
  );
}

/** Whether the ring `vertices` encloses `point`, a point not on its boundary, like `polygon::encloses_point`. */
export function enclosesPoint(vertices: readonly Vertex[], point: Corner): boolean {
  return encloses(vertices, point);
}

/**
 * The smallest area round `point` that the pieces `pieces` enclose, e.g. the axes of walls, like
 * `polygon::enclosure` (#317): a ring counter-clockwise; pieces with a loose end and a piece twice
 * do not count. `null` if they enclose no area round `point`.
 */
export function enclosure(pieces: readonly Piece[], point: Corner): Vertex[] | null {
  let cutPieces: Piece[] = [];
  pieces.forEach((piece, index) => {
    const points = pieces.flatMap((other, at) => (at === index ? [] : crossings(piece, other)));
    for (const part of cutAt(piece, points)) {
      if (!cutPieces.some((other) => samePiece(other, part))) {
        cutPieces.push(part);
      }
    }
  });
  // Without the pieces with a loose end, until none is left.
  for (;;) {
    const meeting = (end: Corner) =>
      cutPieces.reduce(
        (sum, piece) =>
          sum +
          (distance(piece.from, end) <= PLANE_TOLERANCE ? 1 : 0) +
          (distance(piece.to, end) <= PLANE_TOLERANCE ? 1 : 0),
        0,
      );
    const kept = cutPieces.filter((piece) => meeting(piece.from) >= 2 && meeting(piece.to) >= 2);
    if (kept.length === cutPieces.length) {
      break;
    }
    cutPieces = kept;
  }
  // Each piece both ways, the way back next to it; each area lies left of the ring round it that
  // turns farthest to the left, never back along the piece it came by.
  const directed = cutPieces.flatMap((piece) => [piece, reversedPiece(piece)]);
  const used = directed.map(() => false);
  let smallest: { area: number; vertices: Vertex[] } | null = null;
  directed.forEach((_, first) => {
    if (used[first]) {
      return;
    }
    const ring = [first];
    let closed = false;
    for (;;) {
      const last = ring[ring.length - 1];
      used[last] = true;
      const from = directed[last];
      let next: number | null = null;
      for (let index = 0; index < directed.length; index += 1) {
        if (
          index !== (last ^ 1) &&
          distance(directed[index].from, from.to) <= PLANE_TOLERANCE &&
          (next === null || !fartherLeft(from, directed[next], directed[index]))
        ) {
          next = index;
        }
      }
      if (next === first) {
        closed = true;
        break;
      }
      if (next === null || used[next] || ring.length >= directed.length) {
        break;
      }
      ring.push(next);
    }
    if (!closed) {
      return;
    }
    const vertices = withoutStraightCorners(ring.map((index) => directed[index]));
    const area = signedArea(vertices);
    if (area > 0 && encloses(vertices, point) && (smallest === null || area < smallest.area)) {
      smallest = { area, vertices };
    }
  });
  return (smallest as { area: number; vertices: Vertex[] } | null)?.vertices ?? null;
}

/** Whether `a` and `b` are one piece, either way round: the same ends and the same middle. */
function samePiece(a: Piece, b: Piece): boolean {
  const near = (p: Corner, q: Corner) => distance(p, q) <= PLANE_TOLERANCE;
  const ends = (near(a.from, b.from) && near(a.to, b.to)) || (near(a.from, b.to) && near(a.to, b.from));
  return ends && near(middleOf(a), middleOf(b));
}

/**
 * Whether `point` lies on `piece`, on its line or circle and between its ends, like
 * `Piece::runs_through`.
 */
export function runsThrough(piece: Piece, point: Corner): boolean {
  const onIt =
    piece.arc === null
      ? distanceFromLine(piece.from, piece.to, point) <= PLANE_TOLERANCE
      : Math.abs(distance(point, piece.arc.centre) - piece.arc.radius) <= PLANE_TOLERANCE;
  return onIt && pieceContains(piece, point);
}

/**
 * Whether the ring `vertices`, which does not cross itself, encloses `point` or has it on its
 * boundary, like `polygon::holds`.
 */
export function holds(vertices: readonly Vertex[], point: Corner): boolean {
  return ringPieces(vertices).some((piece) => runsThrough(piece, point)) || encloses(vertices, point);
}

/**
 * Whether the straight line from `from` to `to` lies inside the ring `vertices`: no part of it
 * outside or along the boundary, like `polygon::line_inside` (#315).
 */
export function lineInside(vertices: readonly Vertex[], from: Corner, to: Corner): boolean {
  const line: Piece = { from, to, arc: null };
  return cutAt(
    line,
    ringPieces(vertices).flatMap((piece) => crossings(line, piece)),
  ).every((part) => side(part, vertices) === "inside");
}

/**
 * The areas the ring `vertices` is divided into by the straight `lines` inside it, each from a
 * point of its boundary or of another line to another such point, like `polygon::split`
 * (#315): rings counter-clockwise; the ring itself, counter-clockwise, without lines.
 */
export function split(vertices: readonly Vertex[], lines: readonly (readonly [Corner, Corner])[]): Vertex[][] {
  const boundary = ringPieces(counterClockwise(vertices));
  const straight = lines.map(([from, to]): Piece => ({ from, to, arc: null }));
  const pieces = boundary.flatMap((piece) =>
    cutAt(
      piece,
      straight.flatMap((line) => crossings(piece, line)),
    ),
  );
  straight.forEach((line, index) => {
    const others = [...boundary, ...straight.filter((_, other) => other !== index)];
    for (const part of cutAt(
      line,
      others.flatMap((other) => crossings(line, other)),
    )) {
      pieces.push(part, reversedPiece(part));
    }
  });
  return rings(pieces);
}

/** Where a piece of one ring lies to another ring. */
type Side = "inside" | "outside" | "along" | "against";

function counterClockwise(vertices: readonly Vertex[]): Vertex[] {
  return signedArea(vertices) < 0 ? reversed(vertices) : [...vertices];
}

function keptPieces(ring: readonly Vertex[], other: readonly Vertex[], keep: (where: Side) => boolean): Piece[] {
  return cut(ring, other).filter((piece) => keep(side(piece, other)));
}

/** The pieces of the ring `ring`, each cut where the boundary of `other` meets it. */
function cut(ring: readonly Vertex[], other: readonly Vertex[]): Piece[] {
  const others = ringPieces(other);
  return ringPieces(ring).flatMap((piece) =>
    cutAt(
      piece,
      others.flatMap((boundary) => crossings(piece, boundary)),
    ),
  );
}

/**
 * The piece `piece` cut at those of `points` that lie farther than {@link PLANE_TOLERANCE} from
 * its ends and from each other, like `Piece::cut_at`: a part of an arc keeps its circle.
 */
function cutAt(piece: Piece, points: readonly Corner[]): Piece[] {
  const { from, to, arc } = piece;
  if (arc === null) {
    const along = sub(to, from);
    const span = length(along);
    const distances = points
      .map((point) => dot(sub(point, from), along) / span)
      .filter((at) => at > PLANE_TOLERANCE && at < span - PLANE_TOLERANCE)
      .sort((x, y) => x - y)
      .filter((at, index, all) => index === 0 || Math.abs(at - all[index - 1]) > PLANE_TOLERANCE);
    const corners = [from, ...distances.map((at) => add(from, scale(along, at / span))), to];
    return corners.slice(1).map((end, index): Piece => ({ from: corners[index], to: end, arc: null }));
  }
  const turn = Math.abs(arc.sweep);
  const tolerance = PLANE_TOLERANCE / arc.radius;
  const cuts = points
    .map((point): [number, Corner] => [turnedTo(arc, point), point])
    .filter(([turned]) => turned > tolerance && turned < turn - tolerance)
    .sort((x, y) => x[0] - y[0])
    .filter(([turned], index, all) => index === 0 || Math.abs(turned - all[index - 1][0]) > tolerance);
  const ends: [number, Corner][] = [[0, from], ...cuts, [turn, to]];
  const direction = Math.sign(arc.sweep);
  return ends.slice(1).map(([until, end], index): Piece => {
    const [since, start] = ends[index];
    return {
      from: start,
      to: end,
      arc: { ...arc, startAngle: arc.startAngle + since * direction, sweep: (until - since) * direction },
    };
  });
}

/** The piece `piece` run the other way round. */
function reversedPiece({ from, to, arc }: Piece): Piece {
  return {
    from: to,
    to: from,
    arc: arc === null ? null : { ...arc, startAngle: arc.startAngle + arc.sweep, sweep: -arc.sweep },
  };
}

/** How much `piece` bends to the left: 0 straight, else one over the radius, negative clockwise. */
function curvature({ arc }: Piece): number {
  return arc === null ? 0 : Math.sign(arc.sweep) / arc.radius;
}

/** The point halfway along `piece`. */
function middleOf({ from, to, arc }: Piece): Corner {
  return arc === null ? scale(add(from, to), 0.5) : pointAt(arc, arc.startAngle + arc.sweep / 2);
}

/**
 * Where the piece `piece` lies to the ring `other`, decided by its middle: on its boundary where
 * the middle lies on a piece of `other` on the same line or circle.
 */
function side(piece: Piece, other: readonly Vertex[]): Side {
  const middle = middleOf(piece);
  for (const boundary of ringPieces(other)) {
    let sameWay: boolean | null = null;
    if (piece.arc === null && boundary.arc === null) {
      if (distanceFromLine(boundary.from, boundary.to, middle) <= PLANE_TOLERANCE) {
        sameWay = dot(sub(piece.to, piece.from), sub(boundary.to, boundary.from)) > 0;
      }
    } else if (piece.arc !== null && boundary.arc !== null && onOneCircle(piece.arc, boundary.arc)) {
      sameWay = Math.sign(piece.arc.sweep) === Math.sign(boundary.arc.sweep);
    }
    if (sameWay !== null && pieceContains(boundary, middle)) {
      return sameWay ? "along" : "against";
    }
  }
  return encloses(other, middle) ? "inside" : "outside";
}

/**
 * Whether the ring `vertices` encloses `point`, a point not on its boundary: the ring winds
 * round it, like `polygon::encloses`.
 */
function encloses(vertices: readonly Vertex[], point: Corner): boolean {
  const winding = ringPieces(vertices).reduce((sum, piece) => sum + seenUnder(piece, point), 0);
  return Math.abs(winding) > Math.PI;
}

/**
 * The signed angle under which `point` sees `piece`: an arc under that of its chord, a full turn
 * more where `point` lies between the two, half a turn from a point on its chord.
 */
function seenUnder({ from, to, arc }: Piece, point: Corner): number {
  const [a, b] = [sub(from, point), sub(to, point)];
  const chord = Math.atan2(cross(a, b), dot(a, b));
  if (arc === null) {
    return chord;
  }
  const along = sub(b, a);
  if (Math.abs(cross(a, b)) <= PLANE_TOLERANCE * length(along) && dot(a, b) < 0) {
    return Math.PI * Math.sign(arc.sweep);
  }
  // An arc with a positive bulge lies right of its chord.
  if (distance(point, arc.centre) < arc.radius && cross(along, scale(a, -1)) * arc.sweep < 0) {
    return chord + TAU * Math.sign(arc.sweep);
  }
  return chord;
}

/**
 * The closed rings the pieces `pieces` make, like `polygon::rings`; where several pieces go on
 * from a corner, the one that turns farthest to the left: by its direction, then by how much it
 * bends to the left, one back the way the piece before came on the side it bends to.
 */
function rings(pieces: readonly Piece[]): Vertex[][] {
  const used = pieces.map(() => false);
  const result: Vertex[][] = [];
  pieces.forEach((_, first) => {
    if (used[first]) {
      return;
    }
    used[first] = true;
    const ring = [pieces[first]];
    for (;;) {
      const last = ring[ring.length - 1];
      if (distance(last.to, ring[0].from) <= PLANE_TOLERANCE) {
        result.push(withoutStraightCorners(ring));
        return;
      }
      let next: number | null = null;
      for (let index = 0; index < pieces.length; index += 1) {
        if (
          !used[index] &&
          distance(pieces[index].from, last.to) <= PLANE_TOLERANCE &&
          (next === null || fartherLeft(last, pieces[index], pieces[next]))
        ) {
          next = index;
        }
      }
      if (next === null) {
        return;
      }
      used[next] = true;
      ring.push(pieces[next]);
    }
  });
  return result;
}

/**
 * Whether `a` turns farther to the left from `last` than `b`, two pieces that start where it
 * ends, like `polygon::farther_left`: by the direction they leave in, then by how much they bend
 * to the left, one back the way `last` came on the side it bends to, one back along it on the
 * same line or circle (a slope divider taken both ways, #315) last.
 */
function fartherLeft(last: Piece, a: Piece, b: Piece): boolean {
  const before = arriving(last);
  const turn = (next: Piece) => {
    const after = leaving(next);
    const angle = Math.atan2(cross(before, after), dot(before, after));
    if (Math.PI - Math.abs(angle) > PLANE_TOLERANCE) {
      return angle;
    }
    return curvature(next) >= -curvature(last) ? -Math.PI : Math.PI;
  };
  const [first, second] = [turn(a), turn(b)];
  return Math.abs(first - second) <= PLANE_TOLERANCE ? curvature(a) > curvature(b) : first > second;
}

/**
 * The piece `before` and then `after` as one piece if `after` goes on along the same line or
 * circle the same way, like `Piece::joined`: arcs together no more than half a circle.
 */
function joined(before: Piece, after: Piece): Piece | null {
  if (before.arc === null && after.arc === null) {
    const [a, b] = [sub(before.to, before.from), sub(after.to, after.from)];
    return Math.abs(cross(a, b)) <= PLANE_TOLERANCE * length(a) * length(b) && dot(a, b) > 0
      ? { from: before.from, to: after.to, arc: null }
      : null;
  }
  if (before.arc === null || after.arc === null) {
    return null;
  }
  const sweep = before.arc.sweep + after.arc.sweep;
  return onOneCircle(before.arc, after.arc) &&
    Math.sign(before.arc.sweep) === Math.sign(after.arc.sweep) &&
    Math.abs(sweep) <= Math.PI + PLANE_TOLERANCE
    ? { from: before.from, to: after.to, arc: { ...before.arc, sweep } }
    : null;
}

/** The bulge of `piece`, rounded to 12 places like `Piece::bulge`. */
function bulgeOf({ arc }: Piece): number {
  return arc === null ? 0 : Math.round(Math.tan(arc.sweep / 4) * 1e12) / 1e12 + 0;
}

function withoutStraightCorners(ring: readonly Piece[]): Vertex[] {
  const kept: Piece[] = [];
  for (const piece of ring) {
    const both = kept.length > 0 ? joined(kept[kept.length - 1], piece) : null;
    if (both === null) {
      kept.push(piece);
    } else {
      kept[kept.length - 1] = both;
    }
  }
  const around = kept.length > 2 ? joined(kept[kept.length - 1], kept[0]) : null;
  if (around !== null) {
    kept.shift();
    kept[kept.length - 1] = around;
  }
  return kept.map((piece) => ({ point: piece.from, bulge: bulgeOf(piece) }));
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
