/*
 * Die Decke unter der Öffnung (#348) in the mock, like the kernel (`opening/slab_below.rs`):
 * with the height reference `slabTop` a door or window measures its height from the top of
 * the slab below it. Of the slabs in the scene of its wall whose outline holds the centre of the
 * opening in plan (not in a cut-out) and whose top there lies below the top of the wall, the one
 * whose top lies nearest the floor of the wall; without one the floor of the wall. A slab over
 * the room is no slab below the opening (#448). The mock slopes the top only by the first slope of a
 * slab without slope dividers, and it moves no opening when the slab below it changes.
 */

import type { ParameterValue, SceneSlab, SceneWall, StoreyScene } from "../BackendClient";
import { enclosesPoint, holds } from "../../plan/Polygon";
import { pointBeside, roundCoordinate } from "../../plan/WallPlan";
import type { MockProjectState } from "./MockProject";

/**
 * How far the reference of the height of an opening `centre` metres along its wall `wall` in
 * `scene` lies above the floor of the wall, like the kernel (`bottom_above_floor`): for
 * `slabTop` the top of the slab below it less the floor (without a slab 0), for `projectZero`
 * less the floor, for `storey` the elevation of the Storey less the floor (#302), else 0.
 */
export function referenceAboveFloor(
  state: MockProjectState,
  scene: StoreyScene,
  wall: SceneWall,
  centre: number,
  heightReference: ParameterValue | null | undefined,
): number {
  const floor = wallFloor(state, scene, wall);
  if (heightReference === "projectZero") {
    return roundCoordinate(-floor);
  }
  if (heightReference === "storey") {
    return roundCoordinate(storeyElevation(state, scene) - floor);
  }
  if (heightReference !== "slabTop") {
    return 0;
  }
  const point = pointBeside(wall, centre, 0);
  const wallTop = floor + wall.height;
  const tops = (scene.slabs ?? []).flatMap((slab) => {
    const top = slabTopAt(slab, point);
    return top === null || top >= wallTop ? [] : [top];
  });
  if (tops.length === 0) {
    return 0;
  }
  const nearest = tops.reduce((best, top) =>
    Math.abs(top - floor) < Math.abs(best - floor) ? top : best,
  );
  return roundCoordinate(nearest - floor);
}

/** The z of the floor of `wall` in `scene`: the elevation of its Storey plus its offset. */
function wallFloor(state: MockProjectState, scene: StoreyScene, wall: SceneWall): number {
  return (
    storeyElevation(state, scene) + Number(state.parameters.get(wall.entityId)?.baseOffset ?? 0)
  );
}

/** The elevation of the Storey of `scene`, the Base Storey of its walls in the mock. */
function storeyElevation(state: MockProjectState, scene: StoreyScene): number {
  return state.project.storeys.find((storey) => storey.id === scene.storeyId)?.elevation ?? 0;
}

/** The top of `slab` at `point` in plan, where its outline holds it; else `null`. */
function slabTopAt(slab: SceneSlab, point: [number, number]): number | null {
  if (
    !holds(slab.outline, point) ||
    (slab.cutouts ?? []).some((cutout) => enclosesPoint(cutout, point))
  ) {
    return null;
  }
  const slope = (slab.slopeDividers ?? []).length === 0 ? slab.slopes?.[0] : undefined;
  if (slope === undefined) {
    return slab.top;
  }
  const length = Math.hypot(slope.direction[0], slope.direction[1]);
  const along =
    ((point[0] - slope.start[0]) * slope.direction[0] +
      (point[1] - slope.start[1]) * slope.direction[1]) /
    length;
  return roundCoordinate(slab.top - slope.slope * along);
}
