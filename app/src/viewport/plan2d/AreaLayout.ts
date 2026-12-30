import { GLOBAL_HATCH_ORIENTATION, type HatchOrientation } from "../PlanGeometry";
import { FACE_PLACES, forEachCorner, type PlanFace } from "./FaceLayout";
import type { BufferLayout, Look } from "./StoreyBuffer";

/*
 * How the solid fills and hatches of the floor plan lie in a buffer (ADR 0024): faces, each vertex
 * with its coordinate in the hatch pattern, in which the shader finds the lines.
 */

/** A face with a solid fill or a hatch. */
export interface PlanArea extends PlanFace {
  look: Look;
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
  ...FACE_PLACES,
  geometry: { position: 3, hatch: 2, axes: 4 },
  look: ["paint", "pen"],

  write({ position, hatch, axes }, first, { triangles, orientation }, origin) {
    const change = patternAxes(orientation) ?? [0, 0, 0, 0];
    const from = isGlobal(orientation) ? origin : orientation.origin;
    forEachCorner(triangles, origin, (corner, x, y) =>
      position.setXYZ(first + corner, x, y, 0),
    );
    forEachCorner(triangles, from, (corner, x, y) => {
      const [u, v] = [change[0] * x + change[2] * y, change[1] * x + change[3] * y];
      hatch.setXY(first + corner, u, v);
      axes.setXYZW(first + corner, ...change);
    });
  },
};
