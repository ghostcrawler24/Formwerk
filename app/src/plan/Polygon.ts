/*
 * 2D polygons in plan (#303), e.g. the outline of a slab: a closed ring of corners `[x, y]`,
 * the last one joined back to the first, of straight pieces. Its area and whether it crosses
 * itself, by the same rules as the Project Kernel (`crates/project-kernel/src/polygon.rs`) and
 * the same tolerance; change both together. The mock of the backend checks a new slab with it.
 */

import { PLANE_TOLERANCE } from "./Plane";

type Corner = readonly [number, number];

const sub = (a: Corner, b: Corner): Corner => [a[0] - b[0], a[1] - b[1]];
const cross = (a: Corner, b: Corner): number => a[0] * b[1] - a[1] * b[0];
const dot = (a: Corner, b: Corner): number => a[0] * b[0] + a[1] * b[1];
const length = (a: Corner): number => Math.hypot(a[0], a[1]);

/**
 * The area the ring `corners` encloses, in square metres: positive counter-clockwise seen from
 * above, negative clockwise; 0 for fewer than three corners.
 */
export function signedArea(corners: readonly Corner[]): number {
  if (corners.length < 3) {
    return 0;
  }
  return (
    corners.reduce(
      (sum, corner, index) => sum + cross(corner, corners[(index + 1) % corners.length]),
      0,
    ) / 2
  );
}

/** Whether the ring `corners` has three corners that do not lie on one line. */
export function enclosesArea(corners: readonly Corner[]): boolean {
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
 * Whether the ring `corners` crosses or touches itself: two pieces that are not neighbours
 * meet, two neighbours run back along each other, or a piece has no length.
 */
export function crossesItself(corners: readonly Corner[]): boolean {
  const count = corners.length;
  if (count < 3) {
    return false;
  }
  const piece = (index: number): [Corner, Corner] => [corners[index], corners[(index + 1) % count]];
  if (corners.some((_, index) => length(sub(piece(index)[1], piece(index)[0])) <= PLANE_TOLERANCE)) {
    return true;
  }
  for (let first = 0; first < count; first += 1) {
    for (let second = first + 1; second < count; second += 1) {
      const [a, b] = piece(first);
      const [c, d] = piece(second);
      if (second === first + 1) {
        if (foldsBack(b, a, d)) {
          return true;
        }
      } else if (first === 0 && second === count - 1) {
        if (foldsBack(a, b, c)) {
          return true;
        }
      } else if (piecesMeet([a, b], [c, d])) {
        return true;
      }
    }
  }
  return false;
}

/** Whether the pieces from `shared` to `before` and to `after` run the same way on one line. */
function foldsBack(shared: Corner, before: Corner, after: Corner): boolean {
  const [back, on] = [sub(before, shared), sub(after, shared)];
  return Math.abs(cross(back, on)) <= PLANE_TOLERANCE * length(back) * length(on) && dot(back, on) > 0;
}

/** Whether the straight pieces `[a, b]` and `[c, d]` have a point in common, ends included. */
function piecesMeet([a, b]: [Corner, Corner], [c, d]: [Corner, Corner]): boolean {
  const side = (from: Corner, to: Corner, point: Corner) =>
    cross(sub(to, from), sub(point, from)) / length(sub(to, from));
  const [cSide, dSide] = [side(a, b, c), side(a, b, d)];
  const [aSide, bSide] = [side(c, d, a), side(c, d, b)];
  const apart = (one: number, other: number) =>
    (one > PLANE_TOLERANCE && other > PLANE_TOLERANCE) ||
    (one < -PLANE_TOLERANCE && other < -PLANE_TOLERANCE);
  if (apart(cSide, dSide) || apart(aSide, bSide)) {
    return false;
  }
  if (![cSide, dSide, aSide, bSide].every((value) => Math.abs(value) <= PLANE_TOLERANCE)) {
    return true;
  }
  // On one line: they meet where their extents along it overlap.
  const direction = sub(b, a);
  const along = (point: Corner) => dot(sub(point, a), direction) / dot(direction, direction);
  const tolerance = PLANE_TOLERANCE / length(direction);
  const [low, high] = [Math.min(along(c), along(d)), Math.max(along(c), along(d))];
  return high >= -tolerance && low <= 1 + tolerance;
}
