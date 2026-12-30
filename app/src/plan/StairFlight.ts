/*
 * A flight whose steps wind round the turns of its Walking Line (gewendelter Lauf, #611), as in
 * the kernel's `component/stair/flight.rs`, which says how: the risers lie one going apart along
 * the Walking Line, and before and after a turn they fan out so far that every winder keeps
 * {@link LEAST_NARROW_GOING} along the inner side. The flight round the column of a spiral stair is
 * one too; how its risers lie stands in `StairSpiral.ts`. The parity test keeps both the same.
 */

import { PLANE_TOLERANCE } from "./Plane";
import { crossesItself } from "./Polygon";
import { ring, type Line } from "./StairLayout";
import { StairLayoutError } from "./StairLayoutError";
import { columnOf, roundLine, shareAt, type Round, type StairColumn } from "./StairSpiral";
import { roundCoordinate } from "./WallPlan";

type Point = [number, number];

/** The going a winder keeps along the inner side of the stair (metres). */
export const LEAST_NARROW_GOING = 0.1;

/** How far a place on a riser may lie from where it is looked for (metres). */
const NEAR = 1e-6;

/** Lengths up to this are none (metres), as in the kernel's `parts.rs`. */
const NO_LENGTH = 2e-6;

/** A step of a {@link StairFlight}. */
export interface WoundStep {
  /** The number of the riser that leads onto it, from 1 at the Antritt. */
  readonly number: number;
  /** The height of its top above the project zero. */
  readonly elevation: number;
  /** Its tread, a ring counter-clockwise from its lower right corner seen upwards. */
  readonly outline: readonly Point[];
}

/** A line of straight pieces. */
export interface Bent {
  readonly points: readonly Point[];
  /** The direction of each piece, of length 1, also of one without a length. */
  readonly directions: readonly Point[];
  /** The tangent of half the angle of each turn, positive to the left. */
  readonly turns: readonly number[];
  /** How far along the line each point lies. */
  readonly places: readonly number[];
  /** The circle its points lie on round the column of a spiral stair, else `null`. */
  readonly round: Round | null;
}

/** A riser: a point of the Walking Line and the direction across the flight to the left. */
export interface RiserLine {
  readonly point: Point;
  readonly across: Point;
  /** The first and the last piece it can lie on. */
  readonly pieces: readonly [number, number];
  /** The ends of its fan on the Walking Line and its share from the one to the other. */
  readonly fan: { readonly ends: readonly [Point, Point]; readonly share: number } | null;
}

/**
 * A fan of winders: its first and last turn, and how far it reaches beyond them along the inner
 * side and along the Walking Line.
 */
interface Fan {
  readonly turns: readonly [number, number];
  readonly inner: number;
  readonly reach: readonly [number, number];
}

/** The piece of the Walking Line from the point `point` is too short for its winders. */
export function winderRoom(point: number, needed: number): StairLayoutError {
  const atLeast = Math.ceil(needed * 1000) / 1000;
  return new StairLayoutError(
    "winderRoom",
    `placement.walkingLine must be at least ${atLeast} m long after point ${point} for the winders at its turns`,
    atLeast,
  );
}

function windersCross(): StairLayoutError {
  return new StairLayoutError(
    "windersCross",
    "placement.walkingLine turns so sharply that its winders have no room",
  );
}

/** A flight of wound steps from the Antritt to the Austritt. */
export class StairFlight {
  readonly steps: readonly WoundStep[];

  private constructor(
    private readonly line: Bent,
    private readonly edgeDistances: readonly [number, number],
    private readonly risers: readonly RiserLine[],
    /** The going every step keeps at least along either side. */
    least: number,
    elevation: (riser: number) => number,
  ) {
    const [left, right] = edgeDistances;
    const [rights, lefts] = [this.crossed(-right), this.crossed(left)];
    // Where the line winds back beside itself, a riser can miss the place its fan has for it.
    if (rights === null || lefts === null || !rights.keeps(least) || !lefts.keeps(least)) {
      throw windersCross();
    }
    this.steps = Array.from({ length: rights.steps }, (_, step) => ({
      number: step + 1,
      elevation: elevation(step + 1),
      outline: ring([...rights.step(step), ...lefts.step(step).reverse()]),
    }));
    if (
      this.steps.some(({ outline }) =>
        crossesItself(outline.map((point) => ({ point, bulge: 0 }))),
      )
    ) {
      throw windersCross();
    }
  }

  /**
   * The flight of `treads` treads with the going `going` along `line`, whose steps have the
   * heights `elevation` gives by their number.
   */
  static winders(
    line: Line,
    treads: number,
    going: number,
    elevation: (riser: number) => number,
  ): StairFlight {
    if (going <= LEAST_NARROW_GOING + PLANE_TOLERANCE) {
      throw new StairLayoutError(
        "winderGoing",
        `must have a going of more than ${LEAST_NARROW_GOING} m, which its winders keep on their narrow side, but has ${roundCoordinate(going)} m`,
        LEAST_NARROW_GOING,
      );
    }
    const points = [...line.points];
    const last = points.length - 1;
    const before = line.lengths.slice(0, last - 1).reduce((sum, length) => sum + length, 0);
    // With a going of its own the flight ends where its treads end.
    points[last] = add(points[last - 1], line.directions[last - 1], going * treads - before);
    const walking = bent(points, line.directions, line.turns);
    const fans = fansOf(line, walking, going);
    const risers = Array.from({ length: treads + 1 }, (_, riser) =>
      riserLine(walking, line.edgeDistances, fans, going * riser),
    );
    const least = LEAST_NARROW_GOING - NEAR;
    return new StairFlight(walking, line.edgeDistances, risers, least, elevation);
  }

  /** The flight of `treads` treads with the going `going` round the column of a spiral stair. */
  static spiral(
    round: Round,
    edgeDistances: readonly [number, number],
    treads: number,
    going: number,
    elevation: (riser: number) => number,
  ): StairFlight {
    const { line, risers } = roundLine(round, treads, going);
    return new StairFlight(line, edgeDistances, risers, 0, elevation);
  }

  /** Its Walking Line as built, from the first riser over the turns to the last one. */
  get walkingLine(): Point[] {
    return this.edge(0).whole();
  }

  /** The direction upwards at the Austritt, of length 1. */
  get endDirection(): Point {
    const [x, y] = this.risers[this.risers.length - 1].across;
    return [y, 0 - x];
  }

  /** The column in the middle of a spiral stair, `null` of any other one. */
  get column(): StairColumn | null {
    return this.round === null ? null : columnOf(this.round, this.edgeDistances);
  }

  /** The circle of the Walking Line of a spiral stair, `null` of any other one. */
  get round(): Round | null {
    return this.line.round;
  }

  /**
   * Which of the sides `sides`, left and right, can have a stringer: not the one at the column,
   * which carries the steps there.
   */
  withStringer([left, right]: readonly [boolean, boolean]): readonly [boolean, boolean] {
    return this.round === null
      ? [left, right]
      : [left && this.round.sign < 0, right && this.round.sign > 0];
  }

  /** The tangent of half the angle of its sharpest turn. */
  get sharpestTurn(): number {
    return Math.max(...this.line.turns.map(Math.abs));
  }

  /** The line `offset` to the left of its Walking Line, inside its width. */
  edge(offset: number): FlightEdge {
    const edge = this.crossed(offset);
    if (edge === null) {
      throw new Error("every riser crosses the whole flight");
    }
    return edge;
  }

  private crossed(offset: number): FlightEdge | null {
    const line = besideLine(this.line, offset);
    const { round } = this.line;
    if (round !== null) {
      // Every riser points to the centre.
      const share = shareAt(round, offset);
      const places = this.risers.map(
        ({ point, pieces }) => placeBeside(this.line, pieces[0], point) * share,
      );
      return new FlightEdge(line, places);
    }
    const crossings = this.risers.map((riser) => crossing(riser, line, offset));
    return crossings.every((place) => place !== null) ? new FlightEdge(line, crossings) : null;
  }
}

/** A line along the flight beside its Walking Line, e.g. one of its sides. */
export class FlightEdge {
  constructor(
    private readonly line: Bent,
    /** How far along the line each riser crosses it, from the Antritt to the Austritt. */
    private readonly crossings: readonly number[],
  ) {}

  /** The number of steps it runs along. */
  get steps(): number {
    return this.crossings.length - 1;
  }

  /** Whether every step has at least the going `least` along it. */
  keeps(least: number): boolean {
    return this.crossings.slice(1).every((place, riser) => place - this.crossings[riser] >= least);
  }

  /** Where the riser `riser` crosses it, counted from 0 at the Antritt. */
  riser(riser: number): Point {
    return this.point(this.crossings[riser]);
  }

  /** How long it is on the step `step`, counted from 0. */
  going(step: number): number {
    return this.crossings[step + 1] - this.crossings[step];
  }

  /**
   * Its part on the step `step`, as a side of the area of the step: without a corner at which it
   * runs back along itself. There, where two parts of a U-shaped stair touch, the area lies on
   * both sides of it.
   */
  step(step: number): Point[] {
    const points = this.between(this.crossings[step], this.crossings[step + 1]);
    return points.filter((point, index) => {
      if (index === 0 || index === points.length - 1) {
        return true;
      }
      const [arriving, leaving] = [sub(point, points[index - 1]), sub(points[index + 1], point)];
      const lengths = Math.hypot(...arriving) * Math.hypot(...leaving);
      return (
        dot(arriving, leaving) >= 0 || Math.abs(cross(arriving, leaving)) > NEAR * lengths
      );
    });
  }

  /** All of it, from the first riser to the last one. */
  whole(): Point[] {
    return this.between(this.crossings[0], this.crossings[this.steps]);
  }

  /** The place on the step `step` at the share `share` of its length there. */
  place(step: number, share: number): number {
    return this.crossings[step] * (1 - share) + this.crossings[step + 1] * share;
  }

  /** The place `length` before the riser `riser`, at most half of the step there. */
  before(riser: number, length: number): number {
    return this.crossings[riser] - Math.min(length, this.going(Math.max(riser - 1, 0)) / 2);
  }

  /** The point at the place `along`; beyond its ends it goes on straight. */
  point(along: number): Point {
    return rounded(pointAt(this.line, along));
  }

  /** The line from the place `from` to the place `to`. */
  between(from: number, to: number): Point[] {
    const corners: number[] = [];
    this.line.turns.forEach((_, turn) => {
      const corner = this.line.places[turn + 1];
      const last = corners.at(-1);
      if (
        (last === undefined || corner - last > NO_LENGTH) &&
        corner - from > NO_LENGTH &&
        to - corner > NO_LENGTH
      ) {
        corners.push(corner);
      }
    });
    return [from, ...corners, to].map((place) => this.point(place));
  }
}

function bent(
  points: readonly Point[],
  directions: readonly Point[],
  turns: readonly number[],
): Bent {
  const places = [0];
  directions.forEach((direction, piece) => {
    const length = dot(sub(points[piece + 1], points[piece]), direction);
    places.push(places[piece] + Math.max(length, 0));
  });
  return { points, directions, turns, places, round: null };
}

/** The line `offset` to the left of `line`, its corners on the mitres of the turns. */
function besideLine(line: Bent, offset: number): Bent {
  const { points, directions, turns, round } = line;
  if (round !== null) {
    const share = shareAt(round, offset);
    const [x, y] = round.centre;
    return {
      ...line,
      points: points.map((point) => add(round.centre, [point[0] - x, point[1] - y], share)),
      places: line.places.map((place) => place * share),
    };
  }
  const moved = points.map((point, index): Point => {
    const [dx, dy] = directions[Math.min(Math.max(index - 1, 0), directions.length - 1)];
    const turn = turns[index - 1] ?? 0;
    return add(point, [-dy - dx * turn, dx - dy * turn], offset);
  });
  return bent(moved, directions, turns);
}

function pointAt({ points, directions, places }: Bent, along: number): Point {
  let piece = 0;
  while (piece + 1 < directions.length && places[piece + 1] <= along) {
    piece += 1;
  }
  return add(points[piece], directions[piece], along - places[piece]);
}

/** The place on the piece `piece` of `line` beside `point`. */
function placeBeside({ points, directions, places }: Bent, piece: number, point: Point): number {
  return places[piece] + dot(sub(point, points[piece]), directions[piece]);
}

/**
 * Where `riser` crosses `line`, which lies `offset` to the left of the Walking Line: the first
 * time from there; `null` where it does not.
 */
function crossing(riser: RiserLine, line: Bent, offset: number): number | null {
  const { point, across, fan } = riser;
  const [first, last] = riser.pieces;
  if (fan === null) {
    return placeBeside(line, first, point);
  }
  const outer = offset < 0 ? -1 : 1;
  // The places it can cross, each with how far away to the left.
  const found: { place: number; away: number }[] = [];
  for (let piece = first; piece <= last; piece += 1) {
    const direction = line.directions[piece];
    const sine = cross(direction, across);
    if (Math.abs(sine) <= NEAR) {
      continue;
    }
    const toRiser = sub(point, line.points[piece]);
    const along = cross(toRiser, across) / sine;
    const length = line.places[piece + 1] - line.places[piece];
    if (along >= -NEAR && along <= length + NEAR) {
      found.push({
        place: line.places[piece] + Math.min(Math.max(along, 0), length),
        away: cross(toRiser, direction) / sine,
      });
    }
  }
  for (let corner = first + 1; corner <= last; corner += 1) {
    const toCorner = sub(line.points[corner], point);
    if (Math.abs(cross(across, toCorner)) <= NEAR) {
      found.push({ place: line.places[corner], away: dot(toCorner, across) });
    }
  }
  const ahead = found.filter(({ away }) => away * outer >= -NEAR);
  if (ahead.length === 0) {
    return null;
  }
  const nearest = Math.min(...ahead.map(({ away }) => Math.abs(away)));
  // Two flights side by side share their inner side: of two places at the same point the one
  // where the fan divides the line.
  const begin = placeBeside(line, first, fan.ends[0]);
  const end = placeBeside(line, last, fan.ends[1]);
  const expected = begin + (end - begin) * fan.share;
  return ahead
    .filter(({ away }) => Math.abs(away) <= nearest + NEAR)
    .map(({ place }) => place)
    .reduce((best, place) =>
      Math.abs(place - expected) < Math.abs(best - expected) ? place : best,
    );
}

/** How far the stair reaches from the Walking Line to the inner side of the turn `turn`. */
function innerDistance([left, right]: readonly [number, number], turn: number): number {
  return turn > 0 ? left : right;
}

/** The fans of winders of a flight along `walking`, built from `line`, with the going `going`. */
function fansOf(line: Line, walking: Bent, going: number): Fan[] {
  const { edgeDistances, turns } = line;
  const { places } = walking;
  const share = LEAST_NARROW_GOING / (going - LEAST_NARROW_GOING);
  const half = (edgeDistances[0] + edgeDistances[1]) / 2;
  const setback = (turn: number) =>
    innerDistance(edgeDistances, turns[turn]) * Math.abs(turns[turn]);
  const fans: Fan[] = [];
  turns.forEach((turn, index) => {
    let from = index;
    const toInner = innerDistance(edgeDistances, turn);
    // From the inner corner to the end of the fan.
    let inner = Math.max(toInner * share, half - 2 * toInner) * Math.abs(turn);
    for (let before = fans.at(-1); before !== undefined; before = fans.at(-1)) {
      const [last, next] = [before.turns[1], from];
      const length = places[next + 1] - places[last + 1];
      const needed = before.inner + setback(last) + setback(next) + inner;
      if (length >= needed - PLANE_TOLERANCE) {
        break;
      }
      if (turns[last] * turns[next] < 0) {
        throw winderRoom(line.numbers[last + 1], needed);
      }
      inner += before.inner - (length - setback(last) - setback(next)) / 2;
      from = before.turns[0];
      fans.pop();
    }
    fans.push({ turns: [from, index], inner, reach: [inner + setback(from), inner + setback(index)] });
  });
  const lastPiece = walking.directions.length - 1;
  for (const [piece, needed] of [
    [0, fans[0].reach[0]],
    [lastPiece, fans[fans.length - 1].reach[1]],
  ]) {
    const { points, directions } = walking;
    if (dot(sub(points[piece + 1], points[piece]), directions[piece]) < needed - PLANE_TOLERANCE) {
      throw winderRoom(line.numbers[piece], needed);
    }
  }
  return fans;
}

/** The riser at the place `along` of the Walking Line `line`. */
function riserLine(
  line: Bent,
  edgeDistances: readonly [number, number],
  fans: readonly Fan[],
  along: number,
): RiserLine {
  const point = pointAt(line, along);
  for (const { turns, reach } of fans) {
    const [first, last] = turns;
    const begin = line.places[first + 1] - reach[0];
    const end = line.places[last + 1] + reach[1];
    if (along <= begin + NEAR || along >= end - NEAR) {
      continue;
    }
    const pieces: [number, number] = [first, last + 1];
    const share = (along - begin) / (end - begin);
    const ends: [Point, Point] = [pointAt(line, begin), pointAt(line, end)];
    // Through the inner side; where that is the Walking Line itself, through the outer one.
    const to = Math.sign(line.turns[first]);
    const inner = innerDistance(edgeDistances, to);
    const offset = inner > NEAR ? inner * to : -(edgeDistances[0] + edgeDistances[1]) * to;
    const side = besideLine(line, offset);
    const from = placeBeside(side, pieces[0], ends[0]);
    const through = pointAt(side, from + (placeBeside(side, pieces[1], ends[1]) - from) * share);
    const aside = sub(through, point);
    const length = Math.sign(offset) * Math.hypot(...aside);
    return { point, across: [aside[0] / length, aside[1] / length], pieces, fan: { ends, share } };
  }
  let piece = 0;
  while (piece + 1 < line.directions.length && line.places[piece + 1] <= along) {
    piece += 1;
  }
  const [dx, dy] = line.directions[piece];
  return { point, across: [-dy, dx], pieces: [piece, piece], fan: null };
}

function rounded([x, y]: Point): Point {
  return [roundCoordinate(x), roundCoordinate(y)];
}

/** The point `length` times `direction` from `point`. */
function add([x, y]: Point, [dx, dy]: Point, length: number): Point {
  return [x + dx * length, y + dy * length];
}

function sub([ax, ay]: Point, [bx, by]: Point): Point {
  return [ax - bx, ay - by];
}

function dot([ax, ay]: Point, [bx, by]: Point): number {
  return ax * bx + ay * by;
}

function cross([ax, ay]: Point, [bx, by]: Point): number {
  return ax * by - ay * bx;
}
