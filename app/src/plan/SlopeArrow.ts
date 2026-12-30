/*
 * The slope arrow of a slab in plan (#314), as the core draws it (`arrow_lines` in
 * `crates/application-orchestrator/src/scene/slab.rs`): its shaft, {@link SLOPE_ARROW_LENGTH}
 * long from its start along its direction, and its head at the far end, two strokes back from
 * the tip at an angle to the shaft. The mock draws it so, the preview of „Gefälle“ shows it so
 * and a click on its shaft hits it. The direction is the way the slab falls.
 */

import { PLANE_TOLERANCE } from "./Plane";

/** Length of the shaft of a slope arrow in plan (metres), as in the core. */
export const SLOPE_ARROW_LENGTH = 1;

/** Length of each stroke of the head (metres), as in the core. */
const HEAD_LENGTH = 0.2;

/** The angle each stroke of the head makes with the shaft (degrees), as in the core. */
const HEAD_DEGREES = 25;

/** A point or a vector in plan, `[x, y]` in metres. */
type PlanPoint = readonly [number, number];

/** `direction` scaled to unit length; `null` for one shorter than 1e-9 or not finite. */
export function unitDirection([dx, dy]: PlanPoint): [number, number] | null {
  const length = Math.hypot(dx, dy);
  return length > PLANE_TOLERANCE && Number.isFinite(length) ? [dx / length, dy / length] : null;
}

/** The end of the shaft of the arrow from `start` along `direction`, of unit length. */
export function slopeArrowTip([x, y]: PlanPoint, [dx, dy]: PlanPoint): [number, number] {
  return [x + SLOPE_ARROW_LENGTH * dx, y + SLOPE_ARROW_LENGTH * dy];
}

/**
 * The lines of the arrow from `start` along `direction`, of unit length: its shaft from the
 * start to the tip, then its head from the end of one stroke over the tip to that of the
 * other.
 */
export function slopeArrowLines(
  start: PlanPoint,
  direction: PlanPoint,
): [[number, number][], [number, number][]] {
  const tip = slopeArrowTip(start, direction);
  return [[[start[0], start[1]], tip], arrowHead(tip, direction)];
}

/**
 * The head of an arrow with its `tip` along `direction`, of unit length, from the end of one
 * stroke over the tip to that of the other; the Walking Line of a stair has the same (#606).
 */
export function arrowHead(tip: PlanPoint, [dx, dy]: PlanPoint): [number, number][] {
  const stroke = (sign: number): [number, number] => {
    const radians = (sign * HEAD_DEGREES * Math.PI) / 180;
    const [sin, cos] = [Math.sin(radians), Math.cos(radians)];
    // Back from the tip, the direction turned by the angle.
    return [
      tip[0] - HEAD_LENGTH * (dx * cos - dy * sin),
      tip[1] - HEAD_LENGTH * (dx * sin + dy * cos),
    ];
  };
  return [stroke(1), [tip[0], tip[1]], stroke(-1)];
}
