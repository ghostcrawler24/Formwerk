import type { SceneWall, WallEnd, WallEndRef } from "../backend/BackendClient";
import { WALL_ENDS, alongAndAcross, axisPoint, pointBeside } from "../plan/WallPlan";
import type { PreviewShape, ProjectPoint, SnapKind, ViewportPointer } from "../viewport";
import { pointToMillimetres } from "./Millimetres";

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
  // To 1e-9 m like the kernel, which keeps the point on the line within its tolerance;
  // `+ 0` turns −0 into 0.
  const round = (metres: number) => Math.round(metres * 1e9) / 1e9 + 0;
  return {
    point: { x: round(x), y: round(y) },
    connections: [],
    bodies: [nearest.wall.entityId],
  };
}

/** The hint text of the snap marker of each kind of snap (Fangart). */
export const SNAP_TEXTS: Readonly<Record<SnapKind, string>> = {
  endpoint: "Endpunkt",
  referenceLine: "Auf Bezugslinie",
};

/** What a tool hands the drawing aid (Zeichenhilfe) for each pointer. */
export interface DrawingAidInput {
  /** The pointer of the viewport, moved or clicked, in project coordinates. */
  readonly pointer: ViewportPointer;
  /** The walls of the Storey, whose ends and reference lines the pointer snaps to. */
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
}

/** What the drawing aid gives a tool for a pointer. */
export interface DrawingAid {
  /** The point the pointer sets, with the wall ends and bodies it is connected to there. */
  readonly point: ConnectedPoint;
  /** The kind of the snap (Fangart); `null` for a free point, rounded to millimetres. */
  readonly snap: SnapKind | null;
  /** The shapes the preview of the tool shows besides its own: the snap marker, if any. */
  readonly preview: readonly PreviewShape[];
}

/**
 * The drawing aid (Zeichenhilfe), one for every tool that sets points: the point the pointer
 * of `input` sets among its walls. In this order it is a wall end it snaps to (see
 * {@link snapToWallEnd}), a point on a reference line it snaps to (see
 * {@link snapToReferenceLine}), or else the pointer to the millimetre, connected to nothing.
 * A snapped point comes with a snap marker in the preview, with the symbol of its kind and
 * its hint text ({@link SNAP_TEXTS}). With the snap off (`snapping` false), it is always
 * the pointer to the millimetre.
 */
export function drawingAid(input: DrawingAidInput): DrawingAid {
  const { pointer, walls, snapping = true } = input;
  const snapped: [SnapKind, ConnectedPoint | null][] = snapping
    ? [
        ["endpoint", snapToWallEnd(pointer, walls)],
        ["referenceLine", snapToReferenceLine(pointer, walls)],
      ]
    : [];
  for (const [snap, point] of snapped) {
    if (point !== null) {
      return {
        point,
        snap,
        preview: [{ kind: "snapMarker", snap, point: point.point, text: SNAP_TEXTS[snap] }],
      };
    }
  }
  return {
    point: { point: pointToMillimetres(pointer.point), connections: [] },
    snap: null,
    preview: [],
  };
}
