import type { SceneWall, WallChain } from "../backend/BackendClient";
import { arcAngleThrough, leftAtEnds, type PlanPoint } from "../plan/WallPlan";
import type { ProjectPoint } from "../viewport";
import type { ConnectedPoint } from "./DrawingAid";

/**
 * The Konstruktionsmethoden of the wall tool (Methode), as the palette at the pointer and
 * the infobox field „Methode“ offer them: „Einzeln“ (two clicks, one wall), „Polywand“
 * (point by point, a chain of walls), „Rechteck“ (two opposite corners, four walls),
 * „Gedrehtes Rechteck“ (a side from two points, then its depth, four walls), and the arcs
 * „Bogen: Mitte und Radius“ (centre, start, end), „Bogen: drei Punkte“ (start, a point on
 * the arc, end) and „Bogen: tangential“ (from a wall end on in its direction, then the end),
 * each one arc wall.
 * A new method is one entry of {@link WALL_METHODS} and its rule there.
 */
export type WallMethod =
  | "single"
  | "polywall"
  | "rectangle"
  | "rotatedRectangle"
  | "arcCentre"
  | "arcThreePoints"
  | "arcTangential";

/** One wall a method makes, from one point set to the next. */
export interface PlannedWall {
  readonly start: ConnectedPoint;
  readonly end: ConnectedPoint;
  /**
   * The arc angle of the wall, as `placement.arcAngle` (degrees, positive bulging left, 0
   * straight), for a method that draws arcs; left out, the wall is as the
   * Werkzeug-Voreinstellungen say.
   */
  readonly arcAngle?: number;
}

/** A line of the preview that is no wall, e.g. the radius from the centre of an arc. */
export interface PlannedLine {
  readonly start: PlanPoint;
  readonly end: PlanPoint;
}

/** The walls a method makes from its points, and how they hang together. */
export interface PlannedWalls {
  readonly walls: readonly PlannedWall[];
  readonly chain: WallChain;
  /** Lines the preview shows beside the walls; none if left out. */
  readonly guides?: readonly PlannedLine[];
}

/** What a method sees besides its points. */
export interface WallMethodContext {
  /** The walls of the Storey, e.g. the one a tangential arc goes on from. */
  readonly walls: readonly SceneWall[];
  /**
   * The walls the method made for the pointer as it last moved, since the last point was
   * set; `null` before. An arc round its centre follows the way the pointer went round.
   */
  readonly previous: PlannedWalls | null;
}

/** How a method turns the points set into walls. */
export interface WallMethodRule {
  readonly value: WallMethod;
  /** Its name in the palette and the infobox, e.g. „Polywand“. */
  readonly label: string;
  /**
   * After how many points the walls are made; `null` for a chain without end, which ends
   * with a double click or Enter, or closes on its first point (Polywand).
   */
  readonly points: number | null;
  /**
   * What the hint asks for as the first point, e.g. „Mittelpunkt“ for „Mittelpunkt
   * klicken.“; left out, „Anfangspunkt“.
   */
  readonly first?: string;
  /**
   * What the hint asks for after each point set, from the first one on, e.g. „Tiefe“ for
   * „Tiefe klicken“; left out, „Nächsten Punkt“ and, for the last point, „Endpunkt“.
   */
  readonly steps?: readonly string[];
  /**
   * Why `point` cannot be the first point, as the hint says it, e.g. a tangential arc away
   * from every wall end; `null` if it can. Left out, every point can.
   */
  readonly refusesStart?: (point: ConnectedPoint) => string | null;
  /**
   * The walls through `points` (at least one), e.g. the points set and the pointer for the
   * preview; with `closed` the chain runs back to its first point. Only the outer ends of
   * an open chain keep the connections of their points, so it is connected to existing
   * walls at its start and its end like „Wand anlegen“; inner points and a closed chain
   * are connected only among themselves.
   */
  readonly walls: (
    points: readonly ConnectedPoint[],
    closed: boolean,
    context: WallMethodContext,
  ) => PlannedWalls;
  /**
   * Where the next point lies for a pointer at `point` after `points`, if the method moves it
   * there, connected to nothing, e.g. the depth of a Gedrehtes Rechteck onto the
   * perpendicular to its side: the tracker goes out along it and the live display measures
   * up to there. `null`, or left out, for `point` itself.
   */
  readonly nextPoint?: (
    points: readonly ConnectedPoint[],
    point: ProjectPoint,
  ) => ProjectPoint | null;
}

/** No walls yet. */
const NONE: PlannedWalls = { walls: [], chain: "unchained" };

/** The methods, in the order of the palette and the infobox; the first one is the start. */
export const WALL_METHODS: readonly WallMethodRule[] = [
  {
    value: "single",
    label: "Einzeln",
    points: 2,
    walls: (points) => ({ walls: chained(points.slice(0, 2), false), chain: "unchained" }),
  },
  {
    value: "polywall",
    label: "Polywand",
    points: null,
    walls: (points, closed) => ({
      walls: chained(points, closed),
      chain: closed ? "closed" : "open",
    }),
  },
  {
    value: "rectangle",
    label: "Rechteck",
    points: 2,
    walls: (points) => {
      if (points.length < 2) {
        return { walls: [], chain: "closed" };
      }
      const [{ point: a }, { point: c }] = points;
      const corners = [a, { x: c.x, y: a.y }, c, { x: a.x, y: c.y }].map(
        (point): ConnectedPoint => ({ point, connections: [] }),
      );
      return { walls: chained(corners, true), chain: "closed" };
    },
  },
  {
    value: "rotatedRectangle",
    label: "Gedrehtes Rechteck",
    points: 3,
    steps: ["Endpunkt der Seite", "Tiefe"],
    // A side from the first point to the second, then the depth: the third point counts by
    // its distance from the side only, to its left or to its right. With two points, as for
    // the preview, the side alone.
    walls: (points) => {
      const [first, side, depth] = points;
      if (side === undefined) {
        return { walls: [], chain: "closed" };
      }
      if (depth === undefined) {
        return { walls: chained([first, side], false), chain: "unchained" };
      }
      const offset = depthOffset(first.point, side.point, depth.point);
      const corners = [
        first.point,
        side.point,
        offsetPoint(side.point, offset),
        offsetPoint(first.point, offset),
      ].map((point): ConnectedPoint => ({ point, connections: [] }));
      return { walls: chained(corners, true), chain: "closed" };
    },
    // The depth at right angles to the side, through its end.
    nextPoint: (points, point) => {
      const [first, side] = points;
      return points.length === 2 && side !== undefined
        ? offsetPoint(side.point, depthOffset(first.point, side.point, point))
        : null;
    },
  },
  {
    value: "arcCentre",
    label: "Bogen: Mitte und Radius",
    points: 3,
    first: "Mittelpunkt",
    steps: ["Anfangspunkt", "Endpunkt"],
    walls: ([centre, start, toward], _closed, { previous }) => {
      if (centre === undefined || start === undefined) {
        return NONE;
      }
      if (toward === undefined) {
        return { ...NONE, guides: [{ start: centre.point, end: start.point }] };
      }
      const wall = arcRound(centre.point, start, toward, previous?.walls[0]?.arcAngle ?? null);
      return {
        walls: [wall],
        chain: "unchained",
        guides: [
          { start: centre.point, end: start.point },
          { start: centre.point, end: wall.end.point },
        ],
      };
    },
  },
  {
    value: "arcThreePoints",
    label: "Bogen: drei Punkte",
    points: 3,
    steps: ["Punkt auf dem Bogen", "Endpunkt"],
    // The arc from the start through the second point to the end; a second point on the
    // line through the ends makes a straight wall.
    walls: ([start, through, end]) => {
      if (start === undefined || through === undefined) {
        return NONE;
      }
      if (end === undefined) {
        return { ...NONE, guides: [{ start: start.point, end: through.point }] };
      }
      const arcAngle = arcAngleThrough(
        [
          [start.point.x, start.point.y],
          [end.point.x, end.point.y],
        ],
        [through.point.x, through.point.y],
      );
      return Math.abs(arcAngle) < 360
        ? { walls: [{ start, end, arcAngle }], chain: "unchained" }
        : NONE;
    },
  },
  {
    value: "arcTangential",
    label: "Bogen: tangential",
    points: 2,
    first: "Anfangspunkt an einem Wandende",
    refusesStart: (point) =>
      point.connections.length === 0 ? "Tangentialer Bogen beginnt an einem Wandende" : null,
    walls: ([start, end], _closed, { walls }) => {
      const onward = start === undefined ? null : onwardFrom(start, walls);
      if (start === undefined || end === undefined || onward === null) {
        return NONE;
      }
      const chord = { x: end.point.x - start.point.x, y: end.point.y - start.point.y };
      // The chord turns from the direction of the wall by half the arc angle, bending the
      // other way: an end to the left makes an arc bulging right.
      const turn = Math.atan2(
        onward.x * chord.y - onward.y * chord.x,
        onward.x * chord.x + onward.y * chord.y,
      );
      const arcAngle = (-2 * turn * 180) / Math.PI + 0;
      // Straight back, behind the wall end, no arc runs.
      if (!(Math.abs(arcAngle) < 360)) {
        return NONE;
      }
      return { walls: [{ start, end, arcAngle }], chain: "unchained" };
    },
  },
];

/** The rule of `method`. */
export function wallMethod(method: WallMethod): WallMethodRule {
  return WALL_METHODS.find((rule) => rule.value === method) ?? WALL_METHODS[0];
}

/**
 * The walls from each of `points` to the next one, with `closed` from the last one back to
 * the first one as well; only the start of the first and the end of the last wall of an
 * open chain keep their connections.
 */
function chained(points: readonly ConnectedPoint[], closed: boolean): PlannedWall[] {
  const ends = closed ? [...points, points[0]] : points;
  const last = ends.length - 2;
  return ends.slice(1).map((end, index) => ({
    start: index === 0 && !closed ? ends[0] : unconnected(ends[index]),
    end: index === last && !closed ? end : unconnected(end),
  }));
}

/** `point` connected to nothing. */
function unconnected(point: ConnectedPoint): ConnectedPoint {
  return { point: point.point, connections: [] };
}

/**
 * The offset from the side `start` → `end` to the opposite side of a Gedrehtes Rechteck
 * through `depth`: at right angles to the side, as far as `depth` lies from the line through
 * it; none for a side without length.
 */
function depthOffset(start: ProjectPoint, end: ProjectPoint, depth: ProjectPoint): ProjectPoint {
  const length = Math.hypot(end.x - start.x, end.y - start.y);
  if (length === 0) {
    return { x: 0, y: 0 };
  }
  // The unit normal to the left of the side, and how far `depth` lies along it.
  const normal = { x: -(end.y - start.y) / length, y: (end.x - start.x) / length };
  const distance = (depth.x - end.x) * normal.x + (depth.y - end.y) * normal.y;
  return { x: normal.x * distance, y: normal.y * distance };
}

/** `point` moved by `offset`, rounded to 1e-9 m like the kernel, without −0. */
function offsetPoint(point: ProjectPoint, offset: ProjectPoint): ProjectPoint {
  const round = (metres: number) => Math.round(metres * 1e9) / 1e9 + 0;
  return { x: round(point.x + offset.x), y: round(point.y + offset.y) };
}

/**
 * The arc wall from `start` round `centre` to the direction of `toward`, at the distance of
 * `start` (the radius). It turns the way the pointer went round: of the turns to that
 * direction, the one nearest to `previous`, the arc angle the pointer had before (none: the
 * shorter way), less than a full circle. The end lies on the circle, rounded to 1e-9 m like
 * the kernel, and keeps the connections of `toward` only if that lies on the circle itself.
 */
function arcRound(
  centre: PlanPoint,
  start: ConnectedPoint,
  toward: ConnectedPoint,
  previous: number | null,
): PlannedWall {
  const radius = Math.hypot(start.point.x - centre.x, start.point.y - centre.y);
  const from = Math.atan2(start.point.y - centre.y, start.point.x - centre.x);
  const to = Math.atan2(toward.point.y - centre.y, toward.point.x - centre.x);
  const full = 2 * Math.PI;
  // Counter-clockwise from the start, in (−π, π].
  let sweep = to - from;
  sweep -= full * Math.ceil((sweep - Math.PI) / full);
  if (previous !== null) {
    // The arc angle bulges left for a clockwise turn: its sign is that of the turn reversed.
    const before = (-previous * Math.PI) / 180;
    sweep += full * Math.round((before - sweep) / full);
  }
  while (Math.abs(sweep) >= full) {
    sweep -= Math.sign(sweep) * full;
  }
  const onCircle =
    Math.abs(Math.hypot(toward.point.x - centre.x, toward.point.y - centre.y) - radius) <= 1e-9;
  const end: ConnectedPoint = onCircle
    ? toward
    : {
        point: {
          x: nanometres(centre.x + radius * Math.cos(from + sweep)),
          y: nanometres(centre.y + radius * Math.sin(from + sweep)),
        },
        connections: [],
      };
  return { start, end, arcAngle: (-sweep * 180) / Math.PI + 0 };
}

/** `metres` rounded to 1e-9 m, like the kernel; without −0. */
function nanometres(metres: number): number {
  return Math.round(metres * 1e9) / 1e9 + 0;
}

/**
 * The direction, a unit vector, in which a wall going on from the wall end at `point` (the
 * first of its connections, the end snapped to) continues that wall: along its reference
 * line out of that end, on an arc along the tangent there. `null` if `point` is at no wall
 * end of `walls`.
 */
function onwardFrom(point: ConnectedPoint, walls: readonly SceneWall[]): PlanPoint | null {
  const [snapped] = point.connections;
  const wall = walls.find((candidate) => candidate.entityId === snapped?.wallId);
  if (snapped === undefined || wall === undefined) {
    return null;
  }
  const [atStart, atEnd] = leftAtEnds(wall);
  // Along the line from start to end, the left turned back a quarter.
  const left = snapped.end === "end" ? atEnd : atStart;
  const along = { x: left.y, y: -left.x };
  return snapped.end === "end" ? along : { x: -along.x, y: -along.y };
}
