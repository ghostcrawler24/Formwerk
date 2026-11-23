import type { SceneOpening } from "../../BackendClient";
import type { SceneWall } from "../../bindings";
import { roundCoordinate, wallLength } from "../../../plan/WallPlan";
import { blockedBy, changedTo, invalid, noChange, type MockChange } from "../MockProject";
import { findOpening, lockErrors, openingParameters } from "../OpeningSettings";
import { openingEnds, openingsOf, overlapErrors } from "../Openings";
import { fittedWithPocket, pocketLeaf, type MockPocketLeaf } from "../Pockets";

/**
 * „In Wand einpassen“ (#347) like the core: each window or door of `entityIds` that reaches
 * beyond its wall is shifted into it (its centre into the wall, its height above the floor
 * into the height of the wall) and is shrunk only where it is wider or taller than the wall,
 * to the wall, round its middle. One that fits stays as it is; if none changes, there is no
 * change. No ID and an ID that is no window or door are the kernel's errors. An opening on a
 * locked Layer and one that then overlaps another opening of its wall block the change in the
 * kernel's wording. A pocket door is fitted together with its pocket (#443).
 */
export function fitOpenings(entityIds: string[]): MockChange {
  return (state) => {
    if (entityIds.length === 0) {
      return invalid("invalid change: at least one opening must be fitted into its wall");
    }
    const fitted = new Map<string, SceneOpening>();
    for (const entityId of entityIds) {
      const found = findOpening(state, entityId);
      if (found === null) {
        return invalid(`invalid change: ${entityId} is no window or door of the project`);
      }
      const wall = found.scene.walls.find((candidate) => candidate.entityId === found.opening.hostId);
      if (wall === undefined) {
        return invalid(`invalid change: ${entityId} and its wall cannot be read to fit it into the wall`);
      }
      const { opening } = found;
      const next = fittedOpening(opening, wall, pocketLeaf(openingParameters(state, entityId)));
      if (next !== opening) {
        fitted.set(entityId, next);
      }
    }
    if (fitted.size === 0) {
      return noChange();
    }
    const errors = lockErrors(
      state,
      [...fitted.values()].map((opening) => [opening, openingParameters(state, opening.entityId)?.layerRef]),
    );
    const scenes = state.project.scenes.map((scene) =>
      scene.openings === undefined || scene.openings === null
        ? scene
        : {
            ...scene,
            openings: scene.openings.map((opening) => fitted.get(opening.entityId) ?? opening),
          },
    );
    // Each pair once, also of two openings that are both fitted.
    for (const opening of fitted.values()) {
      const scene = scenes.find((candidate) => openingsOf(candidate).includes(opening));
      for (const error of overlapErrors(opening, scene === undefined ? [] : openingsOf(scene))) {
        if (!errors.some(({ message }) => message === error.message)) {
          errors.push(error);
        }
      }
    }
    if (errors.length > 0) {
      return blockedBy(errors);
    }
    return changedTo({ ...state, project: { ...state.project, scenes } });
  };
}

/**
 * `opening` fitted into `wall` (its centre into the length, its height above the floor into
 * the height, shrunk only where it is larger), with its new ends; `opening` itself if it fits.
 * The merge (#369) fits an opening of its result with it.
 */
export function fittedOpening(
  opening: SceneOpening,
  wall: SceneWall,
  pocket?: MockPocketLeaf,
): SceneOpening {
  // A pocket door is fitted with its pocket (#443).
  const [centre, width] =
    (pocket === undefined ? undefined : fittedWithPocket(opening, pocket, wallLength(wall))) ??
    fittedInto(opening.centerDistance, opening.width, wallLength(wall));
  const [middle, height] = fittedInto(
    (opening.bottom + opening.top) / 2,
    opening.top - opening.bottom,
    wall.height,
  );
  const next: SceneOpening = {
    ...opening,
    centerDistance: roundCoordinate(centre),
    width: roundCoordinate(width),
    bottom: roundCoordinate(middle - height / 2),
    top: roundCoordinate(middle + height / 2),
  };
  if (
    next.centerDistance === opening.centerDistance &&
    next.width === opening.width &&
    next.bottom === opening.bottom &&
    next.top === opening.top
  ) {
    return opening;
  }
  return { ...next, ends: openingEnds(wall, next.centerDistance, next.width) };
}

/**
 * The middle and the extent of a span of `extent` round `middle` brought into `0 ..= limit`:
 * shifted if it is shorter than `limit`, else as long as it and round its middle.
 */
function fittedInto(middle: number, extent: number, limit: number): [number, number] {
  return extent >= limit
    ? [limit / 2, limit]
    : [Math.min(Math.max(middle, extent / 2), limit - extent / 2), extent];
}
