import type { WallChain } from "../backend/BackendClient";
import type { ConnectedPoint } from "./DrawingAid";

/**
 * The Konstruktionsmethoden of the wall tool (Methode), as the palette at the pointer and
 * the infobox field „Methode“ offer them: „Einzeln“ (two clicks, one wall), „Polywand“
 * (point by point, a chain of walls) and „Rechteck“ (two opposite corners, four walls).
 * A new method is one entry of {@link WALL_METHODS} and its rule there.
 */
export type WallMethod = "single" | "polywall" | "rectangle";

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
