/*
 * Where the corner of a corner window (Eckfenster, #440, #441) lies, worked out from the scene
 * like the kernel does (`component/opening/corner.rs`): the partner wall is not stored but
 * computed from the connection at the end of the wall of the window, which must be an L corner
 * (exactly one wall end, no T joint) with a straight wall. The tool uses it to find the corner
 * under the pointer, the mock to answer like the kernel.
 */

import type { SceneWall, WallEnd, WallSide } from "../backend/BackendClient";
import { axisLength, roundCoordinate } from "./WallPlan";

/** Where the corner lies, worked out from the wall of the window and the partner wall. */
export interface CornerGeometry {
  readonly partner: SceneWall;
  /** The crossing of the axes in plan. */
  readonly point: [number, number];
  /** How far along the own axis from its start the crossing of the axes lies (metres). */
  readonly along: number;
  /** The unit directions of the axes of the own wall and the partner wall in plan. */
  readonly directions: [Vector, Vector];
  /** The end of the axis of the partner wall at the corner. */
  readonly partnerEnd: WallEnd;
  /** The two ends of the second leg on the axis of the partner wall, the nearer the start first. */
  readonly legEnds: [[number, number], [number, number]];
  /** The centre of the second leg along the axis of the partner wall from its start. */
  readonly legCentre: number;
  /** The exterior side the second leg has when the own leg has `exterior`. */
  readonly partnerExterior: (exterior: WallSide) => WallSide;
}

export type Vector = readonly [number, number];

/** The start of the axis of `wall` and its unit direction; `null` for an arc and no length. */
function straightAxis(wall: SceneWall): { start: Vector; direction: Vector } | null {
  const length = axisLength(wall.axis);
  if ((wall.arcAngle ?? 0) !== 0 || !(length > 0)) {
    return null;
  }
  const [[startX, startY], [endX, endY]] = wall.axis;
  return {
    start: [startX, startY],
    direction: [(endX - startX) / length, (endY - startY) / length],
  };
}

/**
 * The corner of a window in `wall` that runs over its `end` into a leg `legWidth` wide in the
 * wall of `walls` it is connected to there; `null` without an L corner with a straight wall.
 */
export function cornerGeometry(
  wall: SceneWall,
  walls: readonly SceneWall[],
  end: WallEnd,
  legWidth: number,
): CornerGeometry | null {
  const connected = end === "start" ? wall.connections.start : wall.connections.end;
  const onBody = (end === "start" ? wall.connections.startOnBody : wall.connections.endOnBody) ?? [];
  if (connected.length !== 1 || onBody.length > 0) {
    return null;
  }
  const [reference] = connected;
  const partner = walls.find(({ entityId }) => entityId === reference.wallId);
  const own = straightAxis(wall);
  const other = partner === undefined ? null : straightAxis(partner);
  if (partner === undefined || own === null || other === null) {
    return null;
  }
  const cross = (a: Vector, b: Vector) => a[0] * b[1] - a[1] * b[0];
  const denominator = cross(own.direction, other.direction);
  if (Math.abs(denominator) < 1e-12) {
    return null;
  }
  const between: Vector = [other.start[0] - own.start[0], other.start[1] - own.start[1]];
  const along = cross(between, other.direction) / denominator;
  const point: Vector = [
    own.start[0] + own.direction[0] * along,
    own.start[1] + own.direction[1] * along,
  ];
  const partnerAlong =
    (point[0] - other.start[0]) * other.direction[0] + (point[1] - other.start[1]) * other.direction[1];
  const at = (distance: number): [number, number] => [
    roundCoordinate(point[0] + other.direction[0] * distance),
    roundCoordinate(point[1] + other.direction[1] * distance),
  ];
  const atStart = reference.end === "start";
  const intoOwn = end === "start" ? own.direction : ([-own.direction[0], -own.direction[1]] as const);
  const intoPartner = atStart ? other.direction : ([-other.direction[0], -other.direction[1]] as const);
  const leftOf = ([x, y]: Vector): Vector => [-y, x];
  const dot = (a: Vector, b: Vector) => a[0] * b[0] + a[1] * b[1];
  return {
    partner,
    point: [roundCoordinate(point[0]), roundCoordinate(point[1])],
    along,
    directions: [own.direction, other.direction],
    partnerEnd: reference.end,
    legEnds: atStart ? [at(0), at(legWidth)] : [at(-legWidth), at(0)],
    legCentre: roundCoordinate(atStart ? partnerAlong + legWidth / 2 : partnerAlong - legWidth / 2),
    partnerExterior: (exterior) => {
      const ownLeft = leftOf(own.direction);
      const normal: Vector = exterior === "left" ? ownLeft : [-ownLeft[0], -ownLeft[1]];
      return Math.sign(dot(leftOf(other.direction), intoOwn)) === Math.sign(dot(normal, intoPartner))
        ? "left"
        : "right";
    },
  };
}


/** A corner of the scene a corner window can go into: a wall, its end at the corner, and the corner. */
export interface CornerSpot {
  readonly wall: SceneWall;
  readonly end: WallEnd;
  readonly geometry: CornerGeometry;
}

/**
 * The corner among `walls` nearest the point `point` that a corner window of the second leg
 * `legWidth` wide can go into, within `radius` metres: an end of a wall with an L corner with a
 * straight wall (see {@link cornerGeometry}). Both walls of a corner give one; the one the
 * point lies nearer to by its axis is chosen, which is the wall of the window. `null` for none.
 */
export function cornerNear(
  walls: readonly SceneWall[],
  point: { readonly x: number; readonly y: number },
  radius: number,
  legWidth: number,
): CornerSpot | null {
  let best: { spot: CornerSpot; across: number; away: number } | null = null;
  for (const wall of walls) {
    for (const end of ["start", "end"] as const) {
      const geometry = cornerGeometry(wall, walls, end, legWidth);
      if (geometry === null) {
        continue;
      }
      const away = Math.hypot(point.x - geometry.point[0], point.y - geometry.point[1]);
      if (away > radius) {
        continue;
      }
      const [[startX, startY]] = wall.axis;
      const [direction] = geometry.directions;
      const across = Math.abs(
        (point.y - startY) * direction[0] - (point.x - startX) * direction[1],
      );
      if (
        best === null ||
        across < best.across - 1e-9 ||
        (Math.abs(across - best.across) <= 1e-9 && away < best.away)
      ) {
        best = { spot: { wall, end, geometry }, across, away };
      }
    }
  }
  return best === null ? null : best.spot;
}
