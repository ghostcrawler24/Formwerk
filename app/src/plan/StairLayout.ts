/*
 * How the Walking Line of a stair splits into runs, landings and steps, as in the kernel's
 * `component/stair/layout.rs`, which decides: the tool *Treppe* shows it while drawing (#609) and
 * the mock answers with it (#604). The parity test keeps both the same.
 */

import { PLANE_TOLERANCE } from "./Plane";
import { StairFlight, winderRoom } from "./StairFlight";
import { StairLayoutError } from "./StairLayoutError";
import { checkSpiral, spiralLine, type Round, type StairSpiral } from "./StairSpiral";
import { roundCoordinate } from "./WallPlan";

export { StairLayoutError, type NoStairReason } from "./StairLayoutError";

type Point = [number, number];

/** What decides the layout of a stair, like the kernel's `StairShape`; lengths in metres. */
export interface StairShape {
  readonly form: string;
  /** How a spiral stair turns; not read for any other form. */
  readonly spiral?: StairSpiral | null;
  /** From the Antritt at the bottom to the Austritt at the top; of a spiral stair to the centre. */
  readonly walkingLine: readonly (readonly [number, number])[];
  /** Where it lies in its run, seen upwards: `center`, or `left` or `right` as its edge. */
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

/** A stair split into runs, landings and steps. */
export interface StairLayout {
  readonly base: number;
  readonly top: number;
  /** The Gesamthöhe, from `base` to `top`. */
  readonly totalHeight: number;
  /** The one onto the upper floor among them. */
  readonly riserCount: number;
  readonly riserHeight: number;
  /** The Auftritt of each tread. */
  readonly going: number;
  /** The length of all runs together, without the landings; of a wound flight along the line. */
  readonly runLength: number;
  /** How far the stair reaches to the left and to the right of its Walking Line. */
  readonly edgeDistances: readonly [number, number];
  /**
   * From the bottom to the top, one more than `landings`: landing `i` follows run `i`. None of a
   * wound stair, which has a `flight`.
   */
  readonly runs: readonly StairRun[];
  readonly landings: readonly StairLanding[];
  /**
   * The one flight of a stair with winders or of a spiral stair (#611), `null` of one with runs
   * and landings.
   */
  readonly flight: StairFlight | null;
}

/** A straight run (Lauf). */
export interface StairRun {
  /** The points of the Walking Line at its first and its last riser. */
  readonly start: Point;
  readonly end: Point;
  /** The direction upwards in plan, of length 1. */
  readonly direction: Point;
  readonly steps: readonly StairStep[];
}

/** A step (Stufe) of a run. */
export interface StairStep {
  /** The number of the riser that leads onto it, from 1 at the Antritt. */
  readonly number: number;
  /** The height of its top above the project zero. */
  readonly elevation: number;
  /** Seen upwards the lower right corner, the upper right, the upper left, the lower left. */
  readonly outline: readonly [Point, Point, Point, Point];
}

/** A landing (Podest) at one or more turns of the Walking Line. */
export interface StairLanding {
  /** As of a {@link StairStep}. */
  readonly number: number;
  readonly elevation: number;
  /** The Walking Line on it: where it begins, its turns, where it ends. */
  readonly path: readonly Point[];
  /** Its right and its left side, each with one point beside every point of `path`. */
  readonly sides: readonly [readonly Point[], readonly Point[]];
  /** A ring counter-clockwise without doubled corners. */
  readonly outline: readonly Point[];
}

/** More risers than any stair has, as in the kernel. */
const MAX_RISERS = 500;

/** Up to this sine of the angle between them two pieces of the Walking Line are one. */
const STRAIGHT = 1e-6;

/** Treads a run between two landings has at least. */
const MIDDLE_TREADS = 2;

/** The kernel's message of a Walking Line that is none. */
export const NO_WALKING_LINE = "placement.walkingLine must have at least two points [x, y]";

/** The layout of the stair `shape`, or why it has none. */
export function stairLayout(shape: StairShape): StairLayout | StairLayoutError {
  try {
    return layoutOf(shape);
  } catch (error) {
    if (error instanceof StairLayoutError) {
      return error;
    }
    throw error;
  }
}

/** The outline of `run`, counter-clockwise from its lower right corner; `null` without a step. */
export function runOutline({ steps }: StairRun): [Point, Point, Point, Point] | null {
  const [first, last] = [steps[0], steps.at(-1)];
  return first === undefined || last === undefined
    ? null
    : [first.outline[0], last.outline[1], last.outline[2], first.outline[3]];
}

/**
 * The outlines of the runs and then of the landings of `layout`, of a wound flight those of its
 * steps and then of its column, as the floor plan has them.
 */
export function stairOutlines(layout: StairLayout): (readonly Point[])[] {
  return [
    ...(layout.flight?.steps.map(({ outline }) => outline) ?? []),
    ...(layout.flight?.column ? [layout.flight.column.outline] : []),
    ...layout.runs.map(runOutline).filter((outline) => outline !== null),
    ...layout.landings.map(({ outline }) => outline),
  ];
}

/**
 * The Walking Line as it is built: from the first riser over the turns to the last one, which
 * with a going of its own is not the drawn end.
 */
export function builtWalkingLine({ runs, landings, flight }: StairLayout): Point[] {
  if (flight !== null) {
    return flight.walkingLine;
  }
  return [
    runs[0].start,
    ...landings.flatMap(({ path }) => path.slice(1, -1)),
    runs[runs.length - 1].end,
  ];
}

/** The direction upwards at the Austritt of `layout`, of length 1. */
export function endDirection({ runs, flight }: StairLayout): Point {
  return flight?.endDirection ?? runs[runs.length - 1].direction;
}

/** A straight piece of an edge of a stair. */
export interface StairEdge {
  /** Seen upwards. */
  readonly side: "left" | "right";
  readonly from: Point;
  readonly to: Point;
  /** Away from the stair across the edge, of length 1. */
  readonly outwards: Point;
}

/**
 * The edges of the runs and landings of `layout` beside its Walking Line, from the bottom to the
 * top; none on a side where the Walking Line is the edge (`walkingLineSide`).
 */
export function stairEdges({ edgeDistances, runs, landings, flight }: StairLayout): StairEdge[] {
  const [left, right] = edgeDistances;
  if (flight !== null) {
    const edges = (side: "left" | "right", distanceTo: number): StairEdge[] => {
      const outer = side === "left" ? 1 : -1;
      const points = distanceTo > 0 ? flight.edge(outer * distanceTo).whole() : [];
      return points.slice(1).map((to, index) => {
        const from = points[index];
        const length = distance(from, to);
        const [dx, dy] = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
        return { side, from, to, outwards: [-outer * dy, outer * dx] };
      });
    };
    return [...edges("right", right), ...edges("left", left)];
  }
  const along = (
    [dx, dy]: Point,
    onRight: [Point, Point],
    onLeft: [Point, Point],
  ): StairEdge[] => {
    const edges: StairEdge[] = [];
    if (right > 0) {
      edges.push({ side: "right", from: onRight[0], to: onRight[1], outwards: [dy, -dx] });
    }
    if (left > 0) {
      edges.push({ side: "left", from: onLeft[0], to: onLeft[1], outwards: [-dy, dx] });
    }
    return edges;
  };
  return [
    ...runs.flatMap((run) => {
      const outline = runOutline(run);
      return outline === null
        ? []
        : along(run.direction, [outline[0], outline[1]], [outline[3], outline[2]]);
    }),
    ...landings.flatMap(({ path, sides: [rights, lefts] }) =>
      path.slice(1).flatMap((to, index) => {
        const from = path[index];
        const length = distance(from, to);
        return length <= PLANE_TOLERANCE
          ? []
          : along(
              [(to[0] - from[0]) / length, (to[1] - from[1]) / length],
              [rights[index], rights[index + 1]],
              [lefts[index], lefts[index + 1]],
            );
      }),
    ),
  ];
}

function layoutOf(shape: StairShape): StairLayout {
  const line = lineOf(shape);
  const height = roundCoordinate(shape.top - shape.base);
  if (!(height > 0)) {
    throw new StairLayoutError("height", `must end above its beginning, but its total height is ${height} m`);
  }
  return laidOut(line, shape, height, risersOf(line, shape, height));
}

/** The Walking Line as its straight pieces and the turns between them. */
export interface Line {
  readonly points: readonly Point[];
  /** The number each point has as drawn, from 1. */
  readonly numbers: readonly number[];
  readonly directions: readonly Point[];
  readonly lengths: readonly number[];
  /** The tangent of half the angle of each turn, positive to the left. */
  readonly turns: readonly number[];
  /** How far the landing at each turn reaches back along both pieces. */
  readonly setbacks: readonly number[];
  readonly edgeDistances: readonly [number, number];
  /** Whether the stair is one flight, its turns with winders instead of landings. */
  readonly wound: boolean;
  /** The circle of a spiral stair, whose arc is the one piece of the line, else `null`. */
  readonly round: Round | null;
}

function lineOf(shape: StairShape): Line {
  const drawn = shape.walkingLine.map(([x, y]): Point => [x, y]);
  if (drawn.length < 2 || drawn.flat().some((number) => !Number.isFinite(number))) {
    throw new StairLayoutError("walkingLine", NO_WALKING_LINE);
  }
  positive(shape.width, "parameters.width");
  if (shape.landingLength !== null) {
    positive(shape.landingLength, "parameters.landing.length");
  }
  const { width, landingLength } = shape;
  const edgeDistances: [number, number] =
    shape.walkingLineSide === "left"
      ? [0, width]
      : shape.walkingLineSide === "right"
        ? [width, 0]
        : [width / 2, width / 2];
  if (shape.form === "spiral") {
    return spiralLine(shape, shape.spiral ?? { turn: "left", angle: 360 }, edgeDistances);
  }
  const points: Point[] = [drawn[0]];
  const numbers = [1];
  const directions: Point[] = [];
  const turns: number[] = [];
  const directed = (from: Point, to: Point): Point => {
    const length = distance(from, to);
    return [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
  };
  for (let index = 1; index < drawn.length; index += 1) {
    const [from, point] = [drawn[index - 1], drawn[index]];
    if (distance(from, point) <= PLANE_TOLERANCE) {
      throw new StairLayoutError(
        "samePoint",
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
          throw new StairLayoutError(
            "reversal",
            `placement.walkingLine must not run back on itself at point ${index}`,
          );
        }
        // The piece goes on: its end moves here.
        points[points.length - 1] = point;
        numbers[numbers.length - 1] = index + 1;
        directions[directions.length - 1] = directed(points[points.length - 2], point);
        continue;
      }
      turns.push(sine / (1 + cosine));
    }
    directions.push(direction);
    points.push(point);
    numbers.push(index + 1);
  }
  const wound = shape.form === "winder" && turns.length > 0;
  const [left, right] = edgeDistances;
  const needed = width * Math.max(0, ...turns.map(Math.abs));
  if (!wound && landingLength !== null && landingLength < needed - PLANE_TOLERANCE) {
    const atLeast = Math.ceil(needed * 1000) / 1000;
    throw new StairLayoutError(
      "landingTooShort",
      `parameters.landing.length must be at least ${atLeast} m for the turns of its Walking Line`,
      atLeast,
    );
  }
  const setbacks = turns.map((turn) => {
    const inner = Math.max(left * turn, -right * turn);
    const outer = Math.max(right * turn, -left * turn);
    return Math.max((landingLength ?? width) - outer, inner);
  });
  const lengths = points.slice(1).map((point, index) => distance(points[index], point));
  const tooShort = (piece: number) =>
    new StairLayoutError(
      "pieceTooShort",
      `placement.walkingLine is too short after point ${numbers[piece]} for the landings of its width`,
    );
  // Between two turns both edges of the stair run on in the direction of the piece.
  for (let index = 0; index + 1 < turns.length; index += 1) {
    const turned = turns[index] + turns[index + 1];
    const length = lengths[index + 1];
    if (length - left * turned < -PLANE_TOLERANCE || length + right * turned < -PLANE_TOLERANCE) {
      throw wound
        ? winderRoom(numbers[index + 1], Math.max(left * turned, -right * turned))
        : tooShort(index + 1);
    }
  }
  const line = {
    points,
    numbers,
    directions,
    lengths,
    turns,
    setbacks,
    edgeDistances,
    wound,
    round: null,
  };
  if (wound) {
    // What the winders need stands in `StairFlight.ts`.
    return line;
  }
  const last = lengths.length - 1;
  if (lengths[0] - (setbacks[0] ?? 0) < -PLANE_TOLERANCE) {
    throw tooShort(0);
  }
  if (lengths[last] - (setbacks.at(-1) ?? 0) < -PLANE_TOLERANCE) {
    throw tooShort(last);
  }
  return line;
}

/** How the treads of a stair with a certain number of risers lie. */
interface Arrangement {
  /** The first and the last turn of each landing. */
  readonly landings: readonly (readonly [number, number])[];
  /** The treads of each run. */
  readonly treads: readonly number[];
  readonly going: number;
}

/** The number of risers of the stair `shape` on `line`, `height` high, and its treads. */
function risersOf(
  line: Line,
  shape: StairShape,
  height: number,
): Arrangement & { readonly risers: number } {
  const tooMany = () => new StairLayoutError("tooManyRisers", `must have at most ${MAX_RISERS} risers`);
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
      const needed = neededRisers(error);
      if (needed !== null) {
        return { risers: needed, ...arranged(line, needed, going) };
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
      throw new StairLayoutError(
        "goingBeyondStepRule",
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
      if (neededRisers(error) !== null) {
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

/**
 * The piece the run `run` lies on, and how far from its beginning and its end the landings
 * `landings` leave room for it.
 */
function roomOf(
  line: Line,
  landings: Arrangement["landings"],
  run: number,
): { readonly piece: number; readonly before: number; readonly after: number } {
  const before = run === 0 ? null : landings[run - 1][1];
  const after = run === landings.length ? null : landings[run][0];
  const setback = (turn: number | null) => (turn === null ? 0 : line.setbacks[turn]);
  return {
    piece: before === null ? 0 : before + 1,
    before: setback(before),
    after: setback(after),
  };
}

/** The stair `shape`, `height` high, with `risers` risers whose treads lie as the rest says. */
function laidOut(
  line: Line,
  shape: StairShape,
  height: number,
  { risers, landings: turns, treads, going }: Arrangement & { readonly risers: number },
): StairLayout {
  const [left, right] = line.edgeDistances;
  const elevation = (riser: number) =>
    roundCoordinate(shape.base + (shape.top - shape.base) * (riser / risers));
  const laid = {
    base: shape.base,
    top: shape.top,
    totalHeight: height,
    riserCount: risers,
    riserHeight: roundCoordinate((shape.top - shape.base) / risers),
    going: roundCoordinate(going),
    runLength: roundCoordinate(going * treads.reduce((sum, count) => sum + count, 0)),
    edgeDistances: line.edgeDistances,
  };
  if (line.wound) {
    const flight =
      line.round === null
        ? StairFlight.winders(line, treads[0], going, elevation)
        : StairFlight.spiral(line.round, line.edgeDistances, treads[0], going, elevation);
    return { ...laid, runs: [], landings: [], flight };
  }
  // Where each run begins and ends along its piece.
  const extents = treads.map((count, run) => {
    const { piece, before } = roomOf(line, turns, run);
    const length = going * count;
    const endsAtTheEnd = run === turns.length && shape.going === null;
    const start = endsAtTheEnd ? line.lengths[piece] - length : before;
    return { piece, start, end: start + length };
  });
  const runs: StairRun[] = [];
  const landings: StairLanding[] = [];
  let firstRiser = 1;
  extents.forEach(({ piece, start, end }, run) => {
    const at = (step: number, offset: number) => beside(line, piece, start + going * step, offset);
    runs.push({
      start: beside(line, piece, start, 0),
      end: beside(line, piece, end, 0),
      direction: line.directions[piece],
      steps: Array.from({ length: treads[run] }, (_, step) => ({
        number: firstRiser + step,
        elevation: elevation(firstRiser + step),
        outline: [at(step, -right), at(step + 1, -right), at(step + 1, left), at(step, left)],
      })),
    });
    const number = firstRiser + treads[run];
    if (run < turns.length) {
      const [from, to] = turns[run];
      const next = extents[run + 1];
      const edge = (offset: number): Point[] => [
        beside(line, piece, end, offset),
        ...Array.from({ length: to - from + 1 }, (_, turn) => corner(line, from + turn, offset)),
        beside(line, next.piece, next.start, offset),
      ];
      landings.push({
        number,
        elevation: elevation(number),
        path: edge(0),
        sides: [edge(-right), edge(left)],
        outline: ring([...edge(-right), ...edge(left).reverse()]),
      });
    }
    firstRiser = number + 1;
  });
  return { ...laid, runs, landings, flight: null };
}

/** The point `along` from the beginning of the piece `piece`, `offset` to its left. */
function beside(line: Line, piece: number, along: number, offset: number): Point {
  const [dx, dy] = line.directions[piece];
  const [x, y] = line.points[piece];
  return [
    roundCoordinate(x + dx * along - dy * offset),
    roundCoordinate(y + dy * along + dx * offset),
  ];
}

/** Where the lines `offset` to the left of the two pieces at the turn `turn` cross. */
function corner(line: Line, turn: number, offset: number): Point {
  return beside(line, turn, line.lengths[turn] - offset * line.turns[turn], offset);
}

/** `points` as a ring without a corner on the one before it. */
export function ring(points: readonly Point[]): Point[] {
  const corners: Point[] = [];
  for (const point of points) {
    const last = corners.at(-1);
    if (last === undefined || distance(last, point) > PLANE_TOLERANCE) {
      corners.push(point);
    }
  }
  while (corners.length > 1 && distance(corners[0], corners[corners.length - 1]) <= PLANE_TOLERANCE) {
    corners.pop();
  }
  return corners;
}

/** How the treads of `risers` risers lie, with the going `given` or the largest that fits. */
function arranged(line: Line, risers: number, given: number | null): Arrangement {
  if (line.wound) {
    if (risers < 2) {
      throw tooFewRisers(2);
    }
    const whole = line.lengths.reduce((sum, length) => sum + length, 0);
    const going = given ?? whole / (risers - 1);
    if (line.round !== null) {
      checkSpiral(line.round, line.edgeDistances, risers - 1, going, given !== null);
    }
    return { landings: [], treads: [risers - 1], going };
  }
  const landings = line.setbacks.map((_, turn): [number, number] => [turn, turn]);
  for (;;) {
    const rooms = Array.from({ length: landings.length + 1 }, (_, run) => {
      const { piece, before, after } = roomOf(line, landings, run);
      return Math.max(line.lengths[piece] - before - after, 0);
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
        throw tooFewRisers(needed);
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
          throw new StairLayoutError(
            "noRoomForTreads",
            "placement.walkingLine has no length left for a tread beside its landings",
          );
        }
        return { landings, treads, going };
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

function tooFewRisers(needed: number): StairLayoutError {
  return new StairLayoutError(
    "tooFewRisers",
    `parameters.riserCountOverride must be at least ${needed} with its landings`,
    needed,
  );
}

/** How many risers `error` says the landings need at least; `null` for any other error. */
function neededRisers(error: unknown): number | null {
  return error instanceof StairLayoutError && error.reason === "tooFewRisers" ? error.needed : null;
}

/** `value` if it is a length greater than zero, else the kernel's reason naming `what`. */
function positive(value: number, what: string): number {
  if (!(value > 0 && Number.isFinite(value))) {
    throw new StairLayoutError("notPositive", `${what} must be greater than zero`);
  }
  return value;
}
