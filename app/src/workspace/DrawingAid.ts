import type { ProjectUnits, SceneWall, WallEndRef } from "../backend/BackendClient";
import {
  WALL_ENDS,
  alongAndAcross,
  axisArc,
  axisPoint,
  facesAcrossAxis,
  lineCrossing,
  pointBeside,
  roundCoordinate,
  wallLength,
  type PlanAxis,
} from "../plan/WallPlan";
import {
  PLANE_TOLERANCE,
  SNAP_TOLERANCE,
  cross,
  distance,
  distanceFromLine,
  type DirectedLine,
} from "../plan/Plane";
import type { PreviewShape, ProjectPoint, SnapKind, ViewportPointer } from "../viewport";
import { SNAP_LOOKS, type SnapLook } from "../viewport/SnapSymbols";
import { gridCrossingNear, gridLineCrossing, gridLineNear } from "./GridSnap";
import { DEFAULT_INPUT_AIDS, fromUserOrigin, type InputAids } from "./InputAids";
import { pointToMillimetres, roundToMillimetres } from "./Millimetres";
import { specialSnapText, type SpecialSnap } from "./SpecialSnap";
import type { Track } from "./Track";
import { DEFAULT_UNITS, directionDegrees, directionText, lengthWithSymbol } from "./Units";
import type { WorkEnvironment } from "./WorkEnvironment";

/*
 * The drawing aid (Zeichenhilfe) of M3.1, one for every tool that sets points: the snap to
 * points (Punktfang) onto wall ends, middles, crossings, reference lines and, for „Messen“,
 * long edges; with Shift the angle snap (Winkel-Einrasten) onto the angle list
 * (Winkel-Liste) and the walls, after Archicad (M3.2); and the live display (Live-Anzeige)
 * from the point a tool goes out from. The wall tool, „Verschieben“, „Ecke verschieben“,
 * „Wand teilen“, „Messen“ and the Eingabefeld am Zeiger (`PointerField.ts`) call
 * {@link drawingAid} only.
 */

/**
 * Within this, two coordinates of a unit vector or two cosines are the same: the rounding
 * of `Math.cos` and `Math.sin`.
 */
const UNIT_ROUNDING = 1e-12;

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
  return distance({ x, y }, point);
}

/**
 * Where the drawing aid looks for a snap point: within `radius` (Fangradius) of `point`, the
 * pointer, or with Shift the pointer projected onto `line`, the direction snapped; then a
 * snap point counts only on that line.
 */
interface SnapTarget {
  readonly point: ProjectPoint;
  readonly radius: number;
  readonly line: DirectedLine | null;
}

/**
 * Of `candidates`, the one whose point (`at`) is nearest to the point of `target`, within its
 * radius and, with Shift, on its line (within {@link SNAP_TOLERANCE}); `null` if there is
 * none. Of two equally near, the first wins.
 */
function nearestTo<T>(
  candidates: Iterable<T>,
  target: SnapTarget,
  at: (candidate: T) => readonly [number, number],
): T | null {
  const { point, radius, line } = target;
  return nearestWithin(candidates, radius, (candidate) => {
    const [x, y] = at(candidate);
    return line !== null && distanceFromLine(line, { x, y }) > SNAP_TOLERANCE
      ? null
      : distanceTo(point, [x, y]);
  });
}

/** A snap point `at` on the reference line of `wall`. */
interface PointOnWall {
  readonly wall: SceneWall;
  readonly at: readonly [number, number];
}

/** The point `at` on the reference line of `wall`, connected to its body (T). */
function onBody({ wall, at }: PointOnWall): ConnectedPoint {
  return { point: toNanometres(at), connections: [], bodies: [wall.entityId] };
}

/** The point `at`, connected to nothing. */
function unconnected(at: readonly [number, number]): ConnectedPoint {
  return { point: toNanometres(at), connections: [] };
}

/**
 * The wall end of `walls` nearest to the point of `target`: the end exactly, connected to
 * that end and the ends already connected to it; `null` if there is none. Of two ends
 * equally near, the first in the order of `walls` (start before end) wins.
 */
function snapToWallEnd(target: SnapTarget, walls: readonly SceneWall[]): ConnectedPoint | null {
  const ends = walls.flatMap((wall) => WALL_ENDS.map((end) => ({ wall, end })));
  const nearest = nearestTo(ends, target, ({ wall, end }) => axisPoint(wall.axis, end));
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
 * The user origin `userOrigin` (Benutzerursprung), if set and near the point of `target`,
 * connected to nothing; `null` otherwise.
 */
function snapToUserOrigin(
  target: SnapTarget,
  userOrigin: ProjectPoint | null,
): ConnectedPoint | null {
  const near =
    userOrigin !== null && nearestTo([userOrigin], target, ({ x, y }) => [x, y]) !== null;
  return near ? { point: userOrigin, connections: [] } : null;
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
  return nearest === null
    ? null
    : onBody({ wall: nearest.wall, at: pointBeside(nearest.wall, nearest.along, 0) });
}

/**
 * The point of the special snap `special` (Sonderfang) on the reference line of one of
 * `walls` nearest to the point of `target`: with „Teilung“ the points dividing the length
 * of the wall (along the arc on an arc wall) into equal parts, e.g. „Teilung 1/3“; with
 * „Abstand“ the points that far from either end, strictly between the ends, e.g. „Abstand
 * 1.20 m“ in `units`. It lies on the reference line, so a wall ending there is connected to
 * the body of that wall (T). `null` if there is none; of two equally near, the first in the
 * order of `walls` wins.
 */
function snapToSpecial(
  target: SnapTarget,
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
  const nearest = nearestTo(points, target, ({ at }) => at);
  return nearest === null ? null : { ...onBody(nearest), text: nearest.text };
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
  return nearest === null
    ? null
    : unconnected(pointBeside(nearest.wall, nearest.along, nearest.face));
}

/**
 * (`x`, `y`) to 1e-9 m ({@link PLANE_TOLERANCE}) like the kernel, which keeps a point on a
 * line within its tolerance; `+ 0` turns −0 into 0.
 */
function toNanometres([x, y]: readonly [number, number]): ProjectPoint {
  return { x: roundCoordinate(x), y: roundCoordinate(y) };
}

/**
 * The middle of the reference line of one of `walls` nearest to the point of `target`: of
 * the straight axis or of the arc. It lies on the reference line, so a wall ending there is
 * connected to the body of that wall (T). `null` if there is none; of two middles equally
 * near, the first in the order of `walls` wins.
 */
function snapToMidpoint(target: SnapTarget, walls: readonly SceneWall[]): ConnectedPoint | null {
  const middles = walls.flatMap((wall) => {
    const length = wallLength(wall);
    return length > 0 ? [{ wall, at: pointBeside(wall, length / 2, 0) }] : [];
  });
  const nearest = nearestTo(middles, target, ({ at }) => at);
  return nearest === null ? null : onBody(nearest);
}

/**
 * The centre (Zentrum) of the arc of the reference line of one of the arc walls of `walls`
 * nearest to the point of `target`. It connects nothing. `null` if there is none; straight
 * walls have no centre; of two centres equally near, the first in the order of `walls` wins.
 */
function snapToCenter(target: SnapTarget, walls: readonly SceneWall[]): ConnectedPoint | null {
  const centres = walls.flatMap((wall) => {
    const arc = axisArc(wall);
    return arc === null ? [] : [[arc.centre.x, arc.centre.y] as const];
  });
  const nearest = nearestTo(centres, target, (centre) => centre);
  return nearest === null ? null : unconnected(nearest);
}

/**
 * The point of contact (Tangente) nearest to the point of `target` of a tangent from
 * `origin` to the arc of the reference line of one of the arc walls of `walls`: of the two
 * points where the tangents from `origin` touch the circle of the arc, those strictly between
 * the ends of the arc. It connects nothing. `null` without `origin`, with `origin` on or
 * inside every circle, or if there is none; straight walls have no tangent; of two points
 * equally near, the first in the order of `walls` wins.
 */
function snapToTangent(
  target: SnapTarget,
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
    const toCentre = distance(origin, centre);
    if (!(toCentre > arc.radius)) {
      return [];
    }
    // Seen from the centre, the points of contact lie acos(r/d) to either side of the origin.
    const towards = Math.atan2(origin.y - centre.y, origin.x - centre.x);
    const aside = Math.acos(arc.radius / toCentre);
    return [towards - aside, towards + aside].flatMap((angle) => {
      const touch: [number, number] = [
        centre.x + arc.radius * Math.cos(angle),
        centre.y + arc.radius * Math.sin(angle),
      ];
      const { along, length } = alongAndAcross(wall, { x: touch[0], y: touch[1] });
      return along > 0 && along < length ? [touch] : [];
    });
  });
  const nearest = nearestTo(touches, target, (touch) => touch);
  return nearest === null ? null : unconnected(nearest);
}

/**
 * The point nearest to the point of `target` where the reference lines of two straight walls
 * of `walls` cross, both extended beyond their ends, even where the walls do not touch. It
 * connects nothing. `null` if there is none; parallel lines do not cross, arcs are left out.
 * Only the walls whose line reaches the snap circle are crossed with each other: a crossing
 * in the circle lies on both lines, so no other wall can give one.
 */
function snapToIntersection(
  target: SnapTarget,
  walls: readonly SceneWall[],
): ConnectedPoint | null {
  // A little further than the radius, for the rounding of a crossing on the circle.
  const reach = target.radius + SNAP_TOLERANCE;
  const lines = walls.filter(
    (wall) =>
      axisArc(wall) === null &&
      wallLength(wall) > 0 &&
      distanceFromAxis(wall, target.point) <= reach,
  );
  const crossings = lines.flatMap((wall, first) =>
    lines.slice(first + 1).flatMap((other) => {
      const crossing = lineCrossing(wall.axis, other.axis);
      return crossing === null ? [] : [crossing];
    }),
  );
  const nearest = nearestTo(crossings, target, (crossing) => crossing);
  return nearest === null ? null : unconnected(nearest);
}

/** The distance of `point` from the line through the axis of the straight `wall`. */
function distanceFromAxis({ axis: [[x, y], [endX, endY]] }: SceneWall, point: ProjectPoint): number {
  const length = Math.hypot(endX - x, endY - y);
  const direction = { x: (endX - x) / length, y: (endY - y) / length };
  return distanceFromLine({ origin: { x, y }, direction }, point);
}

/**
 * The foot of the perpendicular (Lot) from `origin` onto the reference line of one of `walls`
 * nearest to the point of `target`, strictly between the ends of that wall: on a straight
 * wall the point of its axis nearest to `origin`, on an arc wall a point of the arc on the
 * line through its centre and `origin`. Connected there to the body of that wall (T), like a
 * point on the reference line. A foot on `origin` itself does not count. `null` without
 * `origin` or if there is none; of two equally near, the first in the order of `walls` wins.
 */
function snapToPerpendicular(
  target: SnapTarget,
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
      .map((station) => ({ wall, at: pointBeside(wall, station, 0) }))
      .filter(({ at }) => distanceTo(origin, at) > PLANE_TOLERANCE);
  });
  const nearest = nearestTo(feet, target, ({ at }) => at);
  return nearest === null ? null : onBody(nearest);
}

/**
 * A coordinate of a unit vector: within the rounding of `Math.cos` and `Math.sin` of 0 or
 * ±1 exactly, so that 90° points exactly along +y; `+ 0` turns −0 into 0.
 */
function exactUnit(value: number): number {
  if (Math.abs(value) < UNIT_ROUNDING) {
    return 0;
  }
  return (Math.abs(Math.abs(value) - 1) < UNIT_ROUNDING ? Math.sign(value) : value) + 0;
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
    if (nearest === null || cosine > nearest.cosine + UNIT_ROUNDING) {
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

/** The axis from the origin of `line` one metre along it, for {@link lineCrossing}. */
function axisOf({ origin, direction }: DirectedLine): PlanAxis {
  return [
    [origin.x, origin.y],
    [origin.x + direction.x, origin.y + direction.y],
  ];
}

/**
 * Where `line` crosses the line `across` metres beside the reference line of `wall` towards
 * its left (0 for the reference line itself, a face for a long edge), strictly between the
 * ends of the wall, as [x, y]: on a straight wall at most one point, on an arc wall up to two.
 */
function crossingsBeside(
  line: DirectedLine,
  wall: SceneWall,
  across: number,
): [number, number][] {
  const length = wallLength(wall);
  if (!(length > 0)) {
    return [];
  }
  const { origin, direction } = line;
  const arc = axisArc(wall);
  let crossings: [number, number][];
  if (arc === null) {
    const crossing = lineCrossing(axisOf(line), [
      pointBeside(wall, 0, across),
      pointBeside(wall, length, across),
    ]);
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
 * its ends, nearest to the point of `target` (the pointer projected onto `line`); connected
 * there to the body of that wall (T), like a point on the reference line. `null` if there is
 * none; of two equally near, the first in the order of `walls` wins.
 */
function crossReferenceLine(
  line: DirectedLine,
  target: SnapTarget,
  walls: readonly SceneWall[],
): ConnectedPoint | null {
  const crossings = walls.flatMap((wall) =>
    crossingsBeside(line, wall, 0).map((at) => ({ wall, at })),
  );
  const nearest = nearestTo(crossings, target, ({ at }) => at);
  return nearest === null ? null : onBody(nearest);
}

/**
 * With Shift, for „Messen“, the point where `line` crosses a long edge of one of `walls`,
 * between its ends, nearest to the point of `target`. It connects nothing. `null` if there
 * is none.
 */
function crossEdge(
  line: DirectedLine,
  target: SnapTarget,
  walls: readonly SceneWall[],
): ConnectedPoint | null {
  const crossings = walls.flatMap((wall) =>
    facesAcrossAxis(wall).flatMap((face) => crossingsBeside(line, wall, face)),
  );
  const nearest = nearestTo(crossings, target, (crossing) => crossing);
  return nearest === null ? null : unconnected(nearest);
}

/**
 * A track line (Spurlinie): the line without end through `origin` along `direction`, a unit
 * vector, with its hint text, e.g. „45° von Endpunkt“. Lines of the same `source` all pass
 * through one point, so their crossings with each other do not count apart from it; a line
 * from a kept point or the user origin names it in `from`, e.g. „Rasterpunkt“.
 */
interface TrackLine extends DirectedLine {
  readonly text: string;
  readonly source: number;
  readonly from?: string;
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
            Math.abs(cross(earlier.direction, direction)) < PLANE_TOLERANCE,
        ),
  );
  const sources = [
    ...track.points.map(({ point, snap }) => ({ point, name: SNAPS[snap].name })),
    ...(userOrigin === null ? [] : [{ point: userOrigin, name: SNAPS.userOrigin.name }]),
  ];
  const lines: TrackLine[] = sources.flatMap(({ point, name }, source) =>
    directions.map(({ direction, text }) => ({
      origin: point,
      direction,
      text: `${text} von ${name}`,
      source,
      from: name,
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
        { origin: { x, y }, direction: along, text: "Verlängerung", source },
        { origin: { x, y }, direction: across, text: "Senkrecht", source },
        { origin: { x: endX, y: endY }, direction: across, text: "Senkrecht", source },
      );
    }
  }
  return lines;
}

/** The guide line in the preview that shows the track line `line` through `point`. */
function guideOf(line: TrackLine, point: ProjectPoint): PreviewShape {
  return { kind: "guideLine", point, direction: line.direction, text: line.text };
}

/**
 * A snap point a kind of snap finds, with its own hint text instead of its text in
 * {@link SNAPS}, if it brings one, and the guide lines it shows besides its marker.
 */
type Found = ConnectedPoint & {
  readonly text?: string;
  readonly guides?: readonly PreviewShape[];
};

/**
 * The point on one of `lines` nearest to the point of `target`: that point projected onto
 * it, its distance from the origin of the line rounded to millimetres; with Shift (the line
 * of `target`), the crossing of that direction with a track line instead. It connects
 * nothing, and it shows the guide line of its track line through it. `null` if there is
 * none; of two equally near, the first wins.
 */
function snapToTrackLine(target: SnapTarget, lines: readonly TrackLine[]): Found | null {
  if (target.line !== null) {
    const shifted = axisOf(target.line);
    const crossings = lines.flatMap((line) => {
      const crossing = lineCrossing(shifted, axisOf(line));
      return crossing === null ? [] : [{ line, crossing }];
    });
    const nearest = nearestTo(crossings, target, ({ crossing }) => crossing);
    if (nearest === null) {
      return null;
    }
    const point = unconnected(nearest.crossing);
    return { ...point, guides: [guideOf(nearest.line, point.point)] };
  }
  const { point: at, radius } = target;
  const nearest = nearestWithin(lines, radius, (line) => distanceFromLine(line, at));
  if (nearest === null) {
    return null;
  }
  const { origin, direction } = nearest;
  const along = roundToMillimetres(
    (at.x - origin.x) * direction.x + (at.y - origin.y) * direction.y,
  );
  const point = unconnected([origin.x + direction.x * along, origin.y + direction.y * along]);
  return { ...point, guides: [guideOf(nearest, point.point)] };
}

/**
 * The crossing of two of `lines` nearest to the point of `target`, connected to nothing: of
 * two from different sources, with the guide lines of both through their origins; or the
 * kept point (or user origin) the lines of one source go out from, where they all cross,
 * exactly on it, with its own hint text, e.g. „Rasterpunkt“ (Spec #114). `null` if there is
 * none.
 */
function snapToTrackCrossing(target: SnapTarget, lines: readonly TrackLine[]): Found | null {
  const crossings: {
    crossing: readonly [number, number];
    lines: readonly TrackLine[];
    text?: string;
  }[] = lines.flatMap((line, first) =>
    lines.slice(first + 1).flatMap((other) => {
      if (other.source === line.source) {
        return [];
      }
      const crossing = lineCrossing(axisOf(line), axisOf(other));
      return crossing === null ? [] : [{ crossing, lines: [line, other] }];
    }),
  );
  const origins = lines.filter(
    (line, index) =>
      line.from !== undefined &&
      lines.findIndex((earlier) => earlier.source === line.source) === index &&
      lines.some((other) => other !== line && other.source === line.source),
  );
  crossings.unshift(
    ...origins.map((line) => ({
      crossing: [line.origin.x, line.origin.y] as const,
      lines: [],
      text: line.from,
    })),
  );
  const nearest = nearestTo(crossings, target, ({ crossing }) => crossing);
  if (nearest === null) {
    return null;
  }
  const { crossing, text } = nearest;
  return {
    ...unconnected(crossing),
    ...(text === undefined ? {} : { text }),
    guides: nearest.lines.map((line) => guideOf(line, line.origin)),
  };
}

/**
 * The construction grid of `aids` to snap to at `pixelsPerMetre`, with „Rasterfang“ on
 * (`environment.grid.snap`); `null` with it off or without a scale.
 */
function snapGrid(aids: InputAids, pixelsPerMetre: number | undefined) {
  const { grid } = aids.environment;
  return grid.snap && pixelsPerMetre !== undefined ? { grid, pixelsPerMetre } : null;
}

/**
 * With „Rasterfang“ on, the crossing of two lines of the construction grid nearest to the
 * point of `target`, on the finest lines the plan draws at `pixelsPerMetre`; with Shift,
 * where the line of `target` crosses grid lines on such a crossing. It connects nothing.
 * `null` if there is none, without a scale, or with „Rasterfang“ off.
 */
function snapToGridPoint(
  target: SnapTarget,
  aids: InputAids,
  pixelsPerMetre: number | undefined,
): ConnectedPoint | null {
  const snap = snapGrid(aids, pixelsPerMetre);
  if (snap === null) {
    return null;
  }
  const { point, radius, line } = target;
  const { grid } = snap;
  let crossing: ProjectPoint | null;
  if (line === null) {
    crossing = gridCrossingNear(point, radius, grid, snap.pixelsPerMetre);
  } else {
    const onLine = gridLineCrossing(line, point, radius, grid, snap.pixelsPerMetre);
    crossing = onLine?.onCrossing === true ? onLine.point : null;
  }
  return crossing === null ? null : unconnected([crossing.x, crossing.y]);
}

/**
 * With „Rasterfang“ on, the point on a line of the construction grid nearest to the point
 * of `target`, on the finest lines the plan draws at `pixelsPerMetre`; with Shift, where the
 * line of `target` crosses a grid line. It connects nothing. `null` if there is none,
 * without a scale, or with „Rasterfang“ off.
 */
function snapToGridLine(
  target: SnapTarget,
  aids: InputAids,
  pixelsPerMetre: number | undefined,
): ConnectedPoint | null {
  const snap = snapGrid(aids, pixelsPerMetre);
  if (snap === null) {
    return null;
  }
  const { point, radius, line } = target;
  const { grid } = snap;
  const onLine =
    line === null
      ? gridLineNear(point, radius, grid, snap.pixelsPerMetre)
      : (gridLineCrossing(line, point, radius, grid, snap.pixelsPerMetre)?.point ?? null);
  return onLine === null ? null : unconnected([onLine.x, onLine.y]);
}

/**
 * What a kind of snap (Fangart) looks at to find its point for a pointer: where to look, the
 * walls, the point the tool goes out from, the input aids, the scale and units, whether the
 * long edges count (only „Messen“) and the track lines. Shift is in `target.line`.
 */
export interface SnapContext {
  readonly target: SnapTarget;
  readonly walls: readonly SceneWall[];
  readonly origin: ProjectPoint | undefined;
  readonly aids: InputAids;
  readonly pixelsPerMetre: number | undefined;
  readonly units: ProjectUnits | undefined;
  readonly edges: boolean;
  readonly trackLines: readonly TrackLine[];
}

/**
 * A kind of snap in full: how it is found (`find`, `null` if the pointer snaps to none of
 * its points), its symbol and its name (see {@link SnapLook}). The snap marker of the
 * viewport, the hint text of the drawing aid and the snap palette all read this table.
 */
export interface SnapEntry extends SnapLook {
  readonly find: (context: SnapContext) => Found | null;
}

/**
 * Every kind of snap with its look and how to find it. A new kind is an entry in
 * `SNAP_LOOKS` (name and symbol) and one here, and its place in {@link POINT_SNAPS} or
 * {@link GRID_SNAPS}.
 */
export const SNAPS: Readonly<Record<SnapKind, SnapEntry>> = {
  endpoint: { ...SNAP_LOOKS.endpoint, find: ({ target, walls }) => snapToWallEnd(target, walls) },
  userOrigin: {
    ...SNAP_LOOKS.userOrigin,
    find: ({ target, aids }) => snapToUserOrigin(target, aids.userOrigin),
  },
  midpoint: { ...SNAP_LOOKS.midpoint, find: ({ target, walls }) => snapToMidpoint(target, walls) },
  center: { ...SNAP_LOOKS.center, find: ({ target, walls }) => snapToCenter(target, walls) },
  division: {
    ...SNAP_LOOKS.division,
    find: ({ target, walls, aids, units }) =>
      aids.specialSnap?.kind === "division"
        ? snapToSpecial(target, walls, aids.specialSnap, units ?? DEFAULT_UNITS)
        : null,
  },
  distance: {
    ...SNAP_LOOKS.distance,
    find: ({ target, walls, aids, units }) =>
      aids.specialSnap?.kind === "distance"
        ? snapToSpecial(target, walls, aids.specialSnap, units ?? DEFAULT_UNITS)
        : null,
  },
  intersection: {
    ...SNAP_LOOKS.intersection,
    find: ({ target, walls }) => snapToIntersection(target, walls),
  },
  perpendicular: {
    ...SNAP_LOOKS.perpendicular,
    find: ({ target, walls, origin }) => snapToPerpendicular(target, walls, origin),
  },
  tangent: {
    ...SNAP_LOOKS.tangent,
    find: ({ target, walls, origin }) => snapToTangent(target, walls, origin),
  },
  referenceLine: {
    ...SNAP_LOOKS.referenceLine,
    find: ({ target, walls }) =>
      target.line === null
        ? snapToReferenceLine(target.point, target.radius, walls)
        : crossReferenceLine(target.line, target, walls),
  },
  edge: {
    ...SNAP_LOOKS.edge,
    find: ({ target, walls, edges }) =>
      !edges
        ? null
        : target.line === null
          ? snapToEdge(target.point, target.radius, walls)
          : crossEdge(target.line, target, walls),
  },
  guideCrossing: {
    ...SNAP_LOOKS.guideCrossing,
    find: ({ target, trackLines }) => snapToTrackCrossing(target, trackLines),
  },
  guideLine: {
    ...SNAP_LOOKS.guideLine,
    find: ({ target, trackLines }) => snapToTrackLine(target, trackLines),
  },
  gridPoint: {
    ...SNAP_LOOKS.gridPoint,
    find: ({ target, aids, pixelsPerMetre }) => snapToGridPoint(target, aids, pixelsPerMetre),
  },
  gridLine: {
    ...SNAP_LOOKS.gridLine,
    find: ({ target, aids, pixelsPerMetre }) => snapToGridLine(target, aids, pixelsPerMetre),
  },
  // The snaps of windows and doors are found along their wall (see `OpeningSnap.ts`), not by
  // the drawing aid, which has none of them.
  openingCentre: { ...SNAP_LOOKS.openingCentre, find: () => null },
  openingGap: { ...SNAP_LOOKS.openingGap, find: () => null },
  openingEdge: { ...SNAP_LOOKS.openingEdge, find: () => null },
  openingFlush: { ...SNAP_LOOKS.openingFlush, find: () => null },
};

/**
 * The kinds of snap to points in their order of precedence (Vorrang): the first that snaps
 * wins. They hang on the switch „Fang“ (see {@link snapsToPoints}).
 */
export const POINT_SNAPS: readonly SnapKind[] = [
  "endpoint",
  "userOrigin",
  "midpoint",
  "center",
  "division",
  "distance",
  "intersection",
  "perpendicular",
  "tangent",
  "referenceLine",
  "edge",
  "guideCrossing",
  "guideLine",
];

/** The kinds of snap to the grid, after the points; they have their own switch „Rasterfang“. */
export const GRID_SNAPS: readonly SnapKind[] = ["gridPoint", "gridLine"];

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
   * no point snaps but onto the grid with „Rasterfang“ on: the point is the pointer to the
   * millimetre, or with Shift on the snapped direction, connected to nothing, without a snap
   * marker. Shift takes the angle list (Winkel-Liste) from `environment`.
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
  const position = fromUserOrigin(point, userOrigin);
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
export function liveValues(
  origin: ProjectPoint,
  point: ProjectPoint,
  units: ProjectUnits,
): LiveValues {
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
 * Whether the pointer snaps to points (Punktfang), with the track lines and the special
 * snap: with the switch „Fang“ on (`aids.snapping`) and without Alt.
 */
export function snapsToPoints(aids: InputAids, pointer: { readonly alt?: boolean }): boolean {
  return aids.snapping && pointer.alt !== true;
}

/**
 * The snap radius (Fangradius) in metres: that of `environment` on the screen at
 * `pixelsPerMetre`; 0 without a scale.
 */
export function snapRadiusAt(
  environment: WorkEnvironment,
  pixelsPerMetre: number | undefined,
): number {
  return pixelsPerMetre !== undefined && pixelsPerMetre > 0
    ? environment.snapPixels / pixelsPerMetre
    : 0;
}

/**
 * The drawing aid (Zeichenhilfe), one for every tool that sets points: the point the pointer
 * of `input` sets among its walls. In this order it is a wall end it snaps to (see
 * {@link snapToWallEnd}), the user origin of `aids` (see {@link snapToUserOrigin}), the
 * middle of a wall (see {@link snapToMidpoint}), the centre of an arc wall (see
 * {@link snapToCenter}), a point of the special snap chosen in `aids.specialSnap` (Teilung,
 * Abstand; see {@link snapToSpecial}), with its own hint text, e.g. „Teilung 1/3“, the
 * crossing of two reference lines (see {@link snapToIntersection}), with `origin` the foot
 * of the perpendicular from there onto a reference line (see {@link snapToPerpendicular})
 * or the point of contact of a tangent from there to an arc wall (see
 * {@link snapToTangent}), a point on a reference line it snaps to (see
 * {@link snapToReferenceLine}), with `edges` a point on a long edge outside the body (see
 * {@link snapToEdge}), the crossing of two track lines (Spurlinien) of `aids.track` and the
 * user origin (see {@link trackLines}, {@link snapToTrackCrossing}), a point on one of them
 * (see {@link snapToTrackLine}, shown as its guide line with its hint text, e.g. „0° von
 * Endpunkt“), with „Rasterfang“ on a crossing of the construction grid, then a point on one
 * of its lines (see {@link snapToGridPoint}, {@link snapToGridLine}), or else the pointer to
 * the millimetre, connected to nothing.
 * A snapped point comes with a snap marker in the preview, with the symbol of its kind and
 * its hint text ({@link SNAPS}). With the snap to points off (`aids.snapping` false),
 * nothing up to the track lines snaps, only the grid with „Rasterfang“ on; with Alt held,
 * no point snaps at all (see {@link snapsToPoints}).
 *
 * Without Shift the direction follows the pointer freely. With Shift and a point to go out
 * from (`origin`), the direction from there to the pointer snaps, however far beside, onto
 * the nearest direction of the angle list (`aids.environment.angles`, e.g. „30°“) or of a
 * straight wall or its perpendicular („parallel zu wall-003“), the angle list on a tie (see
 * {@link snapToAngle}); the preview shows a guide line along it through the point, with that
 * hint text. The pointer is then projected onto the direction, its distance to the
 * millimetre, and only points on the direction snap: the same kinds in the same order, a
 * snap point only if it lies on the direction (within {@link SNAP_TOLERANCE}) and within the
 * snap radius of the projected pointer, a line (reference line, edge, track line, grid line)
 * where it crosses the direction (see {@link crossReferenceLine}, {@link crossEdge}). Beside
 * every one, the point is the projected pointer. Shift and Alt together give the direction
 * without any point. Shift does not depend on „Fang“.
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
  // With Shift, the direction first: then the points are looked for around the pointer
  // projected onto it, only on it, and lines snap where they cross it.
  const angled =
    pointer.shift === true && origin !== undefined
      ? snapToAngle(at, origin, environment.angles, walls)
      : null;
  const line: DirectedLine | null =
    angled === null || origin === undefined ? null : { origin, direction: angled.angle.direction };
  const target: SnapTarget = {
    point: angled?.point ?? at,
    radius: input.snapRadius ?? snapRadiusAt(environment, pixelsPerMetre),
    line,
  };
  const free: ConnectedPoint = {
    point: angled?.point ?? pointToMillimetres(at),
    connections: [],
  };
  const lines = trackLines(track, aids.userOrigin, environment.angles, walls);
  const context: SnapContext = {
    target,
    walls,
    origin,
    aids,
    pixelsPerMetre,
    units: input.units,
    edges: input.edges === true,
    trackLines: lines,
  };
  // The grid snap has its own switch („Rasterfang“), apart from „Fang“; Alt lifts it too.
  const kinds = [
    ...(snapsToPoints(aids, pointer) ? POINT_SNAPS : []),
    ...(pointer.alt === true ? [] : GRID_SNAPS),
  ];
  let snapped: {
    snap: SnapKind;
    point: ConnectedPoint;
    text: string;
    guides: readonly PreviewShape[];
  } | null = null;
  for (const snap of kinds) {
    const found = SNAPS[snap].find(context);
    if (found !== null) {
      const { text = SNAPS[snap].name, guides = [], ...point } = found;
      snapped = { snap, point, text, guides };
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
  preview.push(...(snapped?.guides ?? []));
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
