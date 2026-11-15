/*
 * The slope areas (Gefälleflächen) of a slab (#315), by the rule of the Project Kernel
 * (`crates/project-kernel/src/component/slab/slopes.rs`); change both together. The slope
 * dividers, straight lines inside the outline that end on it or on another slope divider,
 * divide the outline into slope areas; each slope arrow slopes the slope area its start lies
 * in, and neighbouring slope areas meet at the same height along their slope divider. The
 * mock checks a slab with it, „Gefälle“ finds the arrow a new one replaces with it.
 */

import { PLANE_TOLERANCE } from "./Plane";
import {
  crossesItself,
  crossings,
  enclosesArea,
  holds,
  lineInside,
  ringPieces,
  runsThrough,
  split,
  type Piece,
  type Vertex,
} from "./Polygon";
import { roundCoordinate } from "./WallPlan";

/** A point or a vector in plan, `[x, y]` in metres. */
type PlanPoint = readonly [number, number];

/** A slope divider: its two ends in plan. */
export interface SlopeDivider {
  readonly from: PlanPoint;
  readonly to: PlanPoint;
}

/** A slope arrow: its start and the way the slab falls, of unit length, and its ratio. */
export interface SlopeArrow {
  readonly start: PlanPoint;
  readonly direction: PlanPoint;
  readonly slope: number;
}

/**
 * How far beside a slope divider, or ahead of the start of an arrow on one, a point lies that
 * tells which slope area is on which side (metres), as in the kernel.
 */
const ASIDE = 1e-6;

/** How far apart two slope areas may lie at their slope divider and still meet (metres). */
const HEIGHT_TOLERANCE = 1e-6;

/**
 * What is wrong with a slope divider: its ends are one point, part of it lies outside the
 * outline or along it, or an end lies neither on the outline nor on another slope divider.
 */
export type DividerDefect = "noLength" | "outside" | "openEnd";

/**
 * What is wrong with each of `dividers` in the outline `outline`, in their order; `null` for
 * one that divides. Like `divider_defects` of the kernel.
 */
export function dividerDefects(
  outline: readonly Vertex[],
  dividers: readonly SlopeDivider[],
): (DividerDefect | null)[] {
  const boundary = ringPieces(outline);
  const long = ({ from, to }: SlopeDivider) =>
    Math.hypot(to[0] - from[0], to[1] - from[1]) > PLANE_TOLERANCE;
  return dividers.map((divider, index) => {
    if (!long(divider)) {
      return "noLength";
    }
    if (!lineInside(outline, divider.from, divider.to)) {
      return "outside";
    }
    const endsOn = (end: PlanPoint) =>
      boundary.some((piece) => runsThrough(piece, end)) ||
      dividers.some(
        (other, at) =>
          at !== index && long(other) && runsThrough({ from: other.from, to: other.to, arc: null }, end),
      );
    return endsOn(divider.from) && endsOn(divider.to) ? null : "openEnd";
  });
}

/** Whether slope dividers can divide `outline`: it encloses an area and does not cross itself. */
export function divides(outline: readonly Vertex[]): boolean {
  return enclosesArea(outline) && !crossesItself(outline);
}

/**
 * The slope areas of a slab with the outline `outline` and the slope dividers `dividers`: the
 * outline itself without slope dividers or with some that cannot divide it; else the areas they
 * divide it into, counter-clockwise, their corners rounded to 1e-9. Like `slope_areas`.
 */
export function slopeAreas(outline: readonly Vertex[], dividers: readonly SlopeDivider[]): Vertex[][] {
  if (
    dividers.length === 0 ||
    !divides(outline) ||
    dividerDefects(outline, dividers).some((defect) => defect !== null)
  ) {
    return [[...outline]];
  }
  return split(
    outline,
    dividers.map(({ from, to }) => [from, to] as const),
  ).map((ring) =>
    ring.map(({ point, bulge }) => ({
      point: [roundCoordinate(point[0]), roundCoordinate(point[1])] as const,
      bulge,
    })),
  );
}

/**
 * Where an arrow lies among the slope areas: in the area of this index, outside all of them,
 * or in one the arrow `by` (an index among the arrows) before it slopes.
 */
export type Placed =
  | { readonly kind: "area"; readonly area: number }
  | { readonly kind: "outside" }
  | { readonly kind: "taken"; readonly by: number };

/**
 * Where each of `arrows` lies among `areas`: in the slope area that holds its start or, of
 * several that have it on their common boundary, the one its direction points into. Like
 * `placed` of the kernel.
 */
export function placed(
  areas: readonly (readonly Vertex[])[],
  arrows: readonly Pick<SlopeArrow, "start" | "direction">[],
): Placed[] {
  const slopedBy: (number | null)[] = areas.map(() => null);
  return arrows.map(({ start, direction }, index): Placed => {
    const holding = areas.flatMap((area, at) => (holds(area, start) ? [at] : []));
    const ahead: PlanPoint = [start[0] + direction[0] * ASIDE, start[1] + direction[1] * ASIDE];
    const area =
      holding.find((at) => holding.length > 1 && holds(areas[at], ahead)) ?? holding[0];
    if (area === undefined) {
      return { kind: "outside" };
    }
    const before = slopedBy[area];
    if (before !== null) {
      return { kind: "taken", by: before };
    }
    slopedBy[area] = index;
    return { kind: "area", area };
  });
}

/**
 * The messages of the slope dividers along which two slope areas, both sloped by an arrow of
 * `sloping` (its number from 1 and the arrow, by area), on a slab whose top lies at `top`
 * without slope, do not meet at the same height, like
 * `check_heights` of the kernel, without „slab <id>“ before them: one per slope divider, at
 * the first end of one of its parts where they lie apart, the slope of the lower number first.
 * The height of the top of the slab over a slope area falls along its arrow from the top at
 * the start, whichever layer the arrow names.
 */
export function heightMessages(
  outline: readonly Vertex[],
  dividers: readonly SlopeDivider[],
  areas: readonly (readonly Vertex[])[],
  sloping: readonly ({ readonly number: number; readonly arrow: SlopeArrow } | null)[],
  top: number,
): string[] {
  const height = ({ start, direction, slope }: SlopeArrow, [x, y]: PlanPoint) =>
    top - slope * (direction[0] * (x - start[0]) + direction[1] * (y - start[1]));
  const reported = dividers.map(() => false);
  const messages: string[] = [];
  for (const [index, part] of dividerParts(outline, dividers)) {
    if (reported[index]) {
      continue;
    }
    const sides = beside(areas, part);
    const left = sides === null ? null : sloping[sides[0]];
    const right = sides === null ? null : sloping[sides[1]];
    if (left == null || right == null) {
      continue;
    }
    const [first, second] = left.number <= right.number ? [left, right] : [right, left];
    const point = [part.from, part.to].find(
      (end) => Math.abs(height(first.arrow, end) - height(second.arrow, end)) > HEIGHT_TOLERANCE,
    );
    if (point === undefined) {
      continue;
    }
    reported[index] = true;
    messages.push(
      `slope areas of slope ${first.number} and slope ${second.number} do not meet at the same height at slope divider ${index + 1} (${number(height(first.arrow, point))} m and ${number(height(second.arrow, point))} m at [${number(point[0])}, ${number(point[1])}])`,
    );
  }
  return messages;
}

/**
 * The parts of each of `dividers` between the points where the outline or another slope
 * divider meets it, each with the index of its slope divider, like `divider_parts`.
 */
function dividerParts(
  outline: readonly Vertex[],
  dividers: readonly SlopeDivider[],
): [number, Piece][] {
  const boundary = ringPieces(outline);
  const lines = dividers.map(({ from, to }): Piece => ({ from, to, arc: null }));
  return lines.flatMap((line, index): [number, Piece][] => {
    const { from, to } = line;
    const along: PlanPoint = [to[0] - from[0], to[1] - from[1]];
    const squared = along[0] * along[0] + along[1] * along[1];
    const shares = [...boundary, ...lines.filter((_, other) => other !== index)]
      .flatMap((other) => crossings(line, other))
      .map(([x, y]) => (along[0] * (x - from[0]) + along[1] * (y - from[1])) / squared)
      .filter((share) => share > 0 && share < 1);
    const sorted = [...shares, 0, 1]
      .sort((a, b) => a - b)
      .filter(
        (share, at, all) => at === 0 || Math.abs(share - all[at - 1]) * Math.sqrt(squared) > PLANE_TOLERANCE,
      );
    const point = (share: number): PlanPoint => [from[0] + along[0] * share, from[1] + along[1] * share];
    return sorted
      .slice(1)
      .map((share, at): [number, Piece] => [index, { from: point(sorted[at]), to: point(share), arc: null }]);
  });
}

/**
 * The indices of the slope areas left and right of the straight `part` of a slope divider,
 * {@link ASIDE} of its middle; `null` where a side has none or both the same.
 */
function beside(areas: readonly (readonly Vertex[])[], part: Piece): [number, number] | null {
  const along = [part.to[0] - part.from[0], part.to[1] - part.from[1]];
  const span = Math.hypot(along[0], along[1]);
  const middle = [(part.from[0] + part.to[0]) / 2, (part.from[1] + part.to[1]) / 2];
  const left = [(-along[1] * ASIDE) / span, (along[0] * ASIDE) / span];
  const areaAt = (point: PlanPoint) => areas.findIndex((area) => holds(area, point));
  const sides: [number, number] = [
    areaAt([middle[0] + left[0], middle[1] + left[1]]),
    areaAt([middle[0] - left[0], middle[1] - left[1]]),
  ];
  return sides[0] === -1 || sides[1] === -1 || sides[0] === sides[1] ? null : sides;
}

/** `value` as text like the kernel: rounded to 1e-6, without trailing zeros. */
function number(value: number): string {
  return String(Math.round(value * 1e6) / 1e6 + 0);
}
