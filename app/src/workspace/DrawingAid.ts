import type { ProjectUnits, SceneWall, WallEnd, WallEndRef } from "../backend/BackendClient";
import {
  WALL_ENDS,
  alongAndAcross,
  axisArc,
  axisPoint,
  facesAcrossAxis,
  pointBeside,
  wallLength,
} from "../plan/WallPlan";
import type { PreviewShape, ProjectPoint, SnapKind, ViewportPointer } from "../viewport";
import { pointToMillimetres, roundToMillimetres } from "./Millimetres";
import { angleText, lengthSymbol, lengthText } from "./Units";

/*
 * The drawing aid (Zeichenhilfe): the snap (Fang) for every tool that sets points; the angle
 * snap and the live display of M3.1 join it here. The wall tool, „Ecke verschieben“ and
 * „Wand teilen“ call {@link drawingAid} only.
 */

/**
 * How close to a wall end, or to the reference line of a wall, on the screen, the pointer
 * snaps onto it (Fangradius).
 */
export const SNAP_PIXELS = 10;

/**
 * A point a tool sets, e.g. an end of the wall being drawn or the new place of a corner, and
 * the wall ends it is connected to there (Verknüpfung).
 */
export interface ConnectedPoint {
  readonly point: ProjectPoint;
  /** The wall ends a wall ending here is connected to; none beside every wall end. */
  readonly connections: readonly WallEndRef[];
  /**
   * IDs of the walls on whose reference line the point lies, between their ends: a wall
   * ending here is connected to their body (T). None, or left out, beside every line.
   */
  readonly bodies?: readonly string[];
}

/**
 * The wall end of `walls` nearest to `pointer` within {@link SNAP_PIXELS} on the screen, at
 * the scale of the view: the end exactly, connected to that end and the ends already
 * connected to it; `null` if there is none. Of two ends equally near, the first in the order
 * of `walls` (start before end) wins.
 */
function snapToWallEnd(
  pointer: ViewportPointer,
  walls: readonly SceneWall[],
): ConnectedPoint | null {
  const radius = SNAP_PIXELS / pointer.pixelsPerMetre;
  let nearest: { wall: SceneWall; end: WallEnd; distance: number } | null = null;
  for (const wall of walls) {
    for (const end of WALL_ENDS) {
      const [x, y] = axisPoint(wall.axis, end);
      const distance = Math.hypot(x - pointer.point.x, y - pointer.point.y);
      if (distance <= radius && (nearest === null || distance < nearest.distance)) {
        nearest = { wall, end, distance };
      }
    }
  }
  if (nearest === null) {
    return null;
  }
  const { wall, end } = nearest;
  const [x, y] = axisPoint(wall.axis, end);
  const connections = [{ wallId: wall.entityId, end }, ...wall.connections[end]];
  return {
    point: { x, y },
    connections: connections.filter(
      (connection, index) =>
        connections.findIndex(
          (other) => other.wallId === connection.wallId && other.end === connection.end,
        ) === index,
    ),
  };
}

/**
 * The point on the reference line of one of `walls` nearest to `pointer`, strictly between
 * its ends and within {@link SNAP_PIXELS} on the screen, at the scale of the view, on the
 * straight axis or on the arc, connected there to the body of that wall (T); `null` if there
 * is none. Of two lines equally near, the first in the order of `walls` wins.
 */
function snapToReferenceLine(
  pointer: ViewportPointer,
  walls: readonly SceneWall[],
): ConnectedPoint | null {
  const radius = SNAP_PIXELS / pointer.pixelsPerMetre;
  let nearest: { wall: SceneWall; along: number; distance: number } | null = null;
  for (const wall of walls) {
    const { along, across, length } = alongAndAcross(wall, pointer.point);
    const distance = Math.abs(across);
    if (
      along > 0 &&
      along < length &&
      distance <= radius &&
      (nearest === null || distance < nearest.distance)
    ) {
      nearest = { wall, along, distance };
    }
  }
  if (nearest === null) {
    return null;
  }
  const [x, y] = pointBeside(nearest.wall, nearest.along, 0);
  return {
    point: { x: toNanometres(x), y: toNanometres(y) },
    connections: [],
    bodies: [nearest.wall.entityId],
  };
}

/**
 * The point on a long edge (Kante) of one of `walls` nearest to `pointer`, which lies outside
 * the body of that wall, strictly between its ends and within {@link SNAP_PIXELS} of the edge
 * on the screen, at the scale of the view, on the straight face or on the arc. It connects
 * nothing: only „Messen“ snaps onto edges. Inside the body nothing snaps onto an edge, so a
 * click there still hits the wall. `null` if there is none; of two edges equally near, the
 * first in the order of `walls` wins.
 */
function snapToEdge(pointer: ViewportPointer, walls: readonly SceneWall[]): ConnectedPoint | null {
  const radius = SNAP_PIXELS / pointer.pixelsPerMetre;
  let nearest: { wall: SceneWall; along: number; face: number; distance: number } | null = null;
  for (const wall of walls) {
    const { along, across, length } = alongAndAcross(wall, pointer.point);
    const [right, left] = facesAcrossAxis(wall);
    if (!(along > 0 && along < length) || (across > right && across < left)) {
      continue;
    }
    const face = across <= right ? right : left;
    const distance = Math.abs(across - face);
    if (distance <= radius && (nearest === null || distance < nearest.distance)) {
      nearest = { wall, along, face, distance };
    }
  }
  if (nearest === null) {
    return null;
  }
  const [x, y] = pointBeside(nearest.wall, nearest.along, nearest.face);
  return { point: { x: toNanometres(x), y: toNanometres(y) }, connections: [] };
}

/**
 * `metres` to 1e-9 m like the kernel, which keeps a point on a line within its tolerance;
 * `+ 0` turns −0 into 0.
 */
function toNanometres(metres: number): number {
  return Math.round(metres * 1e9) / 1e9 + 0;
}

/**
 * The middle of the reference line of one of `walls` nearest to `pointer`, within
 * {@link SNAP_PIXELS} on the screen, at the scale of the view: of the straight axis or of the
 * arc. It lies on the reference line, so a wall ending there is connected to the body of
 * that wall (T). `null` if there is none; of two middles equally near, the first in the
 * order of `walls` wins.
 */
function snapToMidpoint(
  pointer: ViewportPointer,
  walls: readonly SceneWall[],
): ConnectedPoint | null {
  const radius = SNAP_PIXELS / pointer.pixelsPerMetre;
  let nearest: { wall: SceneWall; x: number; y: number; distance: number } | null = null;
  for (const wall of walls) {
    const length = wallLength(wall);
    if (!(length > 0)) {
      continue;
    }
    const [x, y] = pointBeside(wall, length / 2, 0);
    const distance = Math.hypot(x - pointer.point.x, y - pointer.point.y);
    if (distance <= radius && (nearest === null || distance < nearest.distance)) {
      nearest = { wall, x, y, distance };
    }
  }
  if (nearest === null) {
    return null;
  }
  return {
    point: { x: toNanometres(nearest.x), y: toNanometres(nearest.y) },
    connections: [],
    bodies: [nearest.wall.entityId],
  };
}

/**
 * The point nearest to `pointer`, within {@link SNAP_PIXELS} on the screen, at the scale of
 * the view, where the reference lines of two straight walls of `walls` cross, both extended
 * beyond their ends, even where the walls do not touch. It connects nothing. `null` if there
 * is none; parallel lines do not cross, arcs are left out.
 */
function snapToIntersection(
  pointer: ViewportPointer,
  walls: readonly SceneWall[],
): ConnectedPoint | null {
  const radius = SNAP_PIXELS / pointer.pixelsPerMetre;
  const lines = walls.filter((wall) => axisArc(wall) === null && wallLength(wall) > 0);
  let nearest: { x: number; y: number; distance: number } | null = null;
  for (let first = 0; first < lines.length; first++) {
    for (let second = first + 1; second < lines.length; second++) {
      const crossing = lineCrossing(lines[first], lines[second]);
      if (crossing === null) {
        continue;
      }
      const [x, y] = crossing;
      const distance = Math.hypot(x - pointer.point.x, y - pointer.point.y);
      if (distance <= radius && (nearest === null || distance < nearest.distance)) {
        nearest = { x, y, distance };
      }
    }
  }
  if (nearest === null) {
    return null;
  }
  return { point: { x: toNanometres(nearest.x), y: toNanometres(nearest.y) }, connections: [] };
}

/**
 * Where the straight axes of `a` and `b`, extended without end, cross, as [x, y]; `null` for
 * parallel axes.
 */
function lineCrossing(a: SceneWall, b: SceneWall): [number, number] | null {
  const [[ax, ay], [aEndX, aEndY]] = a.axis;
  const [[bx, by], [bEndX, bEndY]] = b.axis;
  const [adx, ady] = [aEndX - ax, aEndY - ay];
  const [bdx, bdy] = [bEndX - bx, bEndY - by];
  const cross = adx * bdy - ady * bdx;
  // Parallel within a sine of 1e-9 between the axes.
  if (Math.abs(cross) <= 1e-9 * Math.hypot(adx, ady) * Math.hypot(bdx, bdy)) {
    return null;
  }
  const share = ((bx - ax) * bdy - (by - ay) * bdx) / cross;
  return [ax + share * adx, ay + share * ady];
}

/**
 * How far, in degrees, the direction from the point a tool goes out from to the pointer may
 * lie beside a direction of the angle snap (Winkel-Einrasten) for it to snap onto it.
 */
export const ANGLE_SNAP_DEGREES = 5;

/**
 * The directions of the angle snap along the axes of the plan, counterclockwise from +x:
 * 0°, 90°, 180° and 270°, each with its hint text.
 */
const PLAN_AXES: readonly AngleSnap[] = [0, 90, 180, 270].map((degrees) => ({
  direction: {
    x: Math.round(Math.cos((degrees * Math.PI) / 180)) + 0,
    y: Math.round(Math.sin((degrees * Math.PI) / 180)) + 0,
  },
  text: `${degrees}°`,
}));

/** A direction the angle snap (Winkel-Einrasten) snapped onto. */
export interface AngleSnap {
  /** The direction, a unit vector, from the point the tool goes out from. */
  readonly direction: ProjectPoint;
  /** The hint text beside the guide line, e.g. „90°“ or „parallel zu wall-003“. */
  readonly text: string;
}

/**
 * The directions of the angle snap along the straight walls of `walls` with a length, after
 * the axes of the plan: for each wall its direction both ways, „parallel zu …“, and its
 * perpendicular both ways, „rechtwinklig zu …“, with its ID in the hint text. Arc walls give
 * no direction.
 */
function wallDirections(walls: readonly SceneWall[]): AngleSnap[] {
  const directions: AngleSnap[] = [];
  for (const wall of walls) {
    const [[x, y], [endX, endY]] = wall.axis;
    const length = Math.hypot(endX - x, endY - y);
    if (axisArc(wall) !== null || !(length > 0)) {
      continue;
    }
    const along = { x: (endX - x) / length, y: (endY - y) / length };
    const across = { x: -along.y, y: along.x };
    for (const [direction, text] of [
      [along, `parallel zu ${wall.entityId}`],
      [across, `rechtwinklig zu ${wall.entityId}`],
    ] as const) {
      for (const sense of [1, -1]) {
        directions.push({
          direction: { x: sense * direction.x + 0, y: sense * direction.y + 0 },
          text,
        });
      }
    }
  }
  return directions;
}

/**
 * The angle snap (Winkel-Einrasten): of the directions of {@link PLAN_AXES} and of the
 * straight walls of `walls` (see {@link wallDirections}) that the direction from `origin` to
 * `pointer` lies within {@link ANGLE_SNAP_DEGREES} of, the one nearest to it, an axis of the
 * plan on a tie, and the pointer projected onto it, its distance from `origin` rounded to
 * millimetres; `null` beside every one, and for the pointer on `origin`.
 */
function snapToAngle(
  pointer: ProjectPoint,
  origin: ProjectPoint,
  walls: readonly SceneWall[],
): { angle: AngleSnap; point: ProjectPoint } | null {
  const dx = pointer.x - origin.x;
  const dy = pointer.y - origin.y;
  if (dx === 0 && dy === 0) {
    return null;
  }
  const tolerance = Math.cos((ANGLE_SNAP_DEGREES * Math.PI) / 180);
  const length = Math.hypot(dx, dy);
  // The nearest direction has the largest cosine; a later one wins only by more than the
  // rounding of a cosine, so a wall along an axis of the plan ties and the axis wins.
  let nearest: { angle: AngleSnap; along: number; cosine: number } | null = null;
  for (const angle of [...PLAN_AXES, ...wallDirections(walls)]) {
    const along = dx * angle.direction.x + dy * angle.direction.y;
    const cosine = along / length;
    if (cosine >= tolerance && (nearest === null || cosine > nearest.cosine + 1e-12)) {
      nearest = { angle, along, cosine };
    }
  }
  if (nearest === null) {
    return null;
  }
  const { angle } = nearest;
  const distance = roundToMillimetres(nearest.along);
  return {
    angle,
    point: {
      x: origin.x + angle.direction.x * distance + 0,
      y: origin.y + angle.direction.y * distance + 0,
    },
  };
}

/** The hint text of the snap marker of each kind of snap (Fangart). */
export const SNAP_TEXTS: Readonly<Record<SnapKind, string>> = {
  endpoint: "Endpunkt",
  midpoint: "Mitte",
  intersection: "Schnittpunkt",
  referenceLine: "Auf Bezugslinie",
  edge: "Kante",
};

/** What a tool hands the drawing aid (Zeichenhilfe) for each pointer. */
export interface DrawingAidInput {
  /** The pointer of the viewport, moved or clicked, in project coordinates. */
  readonly pointer: ViewportPointer;
  /**
   * The walls of the Storey, to whose ends, middles, crossings and reference lines the
   * pointer snaps.
   */
  readonly walls: readonly SceneWall[];
  /**
   * The point the tool goes out from (Ausgangspunkt), if it has one: the first point of
   * the wall being drawn, the end of the wall that stays, the base point of a move.
   */
  readonly origin?: ProjectPoint;
  /**
   * Whether the snap is on (Schalter „Fang“); left out, it is. Off, nothing snaps: the point
   * is the pointer to the millimetre, connected to nothing, without a snap marker.
   */
  readonly snapping?: boolean;
  /**
   * Whether the pointer also snaps onto the long edges of the walls (see {@link snapToEdge}),
   * after the reference lines; left out, it does not. Only „Messen“ asks for it.
   */
  readonly edges?: boolean;
  /**
   * The units of the project, in which the live display (Live-Anzeige) writes length and
   * angle from `origin`; without them, or without `origin`, there is none.
   */
  readonly units?: ProjectUnits;
}

/**
 * The live display (Live-Anzeige) of the drawing aid: from the origin to the point set, its
 * length in metres and its angle, counter-clockwise from +x in [0°, 360°), and both as text
 * in the units of the project, e.g. „3.50 m · 90.0°“.
 */
export interface LiveValues {
  readonly length: number;
  readonly angle: number;
  readonly text: string;
}

/** What the drawing aid gives a tool for a pointer. */
export interface DrawingAid {
  /** The point the pointer sets, with the wall ends and bodies it is connected to there. */
  readonly point: ConnectedPoint;
  /** The kind of the snap (Fangart); `null` for a free point, rounded to millimetres. */
  readonly snap: SnapKind | null;
  /**
   * The direction the angle snap (Winkel-Einrasten) snapped onto from the point the tool
   * goes out from; `null` if it did not snap.
   */
  readonly angle: AngleSnap | null;
  /**
   * The shapes the preview of the tool shows besides its own: the snap marker or the guide
   * line of the angle snap, if any, and with {@link live} the label at the point with its
   * text (`kind: "label"`).
   */
  readonly preview: readonly PreviewShape[];
  /** Length and angle from the origin to the point set; `null` without origin or units. */
  readonly live: LiveValues | null;
}

/**
 * Length and angle from `origin` to `point` in `units`: the angle counter-clockwise from +x
 * in [0°, 360°), 0° for no length, and one that is written as 360° is written as 0°.
 */
function liveValues(origin: ProjectPoint, point: ProjectPoint, units: ProjectUnits): LiveValues {
  const dx = point.x - origin.x;
  const dy = point.y - origin.y;
  const length = Math.hypot(dx, dy);
  const angle = length === 0 ? 0 : ((((Math.atan2(dy, dx) * 180) / Math.PI) % 360) + 360) % 360;
  const written = angleText(angle, units);
  const angleWritten = Number(written) >= 360 ? angleText(0, units) : written;
  return {
    length,
    angle,
    text: `${lengthText(length, units)} ${lengthSymbol(units)} · ${angleWritten}°`,
  };
}

/**
 * The drawing aid (Zeichenhilfe), one for every tool that sets points: the point the pointer
 * of `input` sets among its walls. In this order it is a wall end it snaps to (see
 * {@link snapToWallEnd}), the middle of a wall (see {@link snapToMidpoint}), the crossing of
 * two reference lines (see {@link snapToIntersection}), a point on a reference line it snaps
 * to (see {@link snapToReferenceLine}), with `edges` a point on a long edge outside the body
 * (see {@link snapToEdge}), or else the pointer to the millimetre, connected to nothing.
 * A snapped point comes with a snap marker in the preview, with the symbol of its kind and
 * its hint text ({@link SNAP_TEXTS}). With the snap off (`snapping` false), it is always
 * the pointer to the millimetre.
 *
 * Beside every snap, with a point to go out from (`origin`), the snap on and without Alt
 * held, the direction from there to the pointer snaps onto 0°, 90°, 180° or 270°, or onto
 * the direction of a straight wall or its perpendicular, within {@link ANGLE_SNAP_DEGREES}
 * (see {@link snapToAngle}): the point lies on that direction at the distance of the pointer,
 * to the millimetre, and the preview shows a guide line through it along the direction, with
 * the angle or the wall as its hint text, e.g. „90°“ or „parallel zu wall-003“. Alt lifts
 * only the angle snap, not the snap to points.
 *
 * With an origin and units, the drawing aid also gives length and angle from the origin to
 * the point set ({@link DrawingAid.live}) and shows them in a label at that point.
 */
export function drawingAid(input: DrawingAidInput): DrawingAid {
  const aid = snappedAid(input);
  const { origin, units } = input;
  if (origin === undefined || units === undefined) {
    return aid;
  }
  const live = liveValues(origin, aid.point.point, units);
  return {
    ...aid,
    preview: [...aid.preview, { kind: "label", point: aid.point.point, text: live.text }],
    live,
  };
}

/** The point the pointer of `input` sets and its snap marker, without the live display. */
function snappedAid(input: DrawingAidInput): DrawingAid {
  const { pointer, walls, snapping = true } = input;
  const snapped: [SnapKind, ConnectedPoint | null][] = snapping
    ? [
        ["endpoint", snapToWallEnd(pointer, walls)],
        ["midpoint", snapToMidpoint(pointer, walls)],
        ["intersection", snapToIntersection(pointer, walls)],
        ["referenceLine", snapToReferenceLine(pointer, walls)],
        ["edge", input.edges === true ? snapToEdge(pointer, walls) : null],
      ]
    : [];
  for (const [snap, point] of snapped) {
    if (point !== null) {
      return {
        point,
        snap,
        angle: null,
        preview: [{ kind: "snapMarker", snap, point: point.point, text: SNAP_TEXTS[snap] }],
        live: null,
      };
    }
  }
  const angled =
    input.origin === undefined || pointer.alt || !snapping
      ? null
      : snapToAngle(pointer.point, input.origin, walls);
  if (angled !== null) {
    const { angle, point } = angled;
    return {
      point: { point, connections: [] },
      snap: null,
      angle,
      preview: [{ kind: "guideLine", point, direction: angle.direction, text: angle.text }],
      live: null,
    };
  }
  return {
    point: { point: pointToMillimetres(pointer.point), connections: [] },
    snap: null,
    angle: null,
    preview: [],
    live: null,
  };
}
