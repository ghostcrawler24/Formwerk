import { axisArc, axisLength, pointBeside, alongAndAcross, wallLength, type PlanLine } from "./WallPlan";

/**
 * Within this, in metres, a cut lies on an end of the reference line or on another cut and
 * counts as none, and the parallel sine of a straight axis, as in the Project Kernel
 * (`CONNECTION_TOLERANCE` and `PARALLEL_SINE` in `crates/project-kernel/src/split_objects.rs`);
 * change both together.
 */
const CUT_TOLERANCE = 1e-9;

/** `metres` rounded to 1e-9 m like the kernel, without −0. */
function rounded(metres: number): number {
  return Math.round(metres * 1e9) / 1e9 + 0;
}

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
    const axisLong = axisLength(wall.axis);
    const direction = [(endX - startX) / axisLong, (endY - startY) / axisLong];
    const sine = unit[0] * direction[1] - unit[1] * direction[0];
    const offset = [from[0] - startX, from[1] - startY];
    alongs =
      Math.abs(sine) <= CUT_TOLERANCE ? [] : [(unit[0] * offset[1] - unit[1] * offset[0]) / sine];
  } else {
    const toCentre = [arc.centre.x - from[0], arc.centre.y - from[1]];
    const foot = toCentre[0] * unit[0] + toCentre[1] * unit[1];
    const beside = unit[0] * toCentre[1] - unit[1] * toCentre[0];
    const halfChordSquared = arc.radius * arc.radius - beside * beside;
    alongs =
      halfChordSquared > 0
        ? [foot - Math.sqrt(halfChordSquared), foot + Math.sqrt(halfChordSquared)]
            .map(
              (at) =>
                alongAndAcross(wall, { x: from[0] + at * unit[0], y: from[1] + at * unit[1] })
                  .along,
            )
            .filter((along) => along > 0 && along < wallLong)
            .sort((a, b) => a - b)
        : [];
  }
  const cuts: number[] = [];
  for (const along of alongs) {
    const inside = rounded(along) > CUT_TOLERANCE && rounded(wallLong - along) > CUT_TOLERANCE;
    const last = cuts.at(-1);
    if (inside && (last === undefined || rounded(along - last) > CUT_TOLERANCE)) {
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
