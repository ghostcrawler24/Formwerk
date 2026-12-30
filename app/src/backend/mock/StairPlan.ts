/*
 * What the floor plan draws of a stair in the mock (#609), as the core does it from its layout
 * (`crates/application-orchestrator/src/scene/stair_plan.rs`, #606): its sides and risers, the
 * break line (Bruchlinie) where it reaches the cut plane, the Walking Line with its dot and its
 * arrow, the axis of its handrail (#608) and the numbers of its steps. The stair is a band of straight pieces from the Antritt to
 * the Austritt, one per run and one per piece of the Walking Line on a landing; its height grows
 * evenly from riser to riser, so there is one place where it reaches the cut plane. A stair with
 * winders or round a column (#611) has the lines of its flight instead, its break line lies on the step that reaches
 * the cut plane.
 */

import { arrowHead } from "../../plan/SlopeArrow";
import type { FlightEdge, StairFlight } from "../../plan/StairFlight";
import type { StairLayout } from "../../plan/StairLayout";

type Point = [number, number];
type Polyline = Point[];

/** Two points closer than this (metres) are one, two heights are the same. */
const SAME = 1e-9;

/** How far the break line reaches along the stair before and beyond its place (metres). */
const BREAK_REACH = 0.1;

/** The break line from the right side (0) to the left one (1), along the stair in {@link BREAK_REACH}. */
const BREAK_CORNERS: readonly Point[] = [
  [0, -1],
  [0.42, -0.16],
  [0.46, 1],
  [0.54, -1],
  [0.58, 0.16],
  [1, 1],
];

/** Radius of the dot at the Antritt (metres) and the corners it is drawn with. */
const DOT_RADIUS = 0.05;
const DOT_CORNERS = 16;

/** The largest height of the numbers (metres), and of a digit the width and the gap for a height of 1. */
const NUMBER_HEIGHT = 0.2;
const DIGIT_WIDTH = 0.6;
const DIGIT_GAP = 0.25;

/** The digits 0 to 9, each drawn in one stroke, {@link DIGIT_WIDTH} wide and 1 high. */
const DIGITS: readonly (readonly Point[])[] = [
  [[0, 0.2], [0, 0.8], [0.15, 1], [0.45, 1], [0.6, 0.8], [0.6, 0.2], [0.45, 0], [0.15, 0], [0, 0.2]],
  [[0.1, 0.8], [0.35, 1], [0.35, 0]],
  [[0, 0.8], [0.15, 1], [0.45, 1], [0.6, 0.8], [0.6, 0.6], [0, 0], [0.6, 0]],
  [[0, 1], [0.6, 1], [0.3, 0.6], [0.45, 0.6], [0.6, 0.45], [0.6, 0.15], [0.45, 0], [0.15, 0], [0, 0.15]],
  [[0.45, 0], [0.45, 1], [0, 0.3], [0.6, 0.3]],
  [[0.6, 1], [0.05, 1], [0, 0.55], [0.4, 0.6], [0.6, 0.45], [0.6, 0.15], [0.45, 0], [0.15, 0], [0, 0.1]],
  [[0.5, 1], [0.2, 0.8], [0, 0.4], [0, 0.15], [0.15, 0], [0.45, 0], [0.6, 0.15], [0.6, 0.4], [0.45, 0.55], [0.15, 0.55], [0, 0.4]],
  [[0, 1], [0.6, 1], [0.2, 0]],
  [[0.15, 0.55], [0, 0.7], [0, 0.85], [0.15, 1], [0.45, 1], [0.6, 0.85], [0.6, 0.7], [0.45, 0.55], [0.15, 0.55], [0, 0.4], [0, 0.15], [0.15, 0], [0.45, 0], [0.6, 0.15], [0.6, 0.4], [0.45, 0.55]],
  [[0.1, 0], [0.4, 0.2], [0.6, 0.6], [0.6, 0.85], [0.45, 1], [0.15, 1], [0, 0.85], [0, 0.6], [0.15, 0.45], [0.45, 0.45], [0.6, 0.6]],
];

/** The lines of a stair in the floor plan, each a polyline. */
export interface MockStairPlan {
  /** Sides, risers and handrail up to the break line. */
  readonly visible: Polyline[];
  /** The Walking Line up to the break line and the head of its arrow at the Austritt. */
  readonly walkingLine: Polyline[];
  /** Sides, risers, handrail and Walking Line beyond the break line. */
  readonly hidden: Polyline[];
  /** The break line; `null` of a stair the cut plane does not cut. */
  readonly breakLine: Polyline | null;
  /** The dot at the Antritt, a closed polygon without its first corner again. */
  readonly dot: Polyline;
  /** The digits of the numbers of the steps and landings; none without `numbers`. */
  readonly numbers: Polyline[];
}

/**
 * The lines of the stair `layout`, `width` wide, with the cut plane at the height `cutZ`; the axis
 * of each rail of its handrail lies one of `handrails` to the left of the Walking Line.
 */
export function stairPlan(
  layout: StairLayout,
  {
    width,
    numbers,
    handrails,
    cutZ,
  }: { width: number; numbers: boolean; handrails: readonly number[]; cutZ: number },
): MockStairPlan {
  if (layout.flight !== null) {
    return flightPlan(layout, layout.flight, { width, numbers, handrails, cutZ });
  }
  const band = bandOf(layout);
  const [left, right] = layout.edgeDistances;
  // Where the Walking Line lies across the band.
  const middle = right / (left + right);
  const cut = cutOf(band, layout, cutZ);
  const visible: Polyline[] = [];
  const hidden: Polyline[] = [];
  const walkingLine: Polyline[] = [];
  for (const across of [0, 1]) {
    split(band, cut, along(band, across), visible, hidden);
  }
  for (const riser of band.risers) {
    split(band, cut, [riser], visible, hidden);
  }
  for (const axis of handrails) {
    split(band, cut, along(band, (right + axis) / (left + right)), visible, hidden);
  }
  split(band, cut, along(band, middle), walkingLine, hidden);
  const [first, last] = [band.pieces[0], band.pieces[band.pieces.length - 1]];
  walkingLine.push(arrowHead(pointOn(last, 1, middle), layout.runs[layout.runs.length - 1].direction));
  const antritt = pointOn(first, 0, middle);
  return {
    visible,
    walkingLine,
    hidden,
    breakLine:
      cut === "above" || cut === "below"
        ? null
        : cut.line.map((corner) => placed(band.pieces[cut.piece], corner)),
    dot: dotAt(antritt),
    numbers: numbers ? digitsOf(band, layout, width, middle) : [],
  };
}

/** The lines of the stair `layout` with the wound flight `flight`. */
function flightPlan(
  layout: StairLayout,
  flight: StairFlight,
  {
    width,
    numbers,
    handrails,
    cutZ,
  }: { width: number; numbers: boolean; handrails: readonly number[]; cutZ: number },
): MockStairPlan {
  const [left, right] = layout.edgeDistances;
  const { steps } = flight;
  const isAbove = layout.top <= cutZ + SAME;
  const isBelow = !isAbove && layout.base >= cutZ - SAME;
  // The step on which it reaches the cut plane, and how far along it.
  const below = steps.filter(({ elevation }) => elevation <= cutZ + SAME).length;
  const step = Math.max(below - 1, 0);
  const from = steps[step].elevation;
  const to = steps[below]?.elevation ?? layout.top;
  const share = below === 0 ? 0 : Math.min(Math.max((cutZ - from) / (to - from), 0), 1);
  // Where the break line crosses the line `edge` at `offset`.
  const breakAt = (edge: FlightEdge, offset: number): number => {
    if (isAbove) {
      return edge.place(steps.length - 1, 1);
    }
    if (isBelow) {
      return edge.place(0, 0);
    }
    const place =
      edge.place(step, share) + BREAK_REACH * breakReach((offset + right) / (left + right));
    return Math.min(Math.max(place, edge.place(step, 0)), edge.place(step, 1));
  };
  const visible: Polyline[] = [];
  const hidden: Polyline[] = [];
  const walkingLine: Polyline[] = [];
  const splitAt = (offset: number, before: Polyline[]) => {
    const edge = flight.edge(offset);
    const [begin, at, end] = [
      edge.place(0, 0),
      breakAt(edge, offset),
      edge.place(steps.length - 1, 1),
    ];
    if (at - begin > SAME) {
      before.push(edge.between(begin, at));
    }
    if (end - at > SAME) {
      hidden.push(edge.between(at, end));
    }
  };
  for (const offset of [-right, left, ...handrails]) {
    splitAt(offset, visible);
  }
  const sides = [flight.edge(-right), flight.edge(left)];
  for (let riser = 0; riser <= steps.length; riser += 1) {
    const isVisible = isAbove || (!isBelow && riser <= step);
    (isVisible ? visible : hidden).push(sides.map((side) => side.riser(riser)));
  }
  // The column of a spiral stair stands from the base to the top.
  const { column } = flight;
  if (column !== null) {
    (isBelow ? hidden : visible).push([...column.outline, column.outline[0]]);
  }
  splitAt(0, walkingLine);
  const line = flight.walkingLine;
  walkingLine.push(arrowHead(line[line.length - 1], flight.endDirection));
  // With a corner at every line it crosses, so that it ends there where it is drawn.
  const offsets = [
    ...BREAK_CORNERS.map(([across]) => across * (left + right) - right),
    ...handrails,
    0,
  ]
    .sort((a, b) => a - b)
    .filter((offset, index, all) => index === 0 || offset - all[index - 1] > SAME);
  return {
    visible,
    walkingLine,
    hidden,
    breakLine:
      isAbove || isBelow
        ? null
        : offsets.map((offset) => {
            const edge = flight.edge(offset);
            return edge.point(breakAt(edge, offset));
          }),
    dot: dotAt(line[0]),
    numbers: numbers ? flightDigits(layout, flight, width) : [],
  };
}

/** How far the break line lies at `across` from its place, in {@link BREAK_REACH}. */
function breakReach(across: number): number {
  const corner = BREAK_CORNERS.findIndex(([to], index) => index > 0 && across <= to);
  if (corner < 0) {
    return 1;
  }
  const [[from, before], [to, after]] = [BREAK_CORNERS[corner - 1], BREAK_CORNERS[corner]];
  return before + ((after - before) * (across - from)) / (to - from);
}

/** The dot round the Antritt `antritt`. */
function dotAt([x, y]: Point): Polyline {
  return Array.from({ length: DOT_CORNERS }, (_, corner): Point => {
    const angle = (2 * Math.PI * corner) / DOT_CORNERS;
    return [x + DOT_RADIUS * Math.cos(angle), y + DOT_RADIUS * Math.sin(angle)];
  });
}

/** The digits of the numbers of the steps of `flight` (see {@link digitsOf}). */
function flightDigits(layout: StairLayout, flight: StairFlight, width: number): Polyline[] {
  const [left, right] = layout.edgeDistances;
  const [across, room] = besideWalkingLine(width, right / (left + right));
  const edge = flight.edge(across * (left + right) - right);
  const goings = flight.steps.map((_, step) => edge.going(step));
  const height = numberHeight(Math.min(layout.going, ...goings), room, flight.steps.length);
  return flight.steps.flatMap(({ number }, step) =>
    digitLines(number, edge.point(edge.place(step, 0.5)), height),
  );
}

/** A straight piece of the stair in plan: its right and its left side, seen upwards. */
interface Piece {
  readonly right: readonly [Point, Point];
  readonly left: readonly [Point, Point];
}

/** The number of a piece and the two ends of a line on it. */
type OnPiece = readonly [number, readonly [Point, Point]];

/** A step or a landing: where it lies, each piece with the part of it from 0 to 1. */
interface Level {
  readonly number: number;
  readonly elevation: number;
  readonly parts: readonly (readonly [number, readonly [number, number]])[];
}

/** The stair as a band of pieces from the Antritt to the Austritt. */
interface Band {
  readonly pieces: readonly Piece[];
  /** Steps and landings from the bottom to the top. */
  readonly levels: readonly Level[];
  /** The edge at the beginning of each level and at the Austritt. */
  readonly risers: readonly OnPiece[];
}

/** Where the cut plane lies: above or below the whole stair, or on a piece at the break line. */
type Cut = "above" | "below" | { readonly piece: number; readonly line: readonly Point[] };

function bandOf(layout: StairLayout): Band {
  const pieces: Piece[] = [];
  const levels: Level[] = [];
  const risers: OnPiece[] = [];
  layout.runs.forEach(({ steps }, index) => {
    if (steps.length > 0) {
      const piece = pieces.length;
      const [lowerRight, , , lowerLeft] = steps[0].outline;
      const [, upperRight, upperLeft] = steps[steps.length - 1].outline;
      pieces.push({ right: [lowerRight, upperRight], left: [lowerLeft, upperLeft] });
      steps.forEach(({ number, elevation, outline }, at) => {
        risers.push([piece, [outline[0], outline[3]]]);
        const part = [at / steps.length, (at + 1) / steps.length] as const;
        levels.push({ number, elevation, parts: [[piece, part]] });
      });
    }
    const landing = layout.landings[index];
    if (landing !== undefined) {
      const from = pieces.length;
      const [right, left] = landing.sides;
      for (let corner = 0; corner + 1 < right.length; corner += 1) {
        pieces.push({
          right: [right[corner], right[corner + 1]],
          left: [left[corner], left[corner + 1]],
        });
      }
      risers.push([from, [right[0], left[0]]]);
      levels.push({
        number: landing.number,
        elevation: landing.elevation,
        parts: pieces.slice(from).map((_, piece) => [from + piece, [0, 1]]),
      });
    }
  });
  const last = pieces[pieces.length - 1];
  risers.push([pieces.length - 1, [last.right[1], last.left[1]]]);
  return { pieces, levels, risers };
}

/** The line `across` the band from 0 to 1, from the Antritt to the Austritt. */
function along({ pieces }: Band, across: number): OnPiece[] {
  return pieces.map((piece, index) => [
    index,
    [pointOn(piece, 0, across), pointOn(piece, 1, across)],
  ]);
}

/**
 * Where the stair reaches the cut plane at the height `cutZ`: on the last level not above it, as
 * far along as the plane lies between this level and the next one.
 */
function cutOf({ pieces, levels }: Band, { base, top }: StairLayout, cutZ: number): Cut {
  if (top <= cutZ + SAME) {
    return "above";
  }
  if (base >= cutZ - SAME) {
    return "below";
  }
  const at = (piece: number, place: number): Cut => ({
    piece,
    line: breakLine(pieces[piece], place),
  });
  const below = levels.filter(({ elevation }) => elevation <= cutZ + SAME).length;
  if (below === 0) {
    // Before the first step: at the Antritt.
    return at(0, 0);
  }
  const level = levels[below - 1];
  const next = levels[below]?.elevation ?? top;
  const share = Math.min(Math.max((cutZ - level.elevation) / (next - level.elevation), 0), 1);
  const lengths = level.parts.map(([piece, [from, to]]) => lengthOf(pieces[piece]) * (to - from));
  let way = share * lengths.reduce((sum, length) => sum + length, 0);
  for (const [index, [piece, [from, to]]] of level.parts.entries()) {
    if (way <= lengths[index]) {
      return at(piece, from + ((to - from) * way) / lengths[index]);
    }
    way -= lengths[index];
  }
  const [piece, [, to]] = level.parts[level.parts.length - 1];
  return at(piece, to);
}

/**
 * The digits of the number of each level, upright in the plan and all of one height, in the middle
 * of the level beside the Walking Line, which lies at `middle` across the band.
 */
function digitsOf(
  { pieces, levels }: Band,
  { going }: StairLayout,
  width: number,
  middle: number,
): Polyline[] {
  const [across, room] = besideWalkingLine(width, middle);
  const height = numberHeight(going, room, levels[levels.length - 1]?.number ?? 1);
  return levels.flatMap(({ number, parts }) => {
    const [piece, [from, to]] = parts[0];
    return digitLines(number, pointOn(pieces[piece], (from + to) / 2, across), height);
  });
}

/**
 * Where the numbers of a stair `width` wide lie across it, and how much room they have there; its
 * Walking Line lies at `middle`. Beside a line in the middle that is the right half.
 */
function besideWalkingLine(width: number, middle: number): readonly [number, number] {
  const onAnEdge = middle <= SAME || middle >= 1 - SAME;
  return onAnEdge ? [0.5, width] : [middle / 2, middle * width];
}

/** The width of a number of `digits` digits, for a height of 1. */
function widthOf(digits: number): number {
  return digits * DIGIT_WIDTH + (digits - 1) * DIGIT_GAP;
}

/** The height of the numbers up to `longest` on steps with a going of `going` and `room` across. */
function numberHeight(going: number, room: number, longest: number): number {
  return Math.min(
    NUMBER_HEIGHT,
    0.7 * going,
    (0.7 * Math.min(going, room)) / widthOf(String(longest).length),
  );
}

/** The digits of `number`, `height` high, with their middle at `centre`. */
function digitLines(number: number, centre: Point, height: number): Polyline[] {
  const digits = [...String(number)];
  const start = centre[0] - (widthOf(digits.length) * height) / 2;
  return digits.map((digit, place) => {
    const left = start + place * (DIGIT_WIDTH + DIGIT_GAP) * height;
    return DIGITS[Number(digit)].map(
      ([x, y]): Point => [left + x * height, centre[1] + (y - 0.5) * height],
    );
  });
}

/**
 * Splits the connected line `line` at the break line of `cut`, its polylines before it into
 * `visible`, those beyond it into `hidden`.
 */
function split(
  band: Band,
  cut: Cut,
  line: readonly OnPiece[],
  visible: Polyline[],
  hidden: Polyline[],
): void {
  const parts: { readonly isHidden: boolean; readonly points: Polyline }[] = [];
  for (const [piece, ends] of line) {
    for (const [isHidden, [from, to]] of sidesOf(band, cut, piece, ends)) {
      if (distance(from, to) <= SAME) {
        continue;
      }
      const last = parts.at(-1);
      if (last !== undefined && last.isHidden === isHidden) {
        last.points.push(to);
      } else {
        parts.push({ isHidden, points: [from, to] });
      }
    }
  }
  for (const { isHidden, points } of parts) {
    (isHidden ? hidden : visible).push(points);
  }
}

/** The parts of the line between `ends` on the piece `piece`, each with whether it is hidden. */
function sidesOf(
  { pieces }: Band,
  cut: Cut,
  piece: number,
  ends: readonly [Point, Point],
): (readonly [boolean, readonly [Point, Point]])[] {
  if (cut === "above" || cut === "below") {
    return [[cut === "below", ends]];
  }
  if (piece !== cut.piece) {
    return [[piece > cut.piece, ends]];
  }
  const corners = cut.line;
  const places = ends.map((end) => placeOf(pieces[piece], end));
  const place = (share: number) => between(places[0], places[1], share);
  // How far beyond the line through two corners of the break line a place lies.
  const beyond = (section: number, [across, at]: Point) => {
    const [a, b] = [corners[section], corners[section + 1]];
    return at - a[1] - ((b[1] - a[1]) * (across - a[0])) / (b[0] - a[0]);
  };
  const shares = [0, 1];
  for (let section = 0; section + 1 < corners.length; section += 1) {
    const [from, to] = places.map((end) => beyond(section, end));
    const share = from / (from - to);
    if (share > SAME && share < 1 - SAME) {
      const [across] = place(share);
      if (across >= corners[section][0] - SAME && across <= corners[section + 1][0] + SAME) {
        shares.push(share);
      }
    }
  }
  shares.sort((a, b) => a - b);
  return shares.slice(1).flatMap((to, index) => {
    const from = shares[index];
    if (to - from <= SAME) {
      return [];
    }
    const middle = place((from + to) / 2);
    const found = corners.slice(1).findIndex(([across]) => middle[0] <= across);
    const section = found < 0 ? corners.length - 2 : found;
    return [
      [
        beyond(section, middle) > SAME,
        [between(ends[0], ends[1], from), between(ends[0], ends[1], to)],
      ] as const,
    ];
  });
}

/** The point `share` along `piece` from 0 to 1 and `across` it from the right side to the left. */
function pointOn({ right, left }: Piece, share: number, across: number): Point {
  return between(between(right[0], right[1], share), between(left[0], left[1], share), across);
}

/** The direction of `piece` upwards, of length 1. */
function directionOf({ right, left }: Piece): Point {
  const x = right[1][0] - right[0][0] + left[1][0] - left[0][0];
  const y = right[1][1] - right[0][1] + left[1][1] - left[0][1];
  const length = Math.hypot(x, y);
  return [x / length, y / length];
}

function lengthOf({ right, left }: Piece): number {
  return (distance(...right) + distance(...left)) / 2;
}

function widthOfPiece(piece: Piece): number {
  const [dx, dy] = directionOf(piece);
  const [right, left] = [piece.right[0], piece.left[0]];
  return (left[1] - right[1]) * dx - (left[0] - right[0]) * dy;
}

/** `point` as its place across `piece` from 0 to 1 and its distance along it (metres). */
function placeOf(piece: Piece, [x, y]: Point): Point {
  const [dx, dy] = directionOf(piece);
  const [fromX, fromY] = [x - piece.right[0][0], y - piece.right[0][1]];
  return [(fromY * dx - fromX * dy) / widthOfPiece(piece), fromX * dx + fromY * dy];
}

/** The point at a place of `piece` (see {@link placeOf}). */
function placed(piece: Piece, [across, at]: Point): Point {
  const [dx, dy] = directionOf(piece);
  const beside = across * widthOfPiece(piece);
  const [x, y] = piece.right[0];
  return [x + at * dx - beside * dy, y + at * dy + beside * dx];
}

/** The break line whose middle lies `share` along `piece`, as places; no corner leaves the piece. */
function breakLine(piece: Piece, share: number): Point[] {
  return BREAK_CORNERS.map(([across, reach]): Point => {
    const [from, middle, to] = [0, share, 1].map(
      (end) => placeOf(piece, pointOn(piece, end, across))[1],
    );
    return [across, Math.min(Math.max(middle + reach * BREAK_REACH, from), to)];
  });
}

function distance(a: Point, b: Point): number {
  return Math.hypot(b[0] - a[0], b[1] - a[1]);
}

/** The point from `a` (0) to `b` (1) at `share`, exact at both ends. */
function between(a: Point, b: Point, share: number): Point {
  return [a[0] * (1 - share) + b[0] * share, a[1] * (1 - share) + b[1] * share];
}
