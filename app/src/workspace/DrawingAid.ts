import type { ProjectUnits, SceneWall, WallEndRef } from "../backend/BackendClient";
import {
  WALL_ENDS,
  alongAndAcross,
  axisArc,
  axisPoint,
  facesAcrossAxis,
  pointBeside,
  wallLength,
  type PlanAxis,
} from "../plan/WallPlan";
import type { PreviewShape, ProjectPoint, SnapKind, ViewportPointer } from "../viewport";
import { gridCrossingNear, gridLineCrossing, gridLineNear } from "./GridSnap";
import { DEFAULT_INPUT_AIDS, type InputAids } from "./InputAids";
import { pointToMillimetres, roundToMillimetres } from "./Millimetres";
import { specialSnapText, type SpecialSnap } from "./SpecialSnap";
import type { Track } from "./Track";
import { DEFAULT_UNITS, directionDegrees, directionText, lengthWithSymbol } from "./Units";

/*
 * The drawing aid (Zeichenhilfe) of M3.1, one for every tool that sets points: the snap to
 * points (Punktfang) onto wall ends, middles, crossings, reference lines and, for „Messen“,
 * long edges; with Shift the angle snap (Winkel-Einrasten) onto the angle list
 * (Winkel-Liste) and the walls, after Archicad (M3.2); and the live display (Live-Anzeige)
 * from the point a tool goes out from. The wall tool, „Verschieben“, „Ecke verschieben“, „Wand teilen“,
 * „Messen“ and the Eingabefeld am Zeiger (`PointerField.ts`) call {@link drawingAid} only.
 */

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
 * Of `candidates`, the one nearest to the point snapped to, by `distanceOf` (`null` for one
 * that does not count), within `radius` (Fangradius); `null` if there is none. Of two equally
 * near, the first wins.
 */
function nearestWithin<T>(
  candidates: Iterable<T>,
  radius: number,
  distanceOf: (candidate: T) => number | null,
): T | null {
  let nearest: { candidate: T; distance: number } | null = null;
  for (const candidate of candidates) {
    const distance = distanceOf(candidate);
    if (
      distance !== null &&
      distance <= radius &&
      (nearest === null || distance < nearest.distance)
    ) {
      nearest = { candidate, distance };
    }
  }
  return nearest?.candidate ?? null;
}

/** The distance from `point` to (`x`, `y`). */
function distanceTo(point: ProjectPoint, [x, y]: readonly [number, number]): number {
  return Math.hypot(x - point.x, y - point.y);
}

/**
 * The wall end of `walls` nearest to `point` within `radius`: the end exactly, connected to
 * that end and the ends already connected to it; `null` if there is none. Of two ends
 * equally near, the first in the order of `walls` (start before end) wins.
 */
function snapToWallEnd(
  point: ProjectPoint,
  radius: number,
  walls: readonly SceneWall[],
): ConnectedPoint | null {
  const ends = walls.flatMap((wall) => WALL_ENDS.map((end) => ({ wall, end })));
  const nearest = nearestWithin(ends, radius, ({ wall, end }) =>
    distanceTo(point, axisPoint(wall.axis, end)),
  );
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
 * The user origin `userOrigin` (Benutzerursprung), if set and within `radius` of `point`,
 * connected to nothing; `null` otherwise.
 */
function snapToUserOrigin(
  point: ProjectPoint,
  radius: number,
  userOrigin: ProjectPoint | null,
): ConnectedPoint | null {
  return userOrigin !== null && distanceTo(point, [userOrigin.x, userOrigin.y]) <= radius
    ? { point: userOrigin, connections: [] }
    : null;
}

/**
 * The point on the reference line of one of `walls` nearest to `point`, strictly between its
 * ends and within `radius`, on the straight axis or on the arc, connected there to the body
 * of that wall (T); `null` if there is none. Of two lines equally near, the first in the
 * order of `walls` wins.
 */
function snapToReferenceLine(
  point: ProjectPoint,
  radius: number,
  walls: readonly SceneWall[],
): ConnectedPoint | null {
  const lines = walls.map((wall) => ({ wall, ...alongAndAcross(wall, point) }));
  const nearest = nearestWithin(lines, radius, ({ along, across, length }) =>
    along > 0 && along < length ? Math.abs(across) : null,
  );
  if (nearest === null) {
    return null;
  }
  return {
    point: toNanometres(pointBeside(nearest.wall, nearest.along, 0)),
    connections: [],
    bodies: [nearest.wall.entityId],
  };
}

/**
 * The point of the special snap `special` (Sonderfang) on the reference line of one of
 * `walls` nearest to `point`, within `radius`: with „Teilung“ the points dividing the length
 * of the wall (along the arc on an arc wall) into equal parts, e.g. „Teilung 1/3“; with
 * „Abstand“ the points that far from either end, strictly between the ends, e.g. „Abstand
 * 1.20 m“ in `units`. It lies on the reference line, so a wall ending there is connected to
 * the body of that wall (T). `null` if there is none; of two equally near, the first in the
 * order of `walls` wins.
 */
function snapToSpecial(
  point: ProjectPoint,
  radius: number,
  walls: readonly SceneWall[],
  special: SpecialSnap,
  units: ProjectUnits,
): (ConnectedPoint & { readonly text: string }) | null {
  const points = walls.flatMap((wall) => {
    const length = wallLength(wall);
    if (!(length > 0)) {
      return [];
    }
    const alongs: { along: number; text: string }[] =
      special.kind === "division"
        ? Array.from({ length: special.parts - 1 }, (_, index) => ({
            along: ((index + 1) * length) / special.parts,
            text: `Teilung ${index + 1}/${special.parts}`,
          }))
        : special.metres < length
          ? [special.metres, length - special.metres].map((along) => ({
              along,
              text: specialSnapText(special, units),
            }))
          : [];
    return alongs.map(({ along, text }) => ({ wall, at: pointBeside(wall, along, 0), text }));
  });
  const nearest = nearestWithin(points, radius, ({ at }) => distanceTo(point, at));
  if (nearest === null) {
    return null;
  }
  return {
    point: toNanometres(nearest.at),
    connections: [],
    bodies: [nearest.wall.entityId],
    text: nearest.text,
  };
}

/**
 * The point on a long edge (Kante) of one of `walls` nearest to `point`, which lies outside
 * the body of that wall, strictly between its ends and within `radius` of the edge, on the
 * straight face or on the arc. It connects nothing: only „Messen“ snaps onto edges. Inside
 * the body nothing snaps onto an edge, so a click there still hits the wall. `null` if there
 * is none; of two edges equally near, the first in the order of `walls` wins.
 */
function snapToEdge(
  point: ProjectPoint,
  radius: number,
  walls: readonly SceneWall[],
): ConnectedPoint | null {
  const edges = walls.flatMap((wall) => {
    const { along, across, length } = alongAndAcross(wall, point);
    const [right, left] = facesAcrossAxis(wall);
    if (!(along > 0 && along < length) || (across > right && across < left)) {
      return [];
    }
    return [{ wall, along, across, face: across <= right ? right : left }];
  });
  const nearest = nearestWithin(edges, radius, ({ across, face }) => Math.abs(across - face));
  if (nearest === null) {
    return null;
  }
  return {
    point: toNanometres(pointBeside(nearest.wall, nearest.along, nearest.face)),
    connections: [],
  };
}

/**
 * (`x`, `y`) to 1e-9 m like the kernel, which keeps a point on a line within its tolerance;
 * `+ 0` turns −0 into 0.
 */
function toNanometres([x, y]: readonly [number, number]): ProjectPoint {
  return { x: Math.round(x * 1e9) / 1e9 + 0, y: Math.round(y * 1e9) / 1e9 + 0 };
}

/**
 * The middle of the reference line of one of `walls` nearest to `point`, within `radius`: of
 * the straight axis or of the arc. It lies on the reference line, so a wall ending there is
 * connected to the body of that wall (T). `null` if there is none; of two middles equally
 * near, the first in the order of `walls` wins.
 */
function snapToMidpoint(
  point: ProjectPoint,
  radius: number,
  walls: readonly SceneWall[],
): ConnectedPoint | null {
  const middles = walls.flatMap((wall) => {
    const length = wallLength(wall);
    return length > 0 ? [{ wall, middle: pointBeside(wall, length / 2, 0) }] : [];
  });
  const nearest = nearestWithin(middles, radius, ({ middle }) => distanceTo(point, middle));
  if (nearest === null) {
    return null;
  }
  return {
    point: toNanometres(nearest.middle),
    connections: [],
    bodies: [nearest.wall.entityId],
  };
}

/**
 * The centre (Zentrum) of the arc of the reference line of one of the arc walls of `walls`
 * nearest to `point`, within `radius`. It connects nothing. `null` if there is none;
 * straight walls have no centre; of two centres equally near, the first in the order of
 * `walls` wins.
 */
function snapToCenter(
  point: ProjectPoint,
  radius: number,
  walls: readonly SceneWall[],
): ConnectedPoint | null {
  const centres = walls.flatMap((wall) => {
    const arc = axisArc(wall);
    return arc === null ? [] : [[arc.centre.x, arc.centre.y] as const];
  });
  const nearest = nearestWithin(centres, radius, (centre) => distanceTo(point, centre));
  return nearest === null ? null : { point: toNanometres(nearest), connections: [] };
}

/**
 * The point of contact (Tangente) nearest to `point`, within `radius`, of a tangent from
 * `origin` to the arc of the reference line of one of the arc walls of `walls`: of the two
 * points where the tangents from `origin` touch the circle of the arc, those strictly between
 * the ends of the arc. It connects nothing. `null` without `origin`, with `origin` on or
 * inside every circle, or if there is none; straight walls have no tangent; of two points
 * equally near, the first in the order of `walls` wins.
 */
function snapToTangent(
  point: ProjectPoint,
  radius: number,
  walls: readonly SceneWall[],
  origin: ProjectPoint | undefined,
): ConnectedPoint | null {
  if (origin === undefined) {
    return null;
  }
  const touches = walls.flatMap((wall) => {
    const arc = axisArc(wall);
    if (arc === null) {
      return [];
    }
    const { centre } = arc;
    const distance = Math.hypot(origin.x - centre.x, origin.y - centre.y);
    if (!(distance > arc.radius)) {
      return [];
    }
    // Seen from the centre, the points of contact lie acos(r/d) to either side of the origin.
    const towards = Math.atan2(origin.y - centre.y, origin.x - centre.x);
    const aside = Math.acos(arc.radius / distance);
    return [towards - aside, towards + aside].flatMap((angle) => {
      const touch: [number, number] = [
        centre.x + arc.radius * Math.cos(angle),
        centre.y + arc.radius * Math.sin(angle),
      ];
      const { along, length } = alongAndAcross(wall, { x: touch[0], y: touch[1] });
      return along > 0 && along < length ? [touch] : [];
    });
  });
  const nearest = nearestWithin(touches, radius, (touch) => distanceTo(point, touch));
  return nearest === null ? null : { point: toNanometres(nearest), connections: [] };
}

/**
 * The point nearest to `point`, within `radius`, where the reference lines of two straight
 * walls of `walls` cross, both extended beyond their ends, even where the walls do not touch.
 * It connects nothing. `null` if there is none; parallel lines do not cross, arcs are left
 * out.
 */
function snapToIntersection(
  point: ProjectPoint,
  radius: number,
  walls: readonly SceneWall[],
): ConnectedPoint | null {
  const lines = walls.filter((wall) => axisArc(wall) === null && wallLength(wall) > 0);
  const crossings = lines.flatMap((wall, first) =>
    lines.slice(first + 1).flatMap((other) => {
      const crossing = lineCrossing(wall.axis, other.axis);
      return crossing === null ? [] : [crossing];
    }),
  );
  const nearest = nearestWithin(crossings, radius, (crossing) => distanceTo(point, crossing));
  return nearest === null ? null : { point: toNanometres(nearest), connections: [] };
}

/**
 * The foot of the perpendicular (Lot) from `origin` onto the reference line of one of `walls`
 * nearest to `point`, within `radius` and strictly between the ends of that wall: on a
 * straight wall the point of its axis nearest to `origin`, on an arc wall a point of the arc on
 * the line through its centre and `origin`. Connected there to the body of that wall (T), like
 * a point on the reference line. A foot on `origin` itself does not count. `null` without
 * `origin` or if there is none; of two equally near, the first in the order of `walls` wins.
 */
function snapToPerpendicular(
  point: ProjectPoint,
  radius: number,
  walls: readonly SceneWall[],
  origin: ProjectPoint | undefined,
): ConnectedPoint | null {
  if (origin === undefined) {
    return null;
  }
  const feet = walls.flatMap((wall) => {
    const { along, length } = alongAndAcross(wall, origin);
    const arc = axisArc(wall);
    // On a circle both points on the line through the centre are feet of a perpendicular.
    const stations =
      arc === null
        ? [along]
        : [along, (along + Math.PI * arc.radius) % (2 * Math.PI * arc.radius)];
    return stations
      .filter((station) => station > 0 && station < length)
      .map((station) => ({ wall, foot: pointBeside(wall, station, 0) }))
      .filter(({ foot }) => distanceTo(origin, foot) > 1e-9);
  });
  const nearest = nearestWithin(feet, radius, ({ foot }) => distanceTo(point, foot));
  if (nearest === null) {
    return null;
  }
  return {
    point: toNanometres(nearest.foot),
    connections: [],
    bodies: [nearest.wall.entityId],
  };
}

/**
 * Parallel within this sine of the angle between two lines, for the intersection snap and
 * for „Messen“ between two walls.
 */
export const PARALLEL_SINE = 1e-9;

/**
 * Where the straight lines through the points of `a` and of `b`, e.g. the axes of two walls,
 * extended without end, cross, as [x, y]; `null` for lines parallel within
 * {@link PARALLEL_SINE}.
 */
export function lineCrossing(a: PlanAxis, b: PlanAxis): [number, number] | null {
  const [[ax, ay], [aEndX, aEndY]] = a;
  const [[bx, by], [bEndX, bEndY]] = b;
  const [adx, ady] = [aEndX - ax, aEndY - ay];
  const [bdx, bdy] = [bEndX - bx, bEndY - by];
  const cross = adx * bdy - ady * bdx;
  if (Math.abs(cross) <= PARALLEL_SINE * Math.hypot(adx, ady) * Math.hypot(bdx, bdy)) {
    return null;
  }
  const share = ((bx - ax) * bdy - (by - ay) * bdx) / cross;
  return [ax + share * adx, ay + share * ady];
}

/**
 * A coordinate of a unit vector: within the rounding of `Math.cos` and `Math.sin` of 0 or
 * ±1 exactly, so that 90° points exactly along +y; `+ 0` turns −0 into 0.
 */
function exactUnit(value: number): number {
  if (Math.abs(value) < 1e-12) {
    return 0;
  }
  return (Math.abs(Math.abs(value) - 1) < 1e-12 ? Math.sign(value) : value) + 0;
}

/**
 * The directions of the angle list (Winkel-Liste) of the working environment, `angles` in
 * degrees counterclockwise from +x, each with its hint text, e.g. „30°“.
 */
function listDirections(angles: readonly number[]): AngleSnap[] {
  return angles.map((degrees) => {
    const radians = (degrees * Math.PI) / 180;
    return {
      direction: {
        x: exactUnit(Math.cos(radians)),
        y: exactUnit(Math.sin(radians)),
      },
      text: `${degrees}°`,
    };
  });
}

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
 * The angle snap (Winkel-Einrasten) with Shift: of the directions of the angle list `angles`
 * (see {@link listDirections}) and of the straight walls of `walls` (see
 * {@link wallDirections}), the one nearest to the direction from `origin` to `pointer`,
 * however far beside it, one of the angle list on a tie; and the pointer projected onto it,
 * its distance from `origin` rounded to millimetres. `null` for the pointer on `origin`.
 */
function snapToAngle(
  pointer: ProjectPoint,
  origin: ProjectPoint,
  angles: readonly number[],
  walls: readonly SceneWall[],
): { angle: AngleSnap; point: ProjectPoint } | null {
  const dx = pointer.x - origin.x;
  const dy = pointer.y - origin.y;
  if (dx === 0 && dy === 0) {
    return null;
  }
  const length = Math.hypot(dx, dy);
  // The nearest direction has the largest cosine; a later one wins only by more than the
  // rounding of a cosine, so a wall along a direction of the angle list ties and the list wins.
  let nearest: { angle: AngleSnap; along: number; cosine: number } | null = null;
  for (const angle of [...listDirections(angles), ...wallDirections(walls)]) {
    const along = dx * angle.direction.x + dy * angle.direction.y;
    const cosine = along / length;
    if (nearest === null || cosine > nearest.cosine + 1e-12) {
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

/** The line a direction snapped with Shift lies on: through `origin` along `direction`. */
interface SnappedLine {
  readonly origin: ProjectPoint;
  /** A unit vector. */
  readonly direction: ProjectPoint;
}

/**
 * Where `line` crosses the line `across` metres beside the reference line of `wall` towards
 * its left (0 for the reference line itself, a face for a long edge), strictly between the
 * ends of the wall, as [x, y]: on a straight wall at most one point, on an arc wall up to two.
 */
function crossingsBeside(line: SnappedLine, wall: SceneWall, across: number): [number, number][] {
  const length = wallLength(wall);
  if (!(length > 0)) {
    return [];
  }
  const { origin, direction } = line;
  const arc = axisArc(wall);
  let crossings: [number, number][];
  if (arc === null) {
    const crossing = lineCrossing(
      [
        [origin.x, origin.y],
        [origin.x + direction.x, origin.y + direction.y],
      ],
      [pointBeside(wall, 0, across), pointBeside(wall, length, across)],
    );
    crossings = crossing === null ? [] : [crossing];
  } else {
    // The circle through the line beside the arc: |origin + t·direction − centre| = radius.
    const [startX, startY] = pointBeside(wall, 0, across);
    const radius = Math.hypot(startX - arc.centre.x, startY - arc.centre.y);
    const [ox, oy] = [origin.x - arc.centre.x, origin.y - arc.centre.y];
    const half = ox * direction.x + oy * direction.y;
    const discriminant = half * half - (ox * ox + oy * oy - radius * radius);
    crossings =
      discriminant < 0
        ? []
        : [-1, 1].map((sign): [number, number] => {
            const t = -half + sign * Math.sqrt(discriminant);
            return [origin.x + t * direction.x, origin.y + t * direction.y];
          });
  }
  return crossings.filter(([x, y]) => {
    const { along } = alongAndAcross(wall, { x, y });
    return along > 0 && along < length;
  });
}

/**
 * With Shift, the point where `line` crosses the reference line of one of `walls`, between
 * its ends, nearest to `point` (the pointer projected onto `line`) within `radius`; connected
 * there to the body of that wall (T), like a point on the reference line. `null` if there is
 * none; of two equally near, the first in the order of `walls` wins.
 */
function crossReferenceLine(
  line: SnappedLine,
  point: ProjectPoint,
  radius: number,
  walls: readonly SceneWall[],
): ConnectedPoint | null {
  const crossings = walls.flatMap((wall) =>
    crossingsBeside(line, wall, 0).map((crossing) => ({ wall, crossing })),
  );
  const nearest = nearestWithin(crossings, radius, ({ crossing }) => distanceTo(point, crossing));
  if (nearest === null) {
    return null;
  }
  return {
    point: toNanometres(nearest.crossing),
    connections: [],
    bodies: [nearest.wall.entityId],
  };
}

/**
 * With Shift, for „Messen“, the point where `line` crosses a long edge of one of `walls`,
 * between its ends, nearest to `point` within `radius`. It connects nothing. `null` if there
 * is none.
 */
function crossEdge(
  line: SnappedLine,
  point: ProjectPoint,
  radius: number,
  walls: readonly SceneWall[],
): ConnectedPoint | null {
  const crossings = walls.flatMap((wall) =>
    facesAcrossAxis(wall).flatMap((face) => crossingsBeside(line, wall, face)),
  );
  const nearest = nearestWithin(crossings, radius, (crossing) => distanceTo(point, crossing));
  return nearest === null ? null : { point: toNanometres(nearest), connections: [] };
}

/**
 * A track line (Spurlinie): the line without end through `anchor` along `direction`, a unit
 * vector, with its hint text, e.g. „45° von Endpunkt“. Lines of the same `source` all pass
 * through one point, so their crossings do not count.
 */
interface TrackLine {
  readonly anchor: ProjectPoint;
  readonly direction: ProjectPoint;
  readonly text: string;
  readonly source: number;
}

/**
 * The track lines (Spurlinien) of `track` and `userOrigin`: from each kept point and from
 * the user origin, if set, one line per direction of the angle list `angles` (a direction
 * and its opposite are one line, the first in the list names it), e.g. „0° von Endpunkt“;
 * from the straight wall of `walls` the pointer last went over, the extension of its
 * reference line („Verlängerung“) and the perpendiculars at its ends („Senkrecht“).
 */
function trackLines(
  track: Track,
  userOrigin: ProjectPoint | null,
  angles: readonly number[],
  walls: readonly SceneWall[],
): TrackLine[] {
  const directions = listDirections(angles).filter(
    ({ direction }, index, all) =>
      !all
        .slice(0, index)
        .some(
          (earlier) =>
            Math.abs(earlier.direction.x * direction.y - earlier.direction.y * direction.x) <
            PARALLEL_SINE,
        ),
  );
  const sources = [
    ...track.points.map(({ point, snap }) => ({ point, name: SNAP_TEXTS[snap] })),
    ...(userOrigin === null ? [] : [{ point: userOrigin, name: SNAP_TEXTS.userOrigin }]),
  ];
  const lines: TrackLine[] = sources.flatMap(({ point, name }, source) =>
    directions.map(({ direction, text }) => ({
      anchor: point,
      direction,
      text: `${text} von ${name}`,
      source,
    })),
  );
  const wall = walls.find((candidate) => candidate.entityId === track.wall);
  if (wall !== undefined && axisArc(wall) === null) {
    const [[x, y], [endX, endY]] = wall.axis;
    const length = Math.hypot(endX - x, endY - y);
    if (length > 0) {
      const along = { x: exactUnit((endX - x) / length), y: exactUnit((endY - y) / length) };
      const across = { x: -along.y + 0, y: along.x };
      const source = sources.length;
      lines.push(
        { anchor: { x, y }, direction: along, text: "Verlängerung", source },
        { anchor: { x, y }, direction: across, text: "Senkrecht", source },
        { anchor: { x: endX, y: endY }, direction: across, text: "Senkrecht", source },
      );
    }
  }
  return lines;
}

/** The axis from `point` one metre along `direction`, for {@link lineCrossing}. */
function axisOf(point: ProjectPoint, direction: ProjectPoint): PlanAxis {
  return [
    [point.x, point.y],
    [point.x + direction.x, point.y + direction.y],
  ];
}

/**
 * The point on one of `lines` nearest to `point` within `radius`: `point` projected onto it,
 * its distance from the anchor rounded to millimetres; with `shifted`, the direction snapped
 * with Shift, the crossing of that direction with a track line instead. It connects nothing.
 * `null` if there is none; of two equally near, the first wins.
 */
function snapToTrackLine(
  point: ProjectPoint,
  radius: number,
  lines: readonly TrackLine[],
  shifted: SnappedLine | null,
): { point: ConnectedPoint; line: TrackLine } | null {
  if (shifted !== null) {
    const crossings = lines.flatMap((line) => {
      const crossing = lineCrossing(
        axisOf(shifted.origin, shifted.direction),
        axisOf(line.anchor, line.direction),
      );
      return crossing === null ? [] : [{ line, crossing }];
    });
    const nearest = nearestWithin(crossings, radius, ({ crossing }) => distanceTo(point, crossing));
    return nearest === null
      ? null
      : { point: { point: toNanometres(nearest.crossing), connections: [] }, line: nearest.line };
  }
  const nearest = nearestWithin(lines, radius, ({ anchor, direction }) =>
    Math.abs((point.x - anchor.x) * direction.y - (point.y - anchor.y) * direction.x),
  );
  if (nearest === null) {
    return null;
  }
  const { anchor, direction } = nearest;
  const along = roundToMillimetres(
    (point.x - anchor.x) * direction.x + (point.y - anchor.y) * direction.y,
  );
  return {
    point: {
      point: { x: anchor.x + direction.x * along + 0, y: anchor.y + direction.y * along + 0 },
      connections: [],
    },
    line: nearest,
  };
}

/**
 * The crossing of two of `lines` from different sources nearest to `point` within
 * `radius`, connected to nothing, and the two lines; `null` if there is none.
 */
function snapToTrackCrossing(
  point: ProjectPoint,
  radius: number,
  lines: readonly TrackLine[],
): { point: ConnectedPoint; lines: [TrackLine, TrackLine] } | null {
  const crossings = lines.flatMap((line, first) =>
    lines.slice(first + 1).flatMap((other) => {
      if (other.source === line.source) {
        return [];
      }
      const crossing = lineCrossing(
        axisOf(line.anchor, line.direction),
        axisOf(other.anchor, other.direction),
      );
      return crossing === null
        ? []
        : [{ crossing, lines: [line, other] as [TrackLine, TrackLine] }];
    }),
  );
  const nearest = nearestWithin(crossings, radius, ({ crossing }) => distanceTo(point, crossing));
  return nearest === null
    ? null
    : { point: { point: toNanometres(nearest.crossing), connections: [] }, lines: nearest.lines };
}

/**
 * With „Rasterfang“ on (`aids.environment.grid.snap`), the point of the construction grid
 * nearest to `point` within `radius`, on the finest lines the plan draws at `pixelsPerMetre`:
 * for `"gridPoint"` a crossing of two grid lines, for `"gridLine"` a point on a grid line.
 * With Shift (`line`), only where `line` crosses grid lines: for `"gridPoint"` such a
 * crossing that is a crossing of the grid too, for `"gridLine"` any. It connects nothing.
 * `null` if there is none, without a scale, or with „Rasterfang“ off.
 */
function snapToGrid(
  line: SnappedLine | null,
  point: ProjectPoint,
  radius: number,
  aids: InputAids,
  pixelsPerMetre: number | undefined,
  kind: "gridPoint" | "gridLine",
): ConnectedPoint | null {
  const { grid } = aids.environment;
  if (!grid.snap || pixelsPerMetre === undefined) {
    return null;
  }
  let snapped: ProjectPoint | null;
  if (line === null) {
    snapped =
      kind === "gridPoint"
        ? gridCrossingNear(point, radius, grid, pixelsPerMetre)
        : gridLineNear(point, radius, grid, pixelsPerMetre);
  } else {
    const crossing = gridLineCrossing(line, point, radius, grid, pixelsPerMetre);
    snapped =
      crossing !== null && (kind === "gridLine" || crossing.onCrossing) ? crossing.point : null;
  }
  return snapped === null ? null : { point: toNanometres([snapped.x, snapped.y]), connections: [] };
}

/** The hint text of the snap marker of each kind of snap (Fangart). */
export const SNAP_TEXTS: Readonly<Record<SnapKind, string>> = {
  endpoint: "Endpunkt",
  midpoint: "Mitte",
  center: "Zentrum",
  intersection: "Schnittpunkt",
  perpendicular: "Lot",
  tangent: "Tangente",
  referenceLine: "Auf Bezugslinie",
  edge: "Kante",
  userOrigin: "Benutzerursprung",
  division: "Teilung",
  distance: "Abstand",
  guideCrossing: "Schnitt zweier Spurlinien",
  guideLine: "Spurlinie",
  gridPoint: "Rasterpunkt",
  gridLine: "Rasterlinie",
};

/**
 * What a tool hands the drawing aid (Zeichenhilfe) for each pointer: the pointer of the
 * viewport, or a point typed in (see `usePointerField`), which has no scale, no Shift and no
 * Alt, so it keeps its direction.
 */
export interface DrawingAidInput {
  /**
   * The pointer of the viewport, moved or clicked, or a point typed in, in project
   * coordinates, with Shift (direction onto the angle list) and Alt (no snap to points) as
   * the viewport reports them.
   */
  readonly pointer: Pick<ViewportPointer, "point"> &
    Partial<Pick<ViewportPointer, "shift" | "alt" | "pixelsPerMetre">>;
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
   * The state of the input aids (Eingabehilfen) the workspace holds, which the tool hands on
   * unchanged; left out, {@link DEFAULT_INPUT_AIDS}. With the snap off (`snapping` false),
   * no point snaps: the point is the pointer to the millimetre, or with Shift on the snapped
   * direction, connected to nothing, without a snap marker. Shift takes the angle list
   * (Winkel-Liste) from `environment`.
   */
  readonly aids?: InputAids;
  /**
   * How near, in metres, the pointer must lie to a point or a line for it to snap there
   * (Fangradius); left out, the snap radius of the working environment
   * (`aids.environment.snapPixels`, Arbeitsumgebung) on the screen at the scale of the pointer,
   * none without one.
   */
  readonly snapRadius?: number;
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
   * The shapes the preview of the tool shows besides its own: the snap marker and the guide
   * line of the angle snap, if any, and with {@link live} the label at the point with its
   * text (`kind: "label"`).
   */
  readonly preview: readonly PreviewShape[];
  /** Length and angle from the origin to the point set; `null` without origin or units. */
  readonly live: LiveValues | null;
  /** The values of the tracker at the point set (see {@link TrackerValues}). */
  readonly tracker: TrackerValues;
}

/**
 * The values of the tracker (Tracker) at the point set, in metres and degrees: from the
 * origin its length, its angle counter-clockwise from +x in [0°, 360°) and its offset Δx, Δy,
 * each `null` without origin; and the point itself, X and Y, from the user origin
 * (Benutzerursprung) of the input aids, or the project zero point without one.
 */
export interface TrackerValues {
  readonly length: number | null;
  readonly angle: number | null;
  readonly dx: number | null;
  readonly dy: number | null;
  readonly x: number;
  readonly y: number;
}

/** The values of the tracker at `point`, from `origin` and from `userOrigin`. */
function trackerValues(
  point: ProjectPoint,
  origin: ProjectPoint | undefined,
  userOrigin: ProjectPoint | null,
): TrackerValues {
  const zero = userOrigin ?? { x: 0, y: 0 };
  const position = { x: point.x - zero.x + 0, y: point.y - zero.y + 0 };
  if (origin === undefined) {
    return { length: null, angle: null, dx: null, dy: null, ...position };
  }
  const dx = point.x - origin.x + 0;
  const dy = point.y - origin.y + 0;
  return { length: Math.hypot(dx, dy), angle: directionDegrees(dx, dy), dx, dy, ...position };
}

/**
 * Length and angle from `origin` to `point` in `units`: the angle counter-clockwise from +x
 * in [0°, 360°), 0° for no length, and one that is written as 360° is written as 0°.
 */
function liveValues(origin: ProjectPoint, point: ProjectPoint, units: ProjectUnits): LiveValues {
  const dx = point.x - origin.x;
  const dy = point.y - origin.y;
  const length = Math.hypot(dx, dy);
  const angle = directionDegrees(dx, dy);
  return {
    length,
    angle,
    text: `${lengthWithSymbol(length, units)} · ${directionText(angle, units)}°`,
  };
}

/**
 * The drawing aid (Zeichenhilfe), one for every tool that sets points: the point the pointer
 * of `input` sets among its walls. In this order it is a wall end it snaps to (see
 * {@link snapToWallEnd}), the user origin of `aids` (see {@link snapToUserOrigin}), the
 * middle of a wall (see {@link snapToMidpoint}), the centre of an arc wall (see
 * {@link snapToCenter}), a point of the special snap chosen in
 * `aids.specialSnap` (Teilung, Abstand; see {@link snapToSpecial}), with its own hint text,
 * e.g. „Teilung 1/3“, the crossing of two reference lines (see
 * {@link snapToIntersection}), with `origin` the foot of the perpendicular from there onto
 * a reference line (see {@link snapToPerpendicular}) or the point of contact of a tangent
 * from there to an arc wall (see {@link snapToTangent}), a point on a reference line it snaps to (see
 * {@link snapToReferenceLine}), with `edges` a point on a long edge outside the body
 * (see {@link snapToEdge}), the crossing of two track lines (Spurlinien) of `aids.track`
 * and the user origin (see {@link trackLines}, {@link snapToTrackCrossing}), a point on one
 * of them (see {@link snapToTrackLine}, shown as its guide line with its hint text, e.g.
 * „0° von Endpunkt“), with „Rasterfang“ on a crossing of the construction grid, then a
 * point on one of its lines (see {@link snapToGrid}), or else the pointer to the millimetre,
 * connected to nothing.
 * A snapped point comes with a snap marker in the preview, with the symbol of its kind and
 * its hint text ({@link SNAP_TEXTS}). With the snap to points off (`aids.snapping` false) or
 * Alt held, no point snaps.
 *
 * Without Shift the direction follows the pointer freely. With Shift and a point to go out
 * from (`origin`), the direction from there to the pointer snaps, however far beside, onto
 * the nearest direction of the angle list (`aids.environment.angles`, e.g. „30°“) or of a
 * straight wall or its perpendicular („parallel zu wall-003“), the angle list on a tie (see
 * {@link snapToAngle}); the preview shows a guide line along it through the point, with that
 * hint text. The pointer is then projected onto the direction, its distance to the
 * millimetre, and only points on the direction snap: the same kinds in the same order,
 * looked for around the projected pointer, where a line (reference line, edge) becomes its
 * crossing with the direction (see {@link crossReferenceLine}, {@link crossEdge}). Shift and
 * Alt together give the direction without any point. Shift does not depend on „Fang“.
 *
 * With an origin and units, the drawing aid also gives length and angle from the origin to
 * the point set ({@link DrawingAid.live}) and shows them in a label at that point. It always
 * gives the values of the tracker there ({@link DrawingAid.tracker}).
 */
export function drawingAid(input: DrawingAidInput): DrawingAid {
  const { origin, units, aids = DEFAULT_INPUT_AIDS } = input;
  const snapped = snappedAid(input);
  const aid = { ...snapped, tracker: trackerValues(snapped.point.point, origin, aids.userOrigin) };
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
function snappedAid(input: DrawingAidInput): Omit<DrawingAid, "tracker"> {
  const { pointer, walls, origin, aids = DEFAULT_INPUT_AIDS } = input;
  const { environment, track } = aids;
  const { point: at, pixelsPerMetre } = pointer;
  const radius =
    input.snapRadius ??
    (pixelsPerMetre === undefined ? 0 : environment.snapPixels / pixelsPerMetre);
  // With Shift, the direction first: then the points are looked for around the pointer
  // projected onto it, and lines snap where they cross it.
  const angled =
    pointer.shift === true && origin !== undefined
      ? snapToAngle(at, origin, environment.angles, walls)
      : null;
  const line: SnappedLine | null =
    angled === null || origin === undefined ? null : { origin, direction: angled.angle.direction };
  const around = angled?.point ?? at;
  const free: ConnectedPoint = {
    point: angled?.point ?? pointToMillimetres(at),
    connections: [],
  };
  // The track lines (Spurlinien); a track snap sets the guide lines it shows.
  const lines = trackLines(track, aids.userOrigin, environment.angles, walls);
  let trackGuides: PreviewShape[] = [];
  const guideOf = (trackLine: TrackLine, through: ProjectPoint): PreviewShape => ({
    kind: "guideLine",
    point: through,
    direction: trackLine.direction,
    text: trackLine.text,
  });
  const special = aids.specialSnap;
  // The kinds of snap in their order of precedence; the first that snaps wins. A kind may
  // bring its own hint text instead of its text in SNAP_TEXTS.
  const kinds: [SnapKind, () => (ConnectedPoint & { readonly text?: string }) | null][] = [
    ["endpoint", () => snapToWallEnd(around, radius, walls)],
    ["userOrigin", () => snapToUserOrigin(around, radius, aids.userOrigin)],
    ["midpoint", () => snapToMidpoint(around, radius, walls)],
    ["center", () => snapToCenter(around, radius, walls)],
    [
      special?.kind ?? "division",
      () =>
        special === null
          ? null
          : snapToSpecial(around, radius, walls, special, input.units ?? DEFAULT_UNITS),
    ],
    ["intersection", () => snapToIntersection(around, radius, walls)],
    ["perpendicular", () => snapToPerpendicular(around, radius, walls, origin)],
    ["tangent", () => snapToTangent(around, radius, walls, origin)],
    [
      "referenceLine",
      () =>
        line === null
          ? snapToReferenceLine(around, radius, walls)
          : crossReferenceLine(line, around, radius, walls),
    ],
    [
      "edge",
      () =>
        input.edges !== true
          ? null
          : line === null
            ? snapToEdge(around, radius, walls)
            : crossEdge(line, around, radius, walls),
    ],
    [
      "guideCrossing",
      () => {
        const crossing = snapToTrackCrossing(around, radius, lines);
        trackGuides = crossing?.lines.map((each) => guideOf(each, each.anchor)) ?? [];
        return crossing?.point ?? null;
      },
    ],
    [
      "guideLine",
      () => {
        const onLine = snapToTrackLine(around, radius, lines, line);
        trackGuides = onLine === null ? [] : [guideOf(onLine.line, onLine.point.point)];
        return onLine?.point ?? null;
      },
    ],
    ["gridPoint", () => snapToGrid(line, around, radius, aids, pixelsPerMetre, "gridPoint")],
    ["gridLine", () => snapToGrid(line, around, radius, aids, pixelsPerMetre, "gridLine")],
  ];
  const pointSnap = aids.snapping && pointer.alt !== true;
  let snapped: { snap: SnapKind; point: ConnectedPoint; text: string } | null = null;
  for (const [snap, snapTo] of pointSnap ? kinds : []) {
    const found = snapTo();
    if (found !== null) {
      const { text = SNAP_TEXTS[snap], ...point } = found;
      snapped = { snap, point, text };
      break;
    }
  }
  const point = snapped?.point ?? free;
  const preview: PreviewShape[] = [];
  // A point on a track line shows its guide line alone, a crossing of two its marker as well.
  if (snapped !== null && snapped.snap !== "guideLine") {
    const { snap, text } = snapped;
    preview.push({
      kind: "snapMarker",
      snap,
      point: point.point,
      text,
    });
  }
  if (snapped?.snap === "guideLine" || snapped?.snap === "guideCrossing") {
    preview.push(...trackGuides);
  }
  if (angled !== null) {
    const { angle } = angled;
    preview.push({
      kind: "guideLine",
      point: point.point,
      direction: angle.direction,
      text: angle.text,
    });
  }
  return {
    point,
    snap: snapped?.snap ?? null,
    angle: angled?.angle ?? null,
    preview,
    live: null,
  };
}
