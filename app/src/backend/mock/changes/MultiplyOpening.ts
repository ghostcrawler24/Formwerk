import type { MultiplyOpening, SceneOpening } from "../../BackendClient";
import { roundCoordinate } from "../../../plan/WallPlan";
import { idsOfCopies, undrawnCopies } from "../HostedCopies";
import { blockedBy, changedTo, invalid, type MockChange } from "../MockProject";
import { findOpening, lockErrors, openingParameters } from "../OpeningSettings";
import { inRecordOrder, openingEnds, openingsOf, overlapErrors } from "../Openings";

/**
 * „Öffnung multiplizieren“ (#339) like the core: `count` copies of the window or door along
 * its wall, copy `i` at `i` distances from its centre (rounded to 1e-9 m), each with the next
 * ID of its kind in the scene of its wall; they keep everything else of the original (and its
 * parameters). What sits in the original, at any depth, is copied into each copy (#639). An ID
 * that is no window or door, no copy and a distance that is not finite are the kernel's errors.
 * An original on a locked Layer and a copy that overlaps another opening (also another copy) or
 * does not touch its wall block the whole change in the kernel's wording; one that reaches
 * beyond it is allowed (ADR 0018).
 */
export function multiplyOpening({ entityId, count, distance }: MultiplyOpening): MockChange {
  return (state, numbers) => {
    const found = findOpening(state, entityId);
    if (found === null) {
      return invalid(`invalid change: ${entityId} is no window or door of the project`);
    }
    if (count === 0) {
      return invalid("invalid change: at least one copy of the opening must be made");
    }
    if (!Number.isFinite(distance)) {
      return invalid(
        `invalid change: the distance of the copies must be finite, not ${distance}`,
      );
    }
    const { opening, scene } = found;
    const errors = lockErrors(state, [[opening, openingParameters(state, entityId)?.layerRef]]);
    if (errors.length > 0) {
      return blockedBy(errors);
    }
    const wall = scene.walls.find((candidate) => candidate.entityId === opening.hostId);
    const ids = idsOfCopies(state, state, [entityId], count, numbers);
    const copies = ids.renamed.map((renamed, index): SceneOpening => {
      const centre = roundCoordinate(opening.centerDistance + (index + 1) * distance);
      return {
        ...opening,
        entityId: renamed.get(entityId)!,
        centerDistance: centre,
        ends: wall === undefined ? opening.ends : openingEnds(wall, centre, opening.width),
      };
    });
    const kept = openingsOf(scene);
    // Each pair once: every copy against the openings that were there and the copies before it.
    const overlaps = copies.flatMap((copy, index) =>
      overlapErrors(copy, [...kept, ...copies.slice(0, index)]),
    );
    const scenes = state.project.scenes.map((candidate) =>
      candidate === scene
        ? { ...candidate, openings: inRecordOrder([...kept, ...copies]) }
        : candidate,
    );
    if (overlaps.length > 0) {
      return blockedBy(overlaps, { ...state, project: { ...state.project, scenes } });
    }
    const parameters = new Map(state.parameters);
    const own = state.parameters.get(entityId);
    if (own !== undefined) {
      for (const copy of copies) {
        parameters.set(copy.entityId, own);
      }
    }
    const components = ids.renamed.flatMap((renamed) =>
      undrawnCopies(state, renamed, parameters),
    );
    return changedTo(
      {
        ...state,
        project: { ...state.project, scenes },
        parameters,
        ...(components.length === 0
          ? {}
          : { components: [...(state.components ?? []), ...components] }),
      },
      { numbers: ids.numbers },
    );
  };
}
