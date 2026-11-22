import type { OpeningMove, SceneOpening } from "../../BackendClient";
import { roundCoordinate } from "../../../plan/WallPlan";
import { blockedBy, changedTo, invalid, noChange, type MockChange } from "../MockProject";
import { findOpening, lockErrors, openingParameters } from "../OpeningSettings";
import { detachedErrors, openingEnds, openingsOf, overlapErrors } from "../Openings";

/**
 * „Öffnung verschieben“ (#337) like the core: the windows and doors `moves` get new centres
 * along their walls, rounded to 1e-9 m, in one change; nothing else of them changes. A move to
 * the centre an opening has is no change; no move, an ID that is no window or door and a
 * centre that is not finite are the kernel's errors. An opening on a locked Layer and one that
 * then overlaps another opening of its wall block the change in the kernel's wording; one that
 * no longer touches its wall is an error as well, one that reaches beyond it is allowed (ADR
 * 0018).
 */
export function moveOpenings(moves: OpeningMove[]): MockChange {
  return (state) => {
    if (moves.length === 0) {
      return invalid("invalid change: at least one opening must be moved");
    }
    const moved = new Map<string, SceneOpening>();
    for (const { entityId, centerDistance } of moves) {
      const found = findOpening(state, entityId);
      if (found === null) {
        return invalid(`invalid change: ${entityId} is no window or door of the project`);
      }
      if (!Number.isFinite(centerDistance)) {
        return invalid(
          `invalid change: the centre of ${entityId} must be finite, not ${centerDistance}`,
        );
      }
      const wall = state.project.scenes
        .flatMap((scene) => scene.walls)
        .find((candidate) => candidate.entityId === found.opening.hostId);
      const centre = roundCoordinate(centerDistance);
      moved.set(entityId, {
        ...found.opening,
        centerDistance: centre,
        ends: wall === undefined ? found.opening.ends : openingEnds(wall, centre, found.opening.width),
      });
    }
    const changes = [...moved.values()].filter(
      (opening) => findOpening(state, opening.entityId)?.opening.centerDistance !== opening.centerDistance,
    );
    if (changes.length === 0) {
      return noChange();
    }
    const errors = lockErrors(
      state,
      changes.map((opening) => [opening, openingParameters(state, opening.entityId)?.layerRef]),
    );
    const scenes = state.project.scenes.map((scene) =>
      scene.openings === undefined || scene.openings === null
        ? scene
        : {
            ...scene,
            openings: scene.openings.map((opening) => moved.get(opening.entityId) ?? opening),
          },
    );
    // Each pair once, also of two openings that both move.
    for (const opening of changes) {
      const scene = scenes.find((candidate) => openingsOf(candidate).includes(opening));
      for (const error of overlapErrors(opening, scene === undefined ? [] : openingsOf(scene))) {
        if (!errors.some(({ message }) => message === error.message)) {
          errors.push(error);
        }
      }
    }
    const next = { ...state, project: { ...state.project, scenes } };
    if (errors.length > 0) {
      // The kernel names every new error of the change, an opening that no longer touches its
      // wall (ADR 0018) after the overlaps.
      const known = new Set(detachedErrors(state).map(({ message }) => message));
      for (const error of detachedErrors(next)) {
        if (!known.has(error.message) && !errors.some(({ message }) => message === error.message)) {
          errors.push(error);
        }
      }
      return blockedBy(errors, next);
    }
    return changedTo({ ...state, project: { ...state.project, scenes } });
  };
}
