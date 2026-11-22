import type { OpeningRehost, SceneOpening, SceneWall, WallSide } from "../../BackendClient";
import { roundCoordinate } from "../../../plan/WallPlan";
import { blockedBy, changedTo, invalid, noChange, type MockChange } from "../MockProject";
import { doorKind } from "../Doors";
import { findOpening, lockErrors, openingParameters } from "../OpeningSettings";
import { openingEnds, openingsOf, overlapErrors } from "../Openings";

/** Whether the axes of the walls `a` and `b` point against each other. */
function runOppositely(a: SceneWall, b: SceneWall): boolean {
  const [[ax, ay], [bx, by]] = [a.axis[0], a.axis[1]];
  const [[cx, cy], [dx, dy]] = [b.axis[0], b.axis[1]];
  return (bx - ax) * (dx - cx) + (by - ay) * (dy - cy) < 0;
}

/**
 * „In andere Wand verschieben“ (#338) like the core: the window or door goes into the wall
 * `hostRef` at the centre `centerDistance` (rounded to 1e-9 m), keeping ID and values. A wall
 * running the other way swaps the side of the window, so that outside stays outside. An ID
 * that is no window or door, a host that is no wall and a centre that is not finite are the
 * kernel's errors; the same host and centre is no change. A locked Layer, an overlap with an
 * opening of the new wall and not touching it block the change in the kernel's wording;
 * reaching beyond it is allowed (ADR 0018).
 */
export function rehostOpening({ entityId, hostRef, centerDistance }: OpeningRehost): MockChange {
  return (state) => {
    const found = findOpening(state, entityId);
    if (found === null) {
      return invalid(`invalid change: ${entityId} is no window or door of the project`);
    }
    const walls = state.project.scenes.flatMap((scene) => scene.walls);
    const target = walls.find((candidate) => candidate.entityId === hostRef);
    if (target === undefined) {
      return invalid(`invalid change: opening host ${hostRef} is no wall of the project`);
    }
    if (!Number.isFinite(centerDistance)) {
      return invalid(
        `invalid change: the centre of ${entityId} must be finite, not ${centerDistance}`,
      );
    }
    const centre = roundCoordinate(centerDistance);
    if (found.opening.hostId === hostRef && found.opening.centerDistance === centre) {
      return noChange();
    }
    const old = walls.find((candidate) => candidate.entityId === found.opening.hostId);
    const swap = old !== undefined && old !== target && runOppositely(old, target);
    const { exteriorSide, hingeSide, swingSide } = found.opening;
    const sliding = doorKind(openingParameters(state, entityId)) === "sliding";
    // The sides of a window, and the hinge side and swing side of a door (#335), swap.
    const swapped = (side: WallSide | null | undefined) =>
      swap && side !== undefined && side !== null ? (side === "left" ? "right" : "left") : side;
    const moved: SceneOpening = {
      ...found.opening,
      hostId: hostRef,
      centerDistance: centre,
      ends: openingEnds(target, centre, found.opening.width),
      exteriorSide: swapped(exteriorSide) ?? null,
      // A sliding door (#442) has no stored hinge side to swap.
      ...(hingeSide === undefined
        ? {}
        : { hingeSide: sliding ? hingeSide : swapped(hingeSide) }),
      ...(swingSide === undefined ? {} : { swingSide: swapped(swingSide) }),
    };
    const errors = lockErrors(state, [[moved, openingParameters(state, entityId)?.layerRef]]);
    const scenes = state.project.scenes.map((scene) => {
      const has = openingsOf(scene).some((opening) => opening.entityId === entityId);
      const isHome = scene.walls.some((wall) => wall.entityId === hostRef);
      if (!has && !isHome) {
        return scene;
      }
      const others = openingsOf(scene).filter((opening) => opening.entityId !== entityId);
      // The kernel lists them by file, `objects/<wall>/<id>.json`: by wall, then by ID.
      const listed = isHome ? [...others, moved] : others;
      return {
        ...scene,
        openings: listed.sort(
          (a, b) => a.hostId.localeCompare(b.hostId) || a.entityId.localeCompare(b.entityId),
        ),
      };
    });
    const home = scenes.find((scene) => scene.walls.some((wall) => wall.entityId === hostRef));
    for (const error of overlapErrors(moved, home === undefined ? [] : openingsOf(home))) {
      errors.push(error);
    }
    if (errors.length > 0) {
      return blockedBy(errors, { ...state, project: { ...state.project, scenes } });
    }
    // The direction of a sliding door (#442) is a side too; it stands among the values.
    const own = state.parameters.get(entityId);
    const slideTo = own?.slideTo;
    const parameters =
      swap && own !== undefined && (slideTo === "left" || slideTo === "right")
        ? new Map(state.parameters).set(entityId, { ...own, slideTo: slideTo === "left" ? "right" : "left" })
        : state.parameters;
    return changedTo({ ...state, project: { ...state.project, scenes }, parameters });
  };
}
