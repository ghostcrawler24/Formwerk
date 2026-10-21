import { GRID_MIN_PIXELS, type ProjectPoint } from "../viewport";
import type { ConstructionGrid } from "./WorkEnvironment";

/**
 * The arithmetic of the grid snap (Rasterfang): where the nearest crossing and the nearest
 * line of the construction grid lie, and where a direction crosses its lines. The lines of
 * the grid lie at whole multiples of a spacing across the axes of the grid, turned by
 * `grid.angle` about the project origin, like the lines the plan draws.
 */

/** A straight line through `origin` in the direction `direction` (a unit vector). */
export interface GridSnapLine {
  readonly origin: ProjectPoint;
  readonly direction: ProjectPoint;
}

/** The grid snaps to the finest lines the plan draws: so close it does not snap. */
function snapSpacing(grid: ConstructionGrid, pixelsPerMetre: number): number | null {
  const drawn = (spacing: number) => spacing > 0 && spacing * pixelsPerMetre >= GRID_MIN_PIXELS;
  return [grid.minor, grid.major].find(drawn) ?? null;
}

/** The axes of `grid`: along its angle and at right angles to it. */
function axesOf(grid: ConstructionGrid): { along: ProjectPoint; across: ProjectPoint } {
  const radians = (grid.angle * Math.PI) / 180;
  const along = { x: Math.cos(radians), y: Math.sin(radians) };
  return { along, across: { x: -along.y, y: along.x } };
}

function dot(a: ProjectPoint, b: ProjectPoint): number {
  return a.x * b.x + a.y * b.y;
}

/** The point at the coordinates `u`, `v` of the turned grid. */
function fromGrid(u: number, v: number, axes: ReturnType<typeof axesOf>): ProjectPoint {
  const { along, across } = axes;
  return { x: u * along.x + v * across.x, y: u * along.y + v * across.y };
}

/** Whether `value` is a whole multiple of `spacing`, up to rounding. */
function onMultiple(value: number, spacing: number): boolean {
  const lines = value / spacing;
  return Math.abs(lines - Math.round(lines)) < 1e-6;
}

function distance(a: ProjectPoint, b: ProjectPoint): number {
  return Math.hypot(a.x - b.x, a.y - b.y);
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
  const spacing = snapSpacing(grid, pixelsPerMetre);
  if (spacing === null) {
    return null;
  }
  const axes = axesOf(grid);
  const round = (value: number) => Math.round(value / spacing) * spacing;
  const crossing = fromGrid(round(dot(point, axes.along)), round(dot(point, axes.across)), axes);
  return distance(point, crossing) <= radius ? crossing : null;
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
  const spacing = snapSpacing(grid, pixelsPerMetre);
  if (spacing === null) {
    return null;
  }
  const axes = axesOf(grid);
  const [u, v] = [dot(point, axes.along), dot(point, axes.across)];
  const round = (value: number) => Math.round(value / spacing) * spacing;
  const candidates = [fromGrid(round(u), v, axes), fromGrid(u, round(v), axes)];
  const nearest = candidates.reduce((a, b) => (distance(point, b) < distance(point, a) ? b : a));
  return distance(point, nearest) <= radius ? nearest : null;
}

/**
 * Where `line` crosses lines of `grid`, the crossing nearest to `point`, if within `radius`,
 * with whether it is a crossing of the grid too (`onCrossing`); `null` if there is none, or
 * if at `pixelsPerMetre` the plan draws no lines of the grid. Lines parallel to `line` do
 * not cross it.
 */
export function gridLineCrossing(
  line: GridSnapLine,
  point: ProjectPoint,
  radius: number,
  grid: ConstructionGrid,
  pixelsPerMetre: number,
): { point: ProjectPoint; onCrossing: boolean } | null {
  const spacing = snapSpacing(grid, pixelsPerMetre);
  if (spacing === null) {
    return null;
  }
  const axes = axesOf(grid);
  const { origin, direction } = line;
  // Along the line, t from its origin: the coordinate across a family is o + t·d.
  const t = dot({ x: point.x - origin.x, y: point.y - origin.y }, direction);
  const candidates = [axes.along, axes.across].flatMap((axis) => {
    const [o, d] = [dot(origin, axis), dot(direction, axis)];
    if (Math.abs(d) < 1e-9) {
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
      distance(point, candidate) <= radius &&
      (nearest === null || distance(point, candidate) < distance(point, nearest))
    ) {
      nearest = candidate;
    }
  }
  if (nearest === null) {
    return null;
  }
  const onCrossing =
    onMultiple(dot(nearest, axes.along), spacing) && onMultiple(dot(nearest, axes.across), spacing);
  return { point: nearest, onCrossing };
}
