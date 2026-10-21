import { GRID_MIN_PIXELS, type ProjectPoint } from "../viewport";
import { distanceBetween, dot, type DirectedLine } from "./PlanVector";
import type { ConstructionGrid } from "./WorkEnvironment";

/**
 * The arithmetic of the grid snap (Rasterfang): where the nearest crossing and the nearest
 * line of the construction grid lie, and where a direction crosses its lines. The lines of
 * the grid lie at whole multiples of a spacing across the axes of the grid, turned by
 * `grid.angle` about the project origin, like the lines the plan draws.
 */

/** Below this, a direction runs parallel to a family of grid lines and crosses none. */
const PARALLEL_SHARE = 1e-9;

/** The lines of a grid the pointer snaps to: their spacing and the axes of the grid. */
interface SnapLines {
  readonly spacing: number;
  /** Along the angle of the grid, a unit vector. */
  readonly along: ProjectPoint;
  /** At right angles to `along`. */
  readonly across: ProjectPoint;
}

/**
 * The lines of `grid` the pointer snaps to at `pixelsPerMetre`: the finest lines the plan
 * draws; `null` if it draws none, so close they do not snap.
 */
function snapLines(grid: ConstructionGrid, pixelsPerMetre: number): SnapLines | null {
  const drawn = (spacing: number) => spacing > 0 && spacing * pixelsPerMetre >= GRID_MIN_PIXELS;
  const spacing = [grid.minor, grid.major].find(drawn);
  if (spacing === undefined) {
    return null;
  }
  const radians = (grid.angle * Math.PI) / 180;
  const along = { x: Math.cos(radians), y: Math.sin(radians) };
  return { spacing, along, across: { x: -along.y, y: along.x } };
}

/** `value` rounded to the nearest whole multiple of the spacing of `lines`. */
function roundToLine(value: number, lines: SnapLines): number {
  return Math.round(value / lines.spacing) * lines.spacing;
}

/** The point at the coordinates `u`, `v` of the turned grid. */
function fromGrid(u: number, v: number, { along, across }: SnapLines): ProjectPoint {
  return { x: u * along.x + v * across.x, y: u * along.y + v * across.y };
}

/** Within this share of the spacing, a value is a whole multiple of it. */
const MULTIPLE_SHARE = 1e-6;

/** Whether `value` is a whole multiple of `spacing`, up to rounding. */
function onMultiple(value: number, spacing: number): boolean {
  const lines = value / spacing;
  return Math.abs(lines - Math.round(lines)) < MULTIPLE_SHARE;
}

/**
 * The crossing of two lines of `grid` nearest to `point`, if within `radius`; `null` if
 * there is none, or if at `pixelsPerMetre` the plan draws no lines of the grid.
 */
export function gridCrossingNear(
  point: ProjectPoint,
  radius: number,
  grid: ConstructionGrid,
  pixelsPerMetre: number,
): ProjectPoint | null {
  const lines = snapLines(grid, pixelsPerMetre);
  if (lines === null) {
    return null;
  }
  const crossing = fromGrid(
    roundToLine(dot(point, lines.along), lines),
    roundToLine(dot(point, lines.across), lines),
    lines,
  );
  return distanceBetween(point, crossing) <= radius ? crossing : null;
}

/**
 * The point on the line of `grid` nearest to `point`, if within `radius`; `null` if there is
 * none, or if at `pixelsPerMetre` the plan draws no lines of the grid.
 */
export function gridLineNear(
  point: ProjectPoint,
  radius: number,
  grid: ConstructionGrid,
  pixelsPerMetre: number,
): ProjectPoint | null {
  const lines = snapLines(grid, pixelsPerMetre);
  if (lines === null) {
    return null;
  }
  const [u, v] = [dot(point, lines.along), dot(point, lines.across)];
  const candidates = [
    fromGrid(roundToLine(u, lines), v, lines),
    fromGrid(u, roundToLine(v, lines), lines),
  ];
  const nearest = candidates.reduce((a, b) =>
    distanceBetween(point, b) < distanceBetween(point, a) ? b : a,
  );
  return distanceBetween(point, nearest) <= radius ? nearest : null;
}

/**
 * Where `line` crosses lines of `grid`, the crossing nearest to `point`, if within `radius`,
 * with whether it is a crossing of the grid too (`onCrossing`); `null` if there is none, or
 * if at `pixelsPerMetre` the plan draws no lines of the grid. Lines parallel to `line` do
 * not cross it.
 */
export function gridLineCrossing(
  line: DirectedLine,
  point: ProjectPoint,
  radius: number,
  grid: ConstructionGrid,
  pixelsPerMetre: number,
): { point: ProjectPoint; onCrossing: boolean } | null {
  const lines = snapLines(grid, pixelsPerMetre);
  if (lines === null) {
    return null;
  }
  const { spacing } = lines;
  const { origin, direction } = line;
  // Along the line, t from its origin: the coordinate across a family is o + t·d.
  const t = dot({ x: point.x - origin.x, y: point.y - origin.y }, direction);
  const candidates = [lines.along, lines.across].flatMap((axis) => {
    const [o, d] = [dot(origin, axis), dot(direction, axis)];
    if (Math.abs(d) < PARALLEL_SHARE) {
      return [];
    }
    const here = o + t * d;
    return [Math.floor(here / spacing), Math.ceil(here / spacing)].map((k) => {
      const share = (k * spacing - o) / d;
      return { x: origin.x + share * direction.x, y: origin.y + share * direction.y };
    });
  });
  let nearest: ProjectPoint | null = null;
  for (const candidate of candidates) {
    if (
      distanceBetween(point, candidate) <= radius &&
      (nearest === null || distanceBetween(point, candidate) < distanceBetween(point, nearest))
    ) {
      nearest = candidate;
    }
  }
  if (nearest === null) {
    return null;
  }
  const onCrossing =
    onMultiple(dot(nearest, lines.along), spacing) &&
    onMultiple(dot(nearest, lines.across), spacing);
  return { point: nearest, onCrossing };
}
