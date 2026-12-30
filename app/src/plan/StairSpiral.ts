/*
 * The spiral stair (Spindeltreppe, #611), as in the kernel's `component/stair/spiral.rs`, which
 * says how: its Walking Line has two points, the Antritt and the centre, their distance is the
 * radius of the circle it climbs along. The circle is a line of straight pieces with the corners
 * of the column, so that the steps lie flat against it.
 */

import { PLANE_TOLERANCE } from "./Plane";
import type { Bent, RiserLine } from "./StairFlight";
import type { Line, StairShape } from "./StairLayout";
import { StairLayoutError } from "./StairLayoutError";
import { roundCoordinate } from "./WallPlan";

type Point = [number, number];

/** How a spiral stair turns (`parameters.spiral`). */
export interface StairSpiral {
  /** Seen upwards: `left`, with the column on the left, or `right`. */
  readonly turn: string;
  /** From the first to the last riser, in degrees. */
  readonly angle: number;
}

/** The circle of a Walking Line round the column. */
export interface Round {
  readonly antritt: Point;
  readonly centre: Point;
  readonly radius: number;
  /** 1 to the left, -1 to the right. */
  readonly sign: 1 | -1;
}

/** The column (Säule) of a spiral stair, from its base to its top. */
export interface StairColumn {
  /** Its corners in plan, a ring counter-clockwise. */
  readonly outline: readonly Point[];
  /** The distance of its corners from the centre (metres). */
  readonly radius: number;
}

/** The corners of a full turn. */
const CORNERS = 24;

/** The least radius of the column (metres). */
const LEAST_COLUMN = 0.05;

/** The least going of a step at the column (metres). */
const LEAST_AT_COLUMN = 0.005;

/** The Walking Line of the spiral stair `shape` as one piece as long as its arc. */
export function spiralLine(
  { walkingLine }: StairShape,
  { turn, angle }: StairSpiral,
  edgeDistances: readonly [number, number],
): Line {
  if (walkingLine.length !== 2) {
    throw new StairLayoutError(
      "spiralPoints",
      `placement.walkingLine of a spiral stair must have exactly two points, the Antritt and the centre, but has ${walkingLine.length}: remove its turns first`,
    );
  }
  const [antritt, centre] = walkingLine.map(([x, y]): Point => [x, y]);
  const radius = Math.hypot(centre[0] - antritt[0], centre[1] - antritt[1]);
  if (radius <= PLANE_TOLERANCE) {
    throw new StairLayoutError(
      "samePoint",
      "placement.walkingLine point 2 must not lie on the point before it",
    );
  }
  if (!(angle > 0 && Number.isFinite(angle))) {
    throw new StairLayoutError("notPositive", "parameters.spiral.angle must be greater than zero");
  }
  const round: Round = { antritt, centre, radius, sign: turn === "right" ? -1 : 1 };
  const needed = innerDistance(round, edgeDistances) + LEAST_COLUMN;
  if (radius < needed - PLANE_TOLERANCE) {
    const atLeast = Math.ceil(needed * 1000) / 1000;
    throw new StairLayoutError(
      "spiralRadius",
      `placement.walkingLine must be at least ${atLeast} m long from the Antritt to the centre, for the width of the spiral stair and its column`,
      atLeast,
    );
  }
  return {
    points: [antritt, centre],
    numbers: [1, 2],
    directions: [[(centre[0] - antritt[0]) / radius, (centre[1] - antritt[1]) / radius]],
    lengths: [radius * ((angle * Math.PI) / 180)],
    turns: [],
    setbacks: [],
    edgeDistances,
    wound: true,
    round,
  };
}

/**
 * Throws unless `treads` treads with the going `going`, which can be the `given` one, can be
 * steps round the column at all.
 */
export function checkSpiral(
  round: Round,
  edgeDistances: readonly [number, number],
  treads: number,
  going: number,
  given: boolean,
): void {
  const { radius } = round;
  const whole = (going * treads) / radius;
  if (going / radius >= Math.PI - PLANE_TOLERANCE) {
    if (given) {
      const limit = Math.floor(Math.PI * radius * 1000) / 1000;
      throw new StairLayoutError(
        "spiralGoing",
        `parameters.goingOverride must be less than half a turn of the spiral stair, ${limit} m`,
        limit,
      );
    }
    const needed = Math.floor(whole / Math.PI + PLANE_TOLERANCE) + 2;
    throw new StairLayoutError(
      "spiralSteps",
      `must have at least ${needed} risers to turn that far: every step of a spiral stair takes less than half a turn`,
      needed,
    );
  }
  const least = (LEAST_AT_COLUMN * treads) / columnRadius(round, edgeDistances);
  if (whole < least - PLANE_TOLERANCE) {
    const needed = Math.ceil(((least * 180) / Math.PI) * 10) / 10;
    throw new StairLayoutError(
      "spiralAngle",
      `must turn by at least ${needed} degrees, so that its steps have a going at the column`,
      needed,
    );
  }
}

/** Of the distances to either side of the Walking Line the one to the column. */
function innerDistance({ sign }: Round, [left, right]: readonly [number, number]): number {
  return sign > 0 ? left : right;
}

function columnRadius(round: Round, edgeDistances: readonly [number, number]): number {
  return round.radius - innerDistance(round, edgeDistances);
}

/** The column of the stair that reaches `edgeDistances` to either side of its Walking Line. */
export function columnOf(round: Round, edgeDistances: readonly [number, number]): StairColumn {
  const radius = columnRadius(round, edgeDistances);
  const outline = Array.from({ length: CORNERS }, (_, corner): Point => {
    const [x, y] = turnedAt(round, (2 * Math.PI * corner) / CORNERS, radius / round.radius);
    return [roundCoordinate(x), roundCoordinate(y)];
  });
  return { outline, radius };
}

/** How long the line `offset` to the left of the Walking Line is, as a share of it. */
export function shareAt({ radius, sign }: Round, offset: number): number {
  return 1 - (offset * sign) / radius;
}

/**
 * The Walking Line of `treads` treads with the going `going` as straight pieces, one before the
 * Antritt for the nosing there, and its risers, which point to the centre.
 */
export function roundLine(
  round: Round,
  treads: number,
  going: number,
): { readonly line: Bent; readonly risers: RiserLine[] } {
  const { centre, radius, sign } = round;
  const corner = (2 * Math.PI) / CORNERS;
  const step = going / radius;
  const pieces = Math.max(Math.ceil((step * treads) / corner - 1e-6), 1);
  const points = Array.from({ length: pieces + 2 }, (_, index) =>
    turnedAt(round, sign * corner * (index - 1), 1),
  );
  const chord = 2 * radius * Math.sin(corner / 2);
  const directions = points
    .slice(1)
    .map(([x, y], index): Point => [(x - points[index][0]) / chord, (y - points[index][1]) / chord]);
  const risers = Array.from({ length: treads + 1 }, (_, riser): RiserLine => {
    const angle = step * riser;
    const from = Math.min(Math.floor(angle / corner + 1e-9), pieces - 1);
    // The ray at this angle crosses the piece.
    const beyond = angle - corner * from - corner / 2;
    const along = radius * Math.cos(corner / 2) * Math.tan(beyond) + chord / 2;
    const piece = from + 1;
    const [x, y] = points[piece];
    const [dx, dy] = directions[piece];
    const point: Point = [x + dx * along, y + dy * along];
    const inwards: Point = [centre[0] - point[0], centre[1] - point[1]];
    const length = sign * Math.hypot(...inwards);
    return {
      point,
      across: [inwards[0] / length, inwards[1] / length],
      pieces: [piece, piece],
      fan: null,
    };
  });
  const turns = directions.slice(1).map(() => sign * Math.tan(corner / 2));
  const places = points.map((_, index) => chord * (index - 1));
  return { line: { points, directions, turns, places, round }, risers };
}

/** The Antritt turned round the centre by `angle` to the left, at `share` of its distance. */
function turnedAt({ antritt, centre }: Round, angle: number, share: number): Point {
  const [x, y] = [(antritt[0] - centre[0]) * share, (antritt[1] - centre[1]) * share];
  const [sine, cosine] = [Math.sin(angle), Math.cos(angle)];
  return [centre[0] + x * cosine - y * sine, centre[1] + y * cosine + x * sine];
}
