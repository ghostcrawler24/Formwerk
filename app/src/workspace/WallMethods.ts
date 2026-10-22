import type { WallChain } from "../backend/BackendClient";
import type { ProjectPoint } from "../viewport";
import type { ConnectedPoint } from "./DrawingAid";

/**
 * The Konstruktionsmethoden of the wall tool (Methode), as the palette at the pointer and
 * the infobox field „Methode“ offer them: „Einzeln“ (two clicks, one wall), „Polywand“
 * (point by point, a chain of walls), „Rechteck“ (two opposite corners, four walls) and
 * „Gedrehtes Rechteck“ (a side from two points, then its depth, four walls).
 * A new method is one entry of {@link WALL_METHODS} and its rule there.
 */
export type WallMethod = "single" | "polywall" | "rectangle" | "rotatedRectangle";

/** One wall a method makes, from one point set to the next. */
export interface PlannedWall {
  readonly start: ConnectedPoint;
  readonly end: ConnectedPoint;
}

/** The walls a method makes from its points, and how they hang together. */
export interface PlannedWalls {
  readonly walls: readonly PlannedWall[];
  readonly chain: WallChain;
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
   * The walls through `points` (at least one), e.g. the points set and the pointer for the
   * preview; with `closed` the chain runs back to its first point. Only the outer ends of
   * an open chain keep the connections of their points, so it is connected to existing
   * walls at its start and its end like „Wand anlegen“; inner points and a closed chain
   * are connected only among themselves.
   */
  readonly walls: (points: readonly ConnectedPoint[], closed: boolean) => PlannedWalls;
  /**
   * What the hint asks for after each point set, from the first one on, e.g. „Tiefe“ for
   * „Tiefe klicken“; left out, „Nächsten Punkt“ and, for the last point, „Endpunkt“.
   */
  readonly steps?: readonly string[];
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
