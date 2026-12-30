/*
 * The handrail of a stair in the mock (#608), as the kernel has it
 * (`stair/handrail.rs`, `stair/validation.rs`): where it lies in the floor plan, and the checks
 * that it has room inside the width of the stair and clears the steps and stringers below it. Also
 * the check of a spiral stair (#611) that its turns do not meet, for which the handrail counts.
 */

import { PLANE_TOLERANCE } from "../../plan/Plane";
import type { StairFlight } from "../../plan/StairFlight";
import type { StairLayout } from "../../plan/StairLayout";
import { roundCoordinate } from "../../plan/WallPlan";
import type { MockStairValues } from "./StairParameters";

/** The diameter of the standard profile (metres), the only one while a project has no profiles. */
const HANDRAIL_DIAMETER = 0.042;

/** The least clear distance between the handrail and the column of a spiral stair (metres). */
const CLEAR_OF_COLUMN = 0.01;

/** The sides, left and right seen upwards, the value `side` of a handrail or stringer names. */
function sidesOf(side: unknown): readonly [boolean, boolean] {
  return [side !== "right", side !== "left"];
}

/**
 * Whether a stair with `layout` and `values` has a stringer on its left and on its right where
 * its values say so: never at the column of a spiral stair.
 */
export function stringerSides(
  { flight }: StairLayout,
  values: MockStairValues,
): readonly [boolean, boolean] {
  const sides = sidesOf(values["stringer.side"]);
  return flight?.withStringer(sides) ?? sides;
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

/** The least going the steps of `flight` have along either side. */
function leastGoing(flight: StairFlight, { edgeDistances: [left, right] }: StairLayout): number {
  return Math.min(
    ...[flight.edge(-right), flight.edge(left)].flatMap((side) =>
      Array.from({ length: side.steps }, (_, step) => side.going(step)),
    ),
  );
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
  // On the narrow side of its winders a stair is steeper than along its Walking Line.
  const steepest =
    layout.flight === null
      ? rise
      : riser / Math.min(leastGoing(layout.flight, layout), going);
  const nosing = length("tread.nosing");
  const [stringerLeft, stringerRight] = stringerSides(layout, values);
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
    // Round the turn of winders it is level over as much as its mitre takes up.
    const post =
      layout.flight !== null
        ? 2 * length("stringer.thickness") * layout.flight.sharpestTurn * steepest
        : layout.landings.length === 0
          ? 0
          : riser + nosing * rise;
    stringerAbove = (length("stringer.height") * slant - steps) / 2 + post;
  }
  const least = HANDRAIL_DIAMETER * Math.hypot(steepest, 1) + Math.max(stringerAbove, 0);
  const needed = Math.ceil(least * 1000) / 1000;
  const round = layout.flight?.round ?? null;
  const atColumn = round !== null && (round.sign > 0 ? left : right);
  return [
    ...(offset >= limit - PLANE_TOLERANCE
      ? [
          `parameters.handrail.wallOffset must be less than the ${room} without the handrail of ${limit} m`,
        ]
      : []),
    ...(atColumn && offset < CLEAR_OF_COLUMN - PLANE_TOLERANCE
      ? [
          `parameters.handrail.wallOffset must be at least ${CLEAR_OF_COLUMN} m to clear the column`,
        ]
      : []),
    ...(length("handrail.height") < needed - PLANE_TOLERANCE
      ? [
          `parameters.handrail.height must be at least ${needed} m to clear the ${stringerAbove > 0 ? "stringers" : "steps"}`,
        ]
      : []),
  ];
}

/**
 * Why a spiral stair with `values` would run into itself where one turn lies above the one before;
 * nothing for any other stair and for less than a turn.
 */
export function turnErrors(layout: StairLayout, values: MockStairValues): string[] {
  const round = layout.flight?.round ?? null;
  if (round === null) {
    return [];
  }
  const length = (key: string) => Number(values[key] ?? 0);
  const { riserHeight: riser, going, riserCount } = layout;
  const step = going / round.radius;
  // The nosing and the handrail begin up to half a step before the first riser.
  if (step * (riserCount - 1 + 0.5) <= 2 * Math.PI) {
    return [];
  }
  const slant = Math.hypot(riser / going, 1);
  const stringer = values.construction === "stringer" ? length("stringer.height") * slant : null;
  const below = stringer ?? length("tread.thickness") + length("waist.thickness") * slant;
  const rail = values["handrail.enabled"] === true ? length("handrail.height") : 0;
  const above = Math.max(stringer ?? 0, rail);
  // Its lines lie at most a riser off the front edges of the steps, on either side.
  const needed = Math.ceil((above + below + 2 * riser) * 1000) / 1000;
  const height = Math.round(((riser * 2 * Math.PI) / step) * 1000) / 1000;
  return height < needed - PLANE_TOLERANCE
    ? [
        `parameters.spiral.angle leaves ${height} m of height for a full turn, but the stair itself takes up ${needed} m: turn it by less or make it higher`,
      ]
    : [];
}
