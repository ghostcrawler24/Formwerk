/*
 * The handrail of a stair in the mock (#608), as the kernel has it
 * (`stair/handrail.rs`, `stair/validation.rs`): where it lies in the floor plan, and the checks
 * that it has room inside the width of the stair and clears the steps and stringers below it.
 */

import { PLANE_TOLERANCE } from "../../plan/Plane";
import type { StairLayout } from "../../plan/StairLayout";
import { roundCoordinate } from "../../plan/WallPlan";
import type { MockStairValues } from "./StairParameters";

/** The diameter of the standard profile (metres), the only one while a project has no profiles. */
const HANDRAIL_DIAMETER = 0.042;

/** The sides, left and right seen upwards, the value `side` of a handrail or stringer names. */
function sidesOf(side: unknown): readonly [boolean, boolean] {
  return [side !== "right", side !== "left"];
}

/**
 * How far to the left of the Walking Line the axis of each rail of a stair with `values` lies, the
 * left one first; none without a handrail.
 */
export function handrailAxes({ edgeDistances }: StairLayout, values: MockStairValues): number[] {
  if (values["handrail.enabled"] !== true) {
    return [];
  }
  const [left, right] = edgeDistances;
  const inset = Number(values["handrail.wallOffset"] ?? 0) + HANDRAIL_DIAMETER / 2;
  const [hasLeft, hasRight] = sidesOf(values["handrail.side"]);
  return [...(hasLeft ? [left - inset] : []), ...(hasRight ? [inset - right] : [])];
}

/** What of the handrail of a stair with `values` does not fit onto its `layout`. */
export function handrailErrors(layout: StairLayout, values: MockStairValues): string[] {
  if (values["handrail.enabled"] !== true) {
    return [];
  }
  const length = (key: string) => Number(values[key] ?? 0);
  const [left, right] = sidesOf(values["handrail.side"]);
  const [room, breadth] =
    left && right ? ["half width", length("width") / 2] : ["width", length("width")];
  const offset = length("handrail.wallOffset");
  const limit = roundCoordinate(breadth - HANDRAIL_DIAMETER);

  const { riserHeight: riser, going } = layout;
  const rise = riser / going;
  const slant = Math.hypot(rise, 1);
  const nosing = length("tread.nosing");
  const [stringerLeft, stringerRight] = sidesOf(values["stringer.side"]);
  const aboveStringer =
    values.construction === "stringer" &&
    ((left && stringerLeft) || (right && stringerRight)) &&
    offset < length("stringer.thickness") - PLANE_TOLERANCE;
  // How far a stringer below the handrail reaches above the front edges of the steps; at an inner
  // corner its post on the landing ends a riser higher.
  let stringerAbove = 0;
  if (aboveStringer) {
    const board = values["riser.closed"] === true ? length("riser.thickness") : 0;
    const steps = nosing * rise + length("tread.thickness") + riser + board * rise;
    const post = layout.landings.length === 0 ? 0 : riser + nosing * rise;
    stringerAbove = (length("stringer.height") * slant - steps) / 2 + post;
  }
  const least = HANDRAIL_DIAMETER * slant + Math.max(stringerAbove, 0);
  const needed = Math.ceil(least * 1000) / 1000;
  return [
    ...(offset >= limit - PLANE_TOLERANCE
      ? [
          `parameters.handrail.wallOffset must be less than the ${room} without the handrail of ${limit} m`,
        ]
      : []),
    ...(length("handrail.height") < needed - PLANE_TOLERANCE
      ? [
          `parameters.handrail.height must be at least ${needed} m to clear the ${stringerAbove > 0 ? "stringers" : "steps"}`,
        ]
      : []),
  ];
}
