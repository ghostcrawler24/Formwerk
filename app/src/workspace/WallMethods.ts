import type { SceneWall, WallChain } from "../backend/BackendClient";
import { PLANE_TOLERANCE, distance } from "../plan/Plane";
import { arcAngleThrough, leftAtEnds, roundCoordinate, type PlanPoint } from "../plan/WallPlan";
import { sessionSetting } from "./SessionSettings";
import type { KeyCombination } from "../shortcuts/useShortcuts";
import type { ProjectPoint } from "../viewport";
import type { ConnectedPoint } from "./DrawingAid";
import type { ActionIcon } from "../layout/contract";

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

/** The Konstruktionsmethode of the wall tool, for every tab and the session; not stored. */
export const WALL_METHOD = sessionSetting<WallMethod>("single");

/** One wall a method makes, from one point set to the next. */
export interface PlannedWall {
  readonly start: ConnectedPoint;
  readonly end: ConnectedPoint;
  /**
   * The arc angle of the wall, as `placement.arcAngle` (degrees, positive bulging left, 0
   * straight), for a method that draws arcs; left out, the wall is straight, whatever arc
   * angle the Werkzeug-Voreinstellungen hold (#329).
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
  /**
   * Whether the last piece of a chain is not complete yet, e.g. an arc of a Polywand up to
   * its point on the arc (#203): the walls end before the pointer, and the live display
   * measures no arc. Left out, `false`.
   */
  readonly pending?: boolean;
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
  /**
   * For a chain (Polywand), the Segmentart each of its points was set with, in their order,
   * the one of the first point left out of account, and for a closed chain one more for the
   * piece back to the first point (see {@link WALL_SEGMENTS}); a point without one is set
   * with „Gerade“.
   */
  readonly segments?: readonly WallSegment[];
}

/** How a method turns the points set into walls. */
export interface WallMethodRule {
  readonly value: WallMethod;
  /** Its name in the palette and the infobox, e.g. „Polywand“. */
  readonly label: string;
  /** Its symbol in the infobox (#273); the arcs share the one of their Segmentart. */
  readonly icon: ActionIcon;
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
   * perpendicular to its side, or the end of an arc of a Polywand round its centre onto its
   * circle: the tracker goes out along it and the live display measures up to there. `null`,
   * or left out, for `point` itself.
   */
  readonly nextPoint?: (
    points: readonly ConnectedPoint[],
    point: ProjectPoint,
    context: WallMethodContext,
  ) => ProjectPoint | null;
}

/** No walls yet. */
const NONE: PlannedWalls = { walls: [], chain: "unchained" };

type ArcSegment = "arcTangential" | "arcThreePoints" | "arcCentre";

/** The symbols of the arcs, one table for the arc methods and the Segmentarten of the same name. */
const ARC_ICONS: Readonly<Record<ArcSegment, ActionIcon>> = {
  arcTangential: "arc-tangential",
  arcThreePoints: "arc-three-points",
  arcCentre: "arc-centre-radius",
};

/** The methods, in the order of the palette and the infobox; the first one is the start. */
export const WALL_METHODS: readonly WallMethodRule[] = [
  {
    value: "single",
    label: "Einzeln",
    icon: "single-wall",
    points: 2,
    walls: (points) => ({ walls: chained(points.slice(0, 2), false), chain: "unchained" }),
  },
  {
    value: "polywall",
    label: "Polywand",
    icon: "polywall",
    points: null,
    // Each piece by its Segmentart (see {@link WALL_SEGMENTS}).
    walls: (points, closed, context) => {
      const { walls, guides, pending } = pieces(points, closed, context);
      return {
        walls: connectedInRow(walls, closed),
        chain: closed ? "closed" : "open",
        guides,
        pending,
      };
    },
    // The end of an arc round its centre lies on its circle.
    nextPoint: (points, point, { segments = [] }) => {
      const piece = pendingPiece(segments.slice(0, points.length));
      const [start, centre] = points.slice(-2);
      return piece?.segment === "arcCentre" && piece.set === 1 && centre !== undefined
        ? onCircle(centre.point, start.point, point)
        : null;
    },
  },
  {
    value: "rectangle",
    label: "Rechteck",
    icon: "rectangle",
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
    icon: "rotated-rectangle",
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
    icon: ARC_ICONS.arcCentre,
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
    icon: ARC_ICONS.arcThreePoints,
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
    icon: ARC_ICONS.arcTangential,
    points: 2,
    first: "Anfangspunkt an einem Wandende",
    refusesStart: (point) =>
      point.connections.length === 0 ? "Tangentialer Bogen beginnt an einem Wandende" : null,
    walls: ([start, end], _closed, { walls }) => {
      const onward = start === undefined ? null : onwardFrom(start, walls);
      // Straight back, behind the wall end, no arc runs.
      const wall =
        start === undefined || end === undefined || onward === null
          ? null
          : arcOnward(start, end, onward);
      return wall === null ? NONE : { walls: [wall], chain: "unchained" };
    },
  },
];

/** The rule of `method`. */
export function wallMethod(method: WallMethod): WallMethodRule {
  return WALL_METHODS.find((rule) => rule.value === method) ?? WALL_METHODS[0];
}

/**
 * The Segmentarten of a Polywand, as the palette „Segment“ offers them from its first point
 * on (#202): the kind of the next piece, „Gerade“, „Bogen: tangential“, which goes on from
 * the last piece without a kink, „Bogen: drei Punkte“ through a point on the arc, or „Bogen:
 * Mitte und Radius“ round its centre (#203). A new Segmentart is one entry of
 * {@link WALL_SEGMENTS} and its rule there.
 */
export type WallSegment = "straight" | "arcTangential" | "arcThreePoints" | "arcCentre";

/** How a Segmentart turns the points of one piece of a Polywand into a wall. */
export interface WallSegmentRule {
  readonly value: WallSegment;
  /** Its name in the palette, e.g. „Bogen: tangential“. */
  readonly label: string;
  /** The key that chooses it while the palette is open. */
  readonly shortcut: KeyCombination;
  /**
   * Its symbol in the palette, which shows no text (#272); a must, so a Segmentart without one
   * does not compile.
   */
  readonly icon: ActionIcon;
  /**
   * What the hint asks for at each point of the piece after the last point of the chain, the
   * end the last one, e.g. „Endpunkt des Bogens“ for „Endpunkt des Bogens klicken“; as many
   * as the piece takes.
   */
  readonly steps: readonly string[];
  /**
   * The wall of the piece from `start`, the last point of the chain, through `points` (as
   * many as {@link WallSegmentRule.steps}, its end the last one); `onward` is the direction
   * at the end of the piece before, a unit vector, or for the first piece at the wall end
   * `start` snapped to; `null` without one. `previous` is the arc angle the piece had for the
   * pointer as it last moved, `null` before (see {@link WallMethodContext.previous}). A
   * straight piece has the arc angle 0, so that no arc angle of the Werkzeug-Voreinstellungen
   * bends it.
   */
  readonly wall: (
    start: ConnectedPoint,
    points: readonly ConnectedPoint[],
    onward: PlanPoint | null,
    previous: number | null,
  ) => PlannedWall;
  /**
   * The lines the preview shows for the piece at the pointer from `start` through `points`
   * (the pointer the last one; fewer than {@link WallSegmentRule.steps} while the piece is not
   * complete), `wall` its wall once it is complete, else `null`; none if left out.
   */
  readonly guides?: (
    start: ConnectedPoint,
    points: readonly ConnectedPoint[],
    wall: PlannedWall | null,
  ) => PlannedLine[];
}

/** The Segmentarten, in the order of the palette; each Polywand starts with the first one. */
export const WALL_SEGMENTS: readonly WallSegmentRule[] = [
  {
    value: "straight",
    label: "Gerade",
    shortcut: "G",
    icon: "straight",
    steps: ["Nächsten Punkt"],
    wall: (start, [end]) => ({ start, end, arcAngle: 0 }),
  },
  {
    value: "arcTangential",
    label: "Bogen: tangential",
    shortcut: "T",
    icon: ARC_ICONS.arcTangential,
    steps: ["Endpunkt des Bogens"],
    // Without a direction to go on in, or straight back, the piece is straight.
    wall: (start, [end], onward) =>
      (onward === null ? null : arcOnward(start, end, onward)) ?? { start, end, arcAngle: 0 },
  },
  {
    value: "arcThreePoints",
    label: "Bogen: drei Punkte",
    shortcut: "D",
    icon: ARC_ICONS.arcThreePoints,
    steps: ["Punkt auf dem Bogen", "Endpunkt des Bogens"],
    // A point on the arc on the line through the ends makes the piece straight (arc angle 0).
    wall: (start, [through, end]) => ({
      start,
      end,
      arcAngle: arcAngleThrough(
        [
          [start.point.x, start.point.y],
          [end.point.x, end.point.y],
        ],
        [through.point.x, through.point.y],
      ),
    }),
    // Up to the point on the arc, the line to it.
    guides: (start, [through], wall) =>
      wall === null && through !== undefined ? [{ start: start.point, end: through.point }] : [],
  },
  {
    value: "arcCentre",
    label: "Bogen: Mitte und Radius",
    shortcut: "R",
    icon: ARC_ICONS.arcCentre,
    steps: ["Mittelpunkt", "Endpunkt des Bogens"],
    // The radius from the start, the end in the direction of the pointer round the centre; a
    // centre on the start makes the piece straight.
    wall: (start, [centre, toward], _onward, previous) =>
      samePlanPoint(centre.point, start.point)
        ? { start, end: toward, arcAngle: 0 }
        : arcRound(centre.point, start, toward, previous),
    // The radius to the start, and to the end once there is one.
    guides: (start, [centre], wall) =>
      centre === undefined
        ? []
        : [
            { start: centre.point, end: start.point },
            ...(wall === null ? [] : [{ start: centre.point, end: wall.end.point }]),
          ],
  },
];

/** The rule of `segment`. */
export function wallSegment(segment: WallSegment): WallSegmentRule {
  return WALL_SEGMENTS.find((rule) => rule.value === segment) ?? WALL_SEGMENTS[0];
}

/**
 * What the hint of a Polywand asks for next, e.g. „Endpunkt des Bogens“: the next point of
 * its last piece while that is not complete, by the Segmentart its points were set with
 * (`segments`, one for each of the points set), else the first point of a piece of the
 * Segmentart `segment` chosen now.
 */
export function nextSegmentStep(segments: readonly WallSegment[], segment: WallSegment): string {
  const piece = pendingPiece(segments);
  return piece === null
    ? wallSegment(segment).steps[0]
    : wallSegment(piece.segment).steps[piece.set];
}

/**
 * The last piece of a Polywand while it is not complete, e.g. an arc with its centre set
 * (#203): its Segmentart and how many of its points are set, by the Segmentart each point was
 * set with (`segments`, one for each of the points set, see
 * {@link WallMethodContext.segments}); `null` once every piece is complete.
 */
export function pendingPiece(
  segments: readonly WallSegment[],
): { readonly segment: WallSegment; readonly set: number } | null {
  let index = 1;
  while (index < segments.length) {
    const rule = wallSegment(segments[index]);
    if (index + rule.steps.length > segments.length) {
      return { segment: rule.value, set: segments.length - index };
    }
    index += rule.steps.length;
  }
  return null;
}

/**
 * The walls from each of `points` to the next one, with `closed` from the last one back to
 * the first one as well; only the start of the first and the end of the last wall of an
 * open chain keep their connections.
 */
function chained(points: readonly ConnectedPoint[], closed: boolean): PlannedWall[] {
  const ends = closed ? [...points, points[0]] : points;
  return connectedInRow(
    ends.slice(1).map((end, index) => ({ start: ends[index], end })),
    closed,
  );
}

/**
 * `walls`, each one's end the next one's start: only the start of the first and the end of
 * the last wall of an open chain keep their connections.
 */
function connectedInRow(walls: readonly PlannedWall[], closed: boolean): PlannedWall[] {
  const last = walls.length - 1;
  return walls.map((wall, index) => ({
    ...wall,
    start: index === 0 && !closed ? wall.start : unconnected(wall.start),
    end: index === last && !closed ? wall.end : unconnected(wall.end),
  }));
}

/**
 * The pieces of a Polywand through `points`, with `closed` back to the first one as well,
 * each by the Segmentart its points were set with (`segments`, see
 * {@link WallMethodContext.segments}); a last piece not complete yet makes no wall, but its
 * guides, and is `pending`. The first piece goes on from the wall end its start snapped to
 * among the walls of `context`, each further one from the end of the piece before; the
 * guides are those of the last piece.
 */
function pieces(
  points: readonly ConnectedPoint[],
  closed: boolean,
  { walls, previous, segments = [] }: WallMethodContext,
): { walls: PlannedWall[]; guides: PlannedLine[]; pending: boolean } {
  const ends = closed ? [...points, points[0]] : points;
  const made: PlannedWall[] = [];
  let guides: PlannedLine[] = [];
  for (let index = 1; index < ends.length; ) {
    const rule = wallSegment(segments[index] ?? "straight");
    const taken = ends.slice(index, index + rule.steps.length);
    const before = made.at(-1);
    // From where the piece before ended, e.g. an arc round its centre on its circle.
    const start = before?.end ?? ends[index - 1];
    if (taken.length < rule.steps.length) {
      return { walls: made, guides: rule.guides?.(start, taken, null) ?? [], pending: true };
    }
    const onward = before === undefined ? onwardFrom(start, walls) : onwardAtEnd(before);
    const wall = rule.wall(start, taken, onward, previous?.walls[made.length]?.arcAngle ?? null);
    made.push(wall);
    guides = rule.guides?.(start, taken, wall) ?? [];
    index += taken.length;
  }
  return { walls: made, guides, pending: false };
}

/**
 * The point on the circle round `centre` through `start` in the direction of `toward`,
 * rounded to 1e-9 m like the kernel; `null` without a radius or a direction.
 */
function onCircle(centre: PlanPoint, start: PlanPoint, toward: PlanPoint): ProjectPoint | null {
  const radius = distance(start, centre);
  const reach = distance(toward, centre);
  if (radius === 0 || reach === 0) {
    return null;
  }
  return {
    x: roundCoordinate(centre.x + ((toward.x - centre.x) * radius) / reach),
    y: roundCoordinate(centre.y + ((toward.y - centre.y) * radius) / reach),
  };
}

/**
 * The arc from `start` to `end` that leaves `start` in the direction `onward` (a unit
 * vector) without a kink; `null` straight back, where no arc runs.
 */
function arcOnward(
  start: ConnectedPoint,
  end: ConnectedPoint,
  onward: PlanPoint,
): PlannedWall | null {
  const chord = { x: end.point.x - start.point.x, y: end.point.y - start.point.y };
  // The chord turns from the direction of the wall by half the arc angle, bending the
  // other way: an end to the left makes an arc bulging right.
  const turn = Math.atan2(
    onward.x * chord.y - onward.y * chord.x,
    onward.x * chord.x + onward.y * chord.y,
  );
  const arcAngle = (-2 * turn * 180) / Math.PI + 0;
  return Math.abs(arcAngle) < 360 ? { start, end, arcAngle } : null;
}

/**
 * The direction, a unit vector, in which `wall` leaves its end: along its axis, on an arc
 * along the tangent there; `null` for a wall without length.
 */
function onwardAtEnd({ start, end, arcAngle }: PlannedWall): PlanPoint | null {
  if (samePlanPoint(start.point, end.point)) {
    return null;
  }
  const [, left] = leftAtEnds({
    axis: [
      [start.point.x, start.point.y],
      [end.point.x, end.point.y],
    ],
    arcAngle: arcAngle ?? 0,
  });
  // Along the line from start to end, the left turned back a quarter.
  return { x: left.y, y: -left.x };
}

/** Whether `a` and `b` are the same point. */
function samePlanPoint(a: PlanPoint, b: PlanPoint): boolean {
  return a.x === b.x && a.y === b.y;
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
  const length = distance(start, end);
  if (length === 0) {
    return { x: 0, y: 0 };
  }
  // The unit normal to the left of the side, and how far `depth` lies along it.
  const normal = { x: -(end.y - start.y) / length, y: (end.x - start.x) / length };
  const shift = (depth.x - end.x) * normal.x + (depth.y - end.y) * normal.y;
  return { x: normal.x * shift, y: normal.y * shift };
}

/** `point` moved by `offset`, rounded to 1e-9 m like the kernel, without −0. */
function offsetPoint(point: ProjectPoint, offset: ProjectPoint): ProjectPoint {
  return { x: roundCoordinate(point.x + offset.x), y: roundCoordinate(point.y + offset.y) };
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
  const radius = distance(start.point, centre);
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
    Math.abs(distance(toward.point, centre) - radius) <= PLANE_TOLERANCE;
  const end: ConnectedPoint = onCircle
    ? toward
    : {
        point: {
          x: roundCoordinate(centre.x + radius * Math.cos(from + sweep)),
          y: roundCoordinate(centre.y + radius * Math.sin(from + sweep)),
        },
        connections: [],
      };
  return { start, end, arcAngle: (-sweep * 180) / Math.PI + 0 };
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
