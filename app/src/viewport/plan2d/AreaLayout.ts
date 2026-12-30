import { GLOBAL_HATCH_ORIENTATION, type HatchOrientation, type PlanCoordinates } from "../PlanGeometry";
import type { BufferItem, BufferLayout } from "./StoreyBuffer";

/*
 * How the areas of the floor plan lie in a buffer (ADR 0024): the triangles of a face, each vertex
 * with its coordinate in the hatch pattern, in which the shader finds the lines.
 */

/** The triangles of a face: its corners, and three of them per triangle. */
export interface AreaTriangles {
  readonly points: readonly PlanCoordinates[];
  readonly indices: ArrayLike<number>;
}

/** A face with a solid fill or a hatch. */
export interface PlanArea extends BufferItem {
  readonly triangles: AreaTriangles;
  /** How its hatch lies; its axes must not lie on one line. */
  readonly orientation: HatchOrientation;
}

/**
 * Whether a hatch at `orientation` lies at the project origin along x and y. Its coordinates count
 * from the origin of the storey, and the rest is in the row of its pattern; those of any other
 * count from its own origin, which is near.
 */
export function isGlobal({ origin, xAxis, yAxis }: HatchOrientation): boolean {
  const global = GLOBAL_HATCH_ORIENTATION;
  return [
    [origin, global.origin],
    [xAxis, global.xAxis],
    [yAxis, global.yAxis],
  ].every(([one, other]) => one[0] === other[0] && one[1] === other[1]);
}

/**
 * How the coordinate in the pattern changes per metre along x (first two) and along y; `null` where
 * the axes of `orientation` lie on one line.
 */
export function patternAxes({
  xAxis,
  yAxis,
}: HatchOrientation): readonly [number, number, number, number] | null {
  const determinant = xAxis[0] * yAxis[1] - xAxis[1] * yAxis[0];
  return determinant === 0
    ? null
    : [
        yAxis[1] / determinant,
        -xAxis[1] / determinant,
        -yAxis[0] / determinant,
        xAxis[0] / determinant,
      ];
}

/** Position; coordinate in the pattern; its change per metre along x and along y. */
export const AREA_LAYOUT: BufferLayout<PlanArea, "position" | "hatch" | "axes"> = {
  geometry: { position: 3, hatch: 2, axes: 4 },
  vertices: 1,
  placesOf: ({ triangles }) => triangles.points.length,
  indicesOf: ({ triangles }) => triangles.indices.length,
  indexAt: ({ triangles }, at) => triangles.indices[at],

  // All differences are taken in f64: only what is left is rounded to f32.
  write({ position, hatch, axes }, first, { triangles, orientation }, origin) {
    const change = patternAxes(orientation) ?? [0, 0, 0, 0];
    const from = isGlobal(orientation) ? origin : orientation.origin;
    triangles.points.forEach(([x, y], index) => {
      const vertex = first + index;
      const [dx, dy] = [x - from[0], y - from[1]];
      position.setXYZ(vertex, x - origin[0], y - origin[1], 0);
      hatch.setXY(vertex, change[0] * dx + change[2] * dy, change[1] * dx + change[3] * dy);
      axes.setXYZW(vertex, ...change);
    });
  },
};
