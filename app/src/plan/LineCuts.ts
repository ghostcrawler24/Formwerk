import { PLANE_TOLERANCE, circleLineCrossings, lineCrossing } from "./Plane";
import {
  alongAndAcross,
  axisArc,
  axisLength,
  pointBeside,
  roundCoordinate as rounded,
  wallLength,
  type PlanLine,
} from "./WallPlan";

/**
 * Where the infinite line through `from` and `to` crosses the reference line of `wall`
 * strictly between its ends, as „Teilen“ cuts it in the Project Kernel (`split_objects.rs`):
 * how far along it from its start, in increasing order. A straight axis is crossed at most
 * once, none if the line runs parallel to it; an arc where the line crosses its circle on the
 * arc, none if it only touches. Two same points cross nowhere.
 */
export function lineCuts(
  wall: PlanLine,
  from: readonly [number, number],
  to: readonly [number, number],
): number[] {
  const [start, stop] = [
    { x: from[0], y: from[1] },
    { x: to[0], y: to[1] },
  ];
  const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
  const length = Math.hypot(dx, dy);
  if (!(length > 0)) {
    return [];
  }
  const unit = [dx / length, dy / length];
  const wallLong = wallLength(wall);
  const arc = axisArc(wall);
  let alongs: number[];
  if (arc === null) {
    const [[startX, startY], [endX, endY]] = wall.axis;
    const crossing = lineCrossing(
      [start, stop],
      [
        { x: startX, y: startY },
        { x: endX, y: endY },
      ],
    );
    alongs = crossing === null ? [] : [crossing.alongOther * axisLength(wall.axis)];
  } else {
    alongs = circleLineCrossings(arc, start, stop)
      .map(
        (at) =>
          alongAndAcross(wall, { x: from[0] + at * unit[0], y: from[1] + at * unit[1] }).along,
      )
      .filter((along) => along > 0 && along < wallLong)
      .sort((a, b) => a - b);
  }
  const cuts: number[] = [];
  for (const along of alongs) {
    const inside = rounded(along) > PLANE_TOLERANCE && rounded(wallLong - along) > PLANE_TOLERANCE;
    const last = cuts.at(-1);
    if (inside && (last === undefined || rounded(along - last) > PLANE_TOLERANCE)) {
      cuts.push(along);
    }
  }
  return cuts;
}

/**
 * The parts of `wall` cut at `cuts` (from {@link lineCuts}), from its start to its end: each
 * with its axis between its cut points, rounded to 1e-9 m like the kernel, and on an arc its
 * share of the arc angle. Without cuts, the wall itself.
 */
export function wallParts(wall: PlanLine, cuts: readonly number[]): PlanLine[] {
  const length = wallLength(wall);
  const points = cuts.map((along): [number, number] => {
    const [x, y] = pointBeside(wall, along, 0);
    return [rounded(x), rounded(y)];
  });
  const ends = [wall.axis[0], ...points, wall.axis[1]];
  const boundaries = [0, ...cuts, length];
  const arcAngle = wall.arcAngle ?? 0;
  return ends.slice(1).map((end, index) => {
    const axis: PlanLine["axis"] = [ends[index], end];
    return arcAngle === 0
      ? { axis }
      : {
          axis,
          arcAngle: rounded((arcAngle * (boundaries[index + 1] - boundaries[index])) / length),
        };
  });
}
