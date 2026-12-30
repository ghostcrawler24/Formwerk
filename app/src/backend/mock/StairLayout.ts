/*
 * How the Walking Line of a stair splits into landings and treads in the mock (#604), as in the
 * kernel's `component/stair/layout.rs`: the number of risers, their height, the going and the
 * length of the runs, and the kernel's reason where there is no layout. The outlines of steps
 * and landings are left out: the scenes of the mock do not draw a stair.
 */

import { PLANE_TOLERANCE } from "../../plan/Plane";
import { roundCoordinate } from "../../plan/WallPlan";

type Point = readonly [number, number];

/** What decides the layout of a stair, like the kernel's `StairShape`; lengths in metres. */
export interface MockStairShape {
  readonly form: string;
  readonly walkingLine: readonly Point[];
  readonly walkingLineSide: string;
  readonly width: number;
  /** The heights above the project zero at which the stair begins and ends. */
  readonly base: number;
  readonly top: number;
  /** The length of a landing; `null` for the width. */
  readonly landingLength: number | null;
  /** What the number of risers follows from: the highest riser or two risers and one going. */
  readonly rise: { readonly kind: "targetRiser" | "stepRule"; readonly length: number };
  readonly riserCount: number | null;
  readonly going: number | null;
}

/** The computed values of a stair, by the keys of its parameter list. */
export interface MockStairLayout {
  readonly totalHeight: number;
  readonly riserCount: number;
  readonly riserHeight: number;
  readonly going: number;
  readonly runLength: number;
}

/** More risers than any stair has, as in the kernel. */
const MAX_RISERS = 500;

/** Up to this sine of the angle between them two pieces of the Walking Line are one. */
const STRAIGHT = 1e-6;

/** Treads a run between two landings has at least. */
const MIDDLE_TREADS = 2;

/** No layout: the end of the kernel's message after the stair. */
class NoLayout extends Error {}

/** Fewer risers than the landings need, which gives more risers where their number is free. */
class TooFewRisers extends NoLayout {
  constructor(readonly needed: number) {
    super(`parameters.riserCountOverride must be at least ${needed} with its landings`);
  }
}

/** The kernel's message of a Walking Line that is none. */
export const NO_WALKING_LINE = "placement.walkingLine must have at least two points [x, y]";

/** The layout of the stair `shape`, or the end of the kernel's message why it has none. */
export function stairLayout(shape: MockStairShape): MockStairLayout | string {
  try {
    return layoutOf(shape);
  } catch (error) {
    if (error instanceof NoLayout) {
      return error.message;
    }
    throw error;
  }
}

function layoutOf(shape: MockStairShape): MockStairLayout {
  if (shape.form !== "landing") {
    throw new NoLayout(`parameters.form ${shape.form} cannot be built yet, only landing`);
  }
  const line = lineOf(shape);
  const height = roundCoordinate(shape.top - shape.base);
  if (!(height > 0)) {
    throw new NoLayout(`must end above its beginning, but its total height is ${height} m`);
  }
  const { risers, treads, going } = risersOf(line, shape, height);
  return {
    totalHeight: height,
    riserCount: risers,
    riserHeight: roundCoordinate((shape.top - shape.base) / risers),
    going: roundCoordinate(going),
    runLength: roundCoordinate(going * treads.reduce((sum, count) => sum + count, 0)),
  };
}

/** The Walking Line as its straight pieces and how far the landing at each turn reaches back. */
interface Line {
  readonly lengths: readonly number[];
  readonly setbacks: readonly number[];
}

function lineOf(shape: MockStairShape): Line {
  const drawn = shape.walkingLine;
  if (drawn.length < 2 || drawn.flat().some((number) => !Number.isFinite(number))) {
    throw new NoLayout(NO_WALKING_LINE);
  }
  positive(shape.width, "parameters.width");
  if (shape.landingLength !== null) {
    positive(shape.landingLength, "parameters.landing.length");
  }
  const points: Point[] = [drawn[0]];
  const directions: Point[] = [];
  /** The tangent of half the angle of each turn, positive to the left. */
  const turns: number[] = [];
  const directed = (from: Point, to: Point): Point => {
    const length = distance(from, to);
    return [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
  };
  for (let index = 1; index < drawn.length; index += 1) {
    const [from, point] = [drawn[index - 1], drawn[index]];
    if (distance(from, point) <= PLANE_TOLERANCE) {
      throw new NoLayout(
        `placement.walkingLine point ${index + 1} must not lie on the point before it`,
      );
    }
    const direction = directed(from, point);
    const before = directions.at(-1);
    if (before !== undefined) {
      const sine = before[0] * direction[1] - before[1] * direction[0];
      const cosine = before[0] * direction[0] + before[1] * direction[1];
      if (Math.abs(sine) <= STRAIGHT) {
        if (cosine < 0) {
          throw new NoLayout(
            `placement.walkingLine must not run back on itself at point ${index}`,
          );
        }
        // The piece goes on: its end moves here.
        points[points.length - 1] = point;
        directions[directions.length - 1] = directed(points[points.length - 2], point);
        continue;
      }
      turns.push(sine / (1 + cosine));
    }
    directions.push(direction);
    points.push(point);
  }

  const { width, landingLength } = shape;
  const [left, right] =
    shape.walkingLineSide === "left"
      ? [0, width]
      : shape.walkingLineSide === "right"
        ? [width, 0]
        : [width / 2, width / 2];
  const needed = width * Math.max(0, ...turns.map(Math.abs));
  if (landingLength !== null && landingLength < needed - PLANE_TOLERANCE) {
    throw new NoLayout(
      `parameters.landing.length must be at least ${Math.ceil(needed * 1000) / 1000} m for the turns of its Walking Line`,
    );
  }
  const setbacks = turns.map((turn) => {
    const inner = Math.max(left * turn, -right * turn);
    const outer = Math.max(right * turn, -left * turn);
    return Math.max((landingLength ?? width) - outer, inner);
  });
  const lengths = points.slice(1).map((point, index) => distance(points[index], point));
  const tooShort = (piece: number) => {
    const from = points[piece];
    const number = drawn.findIndex(([x, y]) => x === from[0] && y === from[1]) + 1;
    return new NoLayout(
      `placement.walkingLine is too short after point ${Math.max(number, 1)} for the landings of its width`,
    );
  };
  // Between two turns both edges of the stair run on in the direction of the piece.
  for (let index = 0; index + 1 < turns.length; index += 1) {
    const turned = turns[index] + turns[index + 1];
    const length = lengths[index + 1];
    if (length - left * turned < -PLANE_TOLERANCE || length + right * turned < -PLANE_TOLERANCE) {
      throw tooShort(index + 1);
    }
  }
  const last = lengths.length - 1;
  if (lengths[0] - (setbacks[0] ?? 0) < -PLANE_TOLERANCE) {
    throw tooShort(0);
  }
  if (lengths[last] - (setbacks.at(-1) ?? 0) < -PLANE_TOLERANCE) {
    throw tooShort(last);
  }
  return { lengths, setbacks };
}

/** How the treads of a stair with a certain number of risers lie. */
interface Arrangement {
  /** The treads of each run. */
  readonly treads: readonly number[];
  readonly going: number;
}

/** The number of risers of the stair `shape` on `line`, `height` high, and its treads. */
function risersOf(
  line: Line,
  shape: MockStairShape,
  height: number,
): Arrangement & { readonly risers: number } {
  const tooMany = () => new NoLayout(`must have at most ${MAX_RISERS} risers`);
  const going = shape.going === null ? null : positive(shape.going, "parameters.goingOverride");
  if (shape.riserCount !== null) {
    if (shape.riserCount > MAX_RISERS) {
      throw tooMany();
    }
    return { risers: shape.riserCount, ...arranged(line, shape.riserCount, going) };
  }
  // At least `count` risers, more only where the landings need them.
  const atLeast = (count: number) => {
    if (count > MAX_RISERS) {
      throw tooMany();
    }
    const risers = Math.max(count, 2);
    try {
      return { risers, ...arranged(line, risers, going) };
    } catch (error) {
      if (error instanceof TooFewRisers) {
        return { risers: error.needed, ...arranged(line, error.needed, going) };
      }
      throw error;
    }
  };
  if (shape.rise.kind === "targetRiser") {
    const target = positive(shape.rise.length, "parameters.targetRiser");
    return atLeast(Math.ceil(height / target - PLANE_TOLERANCE));
  }
  const rule = positive(shape.rise.length, "parameters.stepRule");
  if (going !== null) {
    const riser = (rule - going) / 2;
    if (riser <= PLANE_TOLERANCE) {
      throw new NoLayout(
        "parameters.goingOverride must be less than parameters.stepRule, which is two risers and one going",
      );
    }
    return atLeast(Math.round(height / riser));
  }
  // Two risers and one going get shorter with every riser: the closest is the last one longer
  // or the first one shorter than the rule, of two alike the flatter stair.
  const first = Math.floor((2 * height) / rule) + 1;
  let closest: (Arrangement & { risers: number; difference: number }) | null = null;
  for (let risers = Math.max(first, 2); risers <= MAX_RISERS; risers += 1) {
    let arrangement: Arrangement;
    try {
      arrangement = arranged(line, risers, null);
    } catch (error) {
      if (error instanceof TooFewRisers) {
        continue;
      }
      throw error;
    }
    const step = (2 * height) / risers + arrangement.going;
    const difference = Math.abs(step - rule);
    if (closest === null || difference <= closest.difference + PLANE_TOLERANCE) {
      closest = { ...arrangement, risers, difference };
    }
    if (step <= rule) {
      break;
    }
  }
  if (closest === null) {
    throw tooMany();
  }
  return closest;
}

/** How the treads of `risers` risers lie, with the going `given` or the largest that fits. */
function arranged(line: Line, risers: number, given: number | null): Arrangement {
  // The first and the last turn of each landing.
  const landings = line.setbacks.map((_, turn): [number, number] => [turn, turn]);
  for (;;) {
    const rooms = Array.from({ length: landings.length + 1 }, (_, run) => {
      const before = run === 0 ? null : landings[run - 1][1];
      const after = run === landings.length ? null : landings[run][0];
      const setback = (turn: number | null) => (turn === null ? 0 : line.setbacks[turn]);
      const piece = before === null ? 0 : before + 1;
      return Math.max(line.lengths[piece] - setback(before) - setback(after), 0);
    });
    // Of the runs between two landings that `holds` the one with the least room.
    const shortest = (holds: (run: number) => boolean): number | null => {
      let least: number | null = null;
      for (let run = 1; run < landings.length; run += 1) {
        if (holds(run) && (least === null || rooms[run] < rooms[least])) {
          least = run;
        }
      }
      return least;
    };
    const needed = landings.length + 2;
    let oneLanding: number;
    if (risers < needed) {
      const run = shortest(() => true);
      if (run === null) {
        throw new TooFewRisers(needed);
      }
      oneLanding = run;
    } else {
      const treads = distributed(risers - 1 - landings.length, rooms, given);
      const run = shortest((candidate) => treads[candidate] < MIDDLE_TREADS);
      if (run === null) {
        const going =
          given ??
          Math.min(
            ...rooms.flatMap((room, index) => (treads[index] > 0 ? [room / treads[index]] : [])),
          );
        if (going <= PLANE_TOLERANCE) {
          throw new NoLayout(
            "placement.walkingLine has no length left for a tread beside its landings",
          );
        }
        return { treads, going };
      }
      oneLanding = run;
    }
    const [[, last]] = landings.splice(oneLanding, 1);
    landings[oneLanding - 1][1] = last;
  }
}

/**
 * `count` treads on runs with `rooms`, one after the other to the run where it is deepest, of two
 * alike to the longer one, then to the lower one; with the going `going` no more on a run than
 * fit, except on the last one, which has no end.
 */
function distributed(count: number, rooms: readonly number[], going: number | null): number[] {
  const last = rooms.length - 1;
  const onRuns = rooms.map(() => 0);
  for (let tread = 0; tread < count; tread += 1) {
    const depth = (run: number) => rooms[run] / (onRuns[run] + 1);
    let deepest: number | null = null;
    for (let run = 0; run < rooms.length; run += 1) {
      if (run !== last && going !== null && depth(run) < going - PLANE_TOLERANCE) {
        continue;
      }
      if (deepest === null) {
        deepest = run;
        continue;
      }
      const deeper = depth(run) - depth(deepest);
      if (
        deeper > PLANE_TOLERANCE ||
        (Math.abs(deeper) <= PLANE_TOLERANCE && rooms[run] > rooms[deepest] + PLANE_TOLERANCE)
      ) {
        deepest = run;
      }
    }
    onRuns[deepest ?? last] += 1;
  }
  return onRuns;
}

function distance([fromX, fromY]: Point, [toX, toY]: Point): number {
  return Math.hypot(toX - fromX, toY - fromY);
}

/** `value` if it is a length greater than zero, else the kernel's reason naming `what`. */
function positive(value: number, what: string): number {
  if (!(value > 0 && Number.isFinite(value))) {
    throw new NoLayout(`${what} must be greater than zero`);
  }
  return value;
}
