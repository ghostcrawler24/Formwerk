/**
 * The arithmetic of the floor plan, without three.js: how wide a pen draws, how dense a
 * hatch pattern is at a paper scale, and which segments of a line family lie in a polygon. All
 * lengths are in metres in the model, unless a name says otherwise.
 */

import { PLANE_TOLERANCE } from "../plan/Plane";

/** A point in plan, `[x, y]` in project coordinates (metres). */
export type PlanCoordinates = readonly [number, number];

/** A straight piece of a line from one point to another. */
export type PlanSegment = readonly [PlanCoordinates, PlanCoordinates];

/**
 * The paper scale (Papiermaßstab) of a floor plan until Saved Views (M14) set one: 1:100, so
 * 1 mm on paper is 0.1 m in the model. Pen widths and lengths bound to paper hold in the
 * paper scale, never in the zoom (#193).
 */
export const DEFAULT_PAPER_SCALE = 100;

/**
 * A length of `millimetres` on paper in the model at the paper scale 1:`paperScale`, e.g.
 * 0.5 mm at 1:100 are 0.05 m, at 1:50 0.025 m.
 */
function paperLength(millimetres: number, paperScale: number): number {
  return (millimetres * paperScale) / 1000;
}

/**
 * How wide a pen of `widthMillimetres` on paper draws in the model at the paper scale
 * 1:`paperScale`, but at least one pixel at `pixelsPerMetre`, so that thin pens stay
 * visible from afar.
 */
export function penWidth(
  widthMillimetres: number,
  paperScale: number,
  pixelsPerMetre: number,
): number {
  return Math.max(paperLength(widthMillimetres, paperScale), 1 / pixelsPerMetre);
}

/**
 * A length of a hatch pattern in the model: one bound to the model (`"model"`) is metres
 * already; one bound to paper (`"paper"`) is millimetres on paper at the paper scale
 * 1:`paperScale`, like the width of a pen, so it keeps its size in the model at every zoom
 * (Archicad: *Scale-independent*, #193).
 */
export function hatchLength(length: number, scale: "paper" | "model", paperScale: number): number {
  return scale === "model" ? length : paperLength(length, paperScale);
}

/**
 * A length of a Line Type in the model (#178): one bound to the model (`"model"`) is metres
 * already; one bound to paper (`"paper"`) is millimetres on paper at the paper scale
 * 1:`paperScale`, so its dashes keep their length in the model when zooming, like the width
 * of a pen.
 */
export function dashLength(length: number, scale: "paper" | "model", paperScale: number): number {
  return scale === "model" ? length : paperLength(length, paperScale);
}

/**
 * The dashes of the polyline of `segments` (pieces end to end) in `pattern`, the lengths of
 * a dash and the gap after it in turn, in metres: the pattern starts at the first point and
 * runs on across the corners, a dash over a corner in one piece on each side of it, and the
 * last dash may be cut short. Without a pattern of lengths above zero, the segments
 * themselves.
 */
export function dashSegments(
  segments: readonly PlanSegment[],
  pattern: readonly number[],
): PlanSegment[] {
  if (pattern.length === 0 || !pattern.every((length) => length > 0 && Number.isFinite(length))) {
    return [...segments];
  }
  // Lengths up to the tolerance of plan geometry are rounding, not a piece of a dash.
  const tolerance = PLANE_TOLERANCE;
  const dashes: PlanSegment[] = [];
  let index = 0;
  let left = pattern[0];
  for (const [from, to] of segments) {
    const length = Math.hypot(to[0] - from[0], to[1] - from[1]);
    const at = (position: number): PlanCoordinates => [
      from[0] + ((to[0] - from[0]) * position) / length,
      from[1] + ((to[1] - from[1]) * position) / length,
    ];
    let position = 0;
    while (length - position > tolerance) {
      const step = Math.min(left, length - position);
      // Even places of the pattern are dashes, odd ones gaps.
      if (index % 2 === 0 && step > tolerance) {
        dashes.push([at(position), at(position + step)]);
      }
      position += step;
      left -= step;
      if (left <= tolerance) {
        index = (index + 1) % pattern.length;
        left = pattern[index];
      }
    }
  }
  return dashes;
}

/**
 * How a hatch lies in plan: the origin and the axes of the pattern's own coordinates, in
 * which its angles, spacings and offsets are measured; the point `(u, v)` of the pattern
 * lies at `origin + u · xAxis + v · yAxis`. The axes may be turned, but also scaled or
 * skewed (a distorted hatch).
 */
export interface HatchOrientation {
  readonly origin: PlanCoordinates;
  readonly xAxis: PlanCoordinates;
  readonly yAxis: PlanCoordinates;
}

/** A hatch at the project origin along x and y. */
export const GLOBAL_HATCH_ORIENTATION: HatchOrientation = {
  origin: [0, 0],
  xAxis: [1, 0],
  yAxis: [0, 1],
};

/**
 * The pieces of a family of parallel lines inside `polygon` (closed, its corners without
 * repeating the first): lines in the direction `angle` (degrees, counter-clockwise from x),
 * `spacing` apart, shifted by `offset` across their direction from the origin, all in the
 * pattern's coordinates of `orientation` (globally the project's). Each line is cut at the
 * edges of the polygon, so a concave polygon gives several pieces per line. Axes that lie
 * on one line give none.
 */
export function hatchSegments(
  polygon: readonly PlanCoordinates[],
  angle: number,
  spacing: number,
  offset: number,
  orientation: HatchOrientation = GLOBAL_HATCH_ORIENTATION,
): PlanSegment[] {
  const { origin, xAxis, yAxis } = orientation;
  const determinant = xAxis[0] * yAxis[1] - xAxis[1] * yAxis[0];
  if (determinant === 0) {
    return [];
  }
  // The polygon in the pattern's coordinates, and the pieces back in plan.
  const inPattern = polygon.map(([x, y]): PlanCoordinates => {
    const [dx, dy] = [x - origin[0], y - origin[1]];
    return [
      (dx * yAxis[1] - dy * yAxis[0]) / determinant,
      (xAxis[0] * dy - xAxis[1] * dx) / determinant,
    ];
  });
  const inPlan = ([u, v]: PlanCoordinates): PlanCoordinates => [
    origin[0] + u * xAxis[0] + v * yAxis[0],
    origin[1] + u * xAxis[1] + v * yAxis[1],
  ];
  return familySegments(inPattern, angle, spacing, offset).map(
    ([from, to]): PlanSegment => [inPlan(from), inPlan(to)],
  );
}

/** {@link hatchSegments} at the project origin along x and y. */
function familySegments(
  polygon: readonly PlanCoordinates[],
  angle: number,
  spacing: number,
  offset: number,
): PlanSegment[] {
  if (polygon.length < 3 || !(spacing > 0)) {
    return [];
  }
  const radians = (angle * Math.PI) / 180;
  const along: PlanCoordinates = [Math.cos(radians), Math.sin(radians)];
  const across: PlanCoordinates = [-along[1], along[0]];
  const dot = (point: PlanCoordinates, direction: PlanCoordinates) =>
    point[0] * direction[0] + point[1] * direction[1];
  const distances = polygon.map((point) => dot(point, across));
  const first = Math.ceil((Math.min(...distances) - offset) / spacing);
  const last = Math.floor((Math.max(...distances) - offset) / spacing);

  const segments: PlanSegment[] = [];
  for (let line = first; line <= last; line++) {
    const distance = offset + line * spacing;
    // Where the line crosses the edges, as positions along it; an edge counts from its
    // first corner on, without its last, so a line through a corner crosses once.
    const crossings: number[] = [];
    polygon.forEach((from, index) => {
      const to = polygon[(index + 1) % polygon.length];
      const [a, b] = [
        distances[index] - distance,
        distances[(index + 1) % polygon.length] - distance,
      ];
      if (a < 0 !== b < 0) {
        const share = a / (a - b);
        crossings.push(
          dot([from[0] + share * (to[0] - from[0]), from[1] + share * (to[1] - from[1])], along),
        );
      }
    });
    crossings.sort((x, y) => x - y);
    for (let index = 0; index + 1 < crossings.length; index += 2) {
      const point = (position: number): PlanCoordinates => [
        along[0] * position + across[0] * distance,
        along[1] * position + across[1] * distance,
      ];
      if (crossings[index + 1] > crossings[index]) {
        segments.push([point(crossings[index]), point(crossings[index + 1])]);
      }
    }
  }
  return segments;
}

/**
 * A construction grid (Konstruktionsraster): two families of lines through the project
 * origin, one in the direction `angle` (degrees, counter-clockwise from x) and one square to
 * it, every `major` metres a major line and every `minor` metres a minor line in between.
 */
export interface PlanGrid {
  readonly major: number;
  readonly minor: number;
  readonly angle: number;
}

/**
 * Lines of the grid closer than this on the screen, in px, are not drawn: below it, the
 * minor lines go, and further out the major lines too.
 */
export const GRID_MIN_PIXELS = 4;

/**
 * The major and minor lines of `grid` inside the convex `area` (e.g. the visible area), at
 * `pixelsPerMetre`: each family only while its lines are at least {@link GRID_MIN_PIXELS}
 * apart on the screen, and the minor lines without those on a major line. The lines of a
 * family lie at whole multiples of its spacing across its direction, in the grid's turned
 * axes `angle` and `angle + 90°`; a grid snap can round to the same multiples.
 */
export function gridSegments(
  grid: PlanGrid,
  area: readonly PlanCoordinates[],
  pixelsPerMetre: number,
): { major: PlanSegment[]; minor: PlanSegment[] } {
  const shown = (spacing: number) => spacing > 0 && spacing * pixelsPerMetre >= GRID_MIN_PIXELS;
  const onMajorLine = ([[x, y]]: PlanSegment, angle: number) => {
    const radians = (angle * Math.PI) / 180;
    const lines = (-x * Math.sin(radians) + y * Math.cos(radians)) / grid.major;
    return Math.abs(lines - Math.round(lines)) < 1e-6;
  };
  const family = (spacing: number, minor: boolean) =>
    shown(spacing)
      ? [grid.angle, grid.angle + 90].flatMap((angle) =>
          hatchSegments(area, angle, spacing, 0).filter(
            (segment) => !minor || !onMajorLine(segment, angle),
          ),
        )
      : [];
  return { major: family(grid.major, false), minor: family(grid.minor, true) };
}

/** The edges of the closed `polygon`, from each corner to the next and back to the first. */
export function edges(polygon: readonly PlanCoordinates[]): PlanSegment[] {
  return polygon.map((point, index) => [point, polygon[(index + 1) % polygon.length]]);
}

/** The pieces of the open polyline through `points`, from each point to the next. */
export function polylineSegments(points: readonly PlanCoordinates[]): PlanSegment[] {
  return points.slice(1).map((point, index) => [points[index], point]);
}
