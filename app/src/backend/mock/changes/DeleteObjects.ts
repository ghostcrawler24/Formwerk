import { withoutConnections } from "../Connections";
import { undrawnNumbers } from "../HostedCopies";
import type { MockContent } from "../Meshes";
import {
  blockedBy,
  changedTo,
  entityIdsOf,
  highestNumber,
  invalid,
  type MockChange,
} from "../MockProject";
import { findPart, type MockPart } from "../PartDetails";
import { undrawnAmong } from "../Undrawn";
import { overrideNumber, withoutOverrides } from "../ViewOverrides";
import { partLockErrors } from "./PartPromotion";

/**
 * Deletes the walls, slabs, windows and doors `entityIds`, the components the mock knows (from
 * the scenes and the geometry hints), and those no scene draws (from the Bauteil-Liste), with
 * the kernel's texts for no ID and an unknown one. What sits in a deleted component goes with it
 * (#332), at any depth (#641), and so do the View Overrides of all that goes (#591); a deleted
 * window leaves its wall as it is. A promoted detail whose opening stays is taken back instead
 * (#647), which the notice says. Every deletion is accepted but that of a detail whose opening is
 * on a locked Layer.
 */
export function deleteObjects(entityIds: string[]): MockChange {
  return (state, numbers) => {
    const { project } = state;
    if (entityIds.length === 0) {
      return invalid("invalid change: nothing to delete: no ID given");
    }
    const undrawn = undrawnAmong(state.components).map(({ id }) => id);
    const known = new Set([...entityIdsOf(project), ...undrawn]);
    const unknown = entityIds.find((id) => !known.has(id));
    if (unknown !== undefined) {
      return invalid(`invalid change: cannot delete ${unknown}: no Project Entity has this ID`);
    }

    const deleted = new Set(entityIds);
    const hosted = [
      ...project.scenes.flatMap((scene) =>
        (scene.openings ?? []).map(({ entityId, hostId }) => ({ id: entityId, hostId })),
      ),
      ...(state.components ?? []),
    ];
    // Level by level, until none is added.
    for (let before = 0; before < deleted.size; ) {
      before = deleted.size;
      for (const { id, hostId } of hosted) {
        if (hostId != null && deleted.has(hostId)) {
          deleted.add(id);
        }
      }
    }
    // The View Overrides go with their component (#591).
    const changed: MockContent = {
      ...withoutOverrides(
        project,
        ({ entityId }) => entityId !== null && deleted.has(entityId),
      ),
      geometryHints: project.geometryHints.filter((hint) => !deleted.has(hint.entityId)),
      scenes: project.scenes.map((scene) => ({
        ...scene,
        meshes: scene.meshes.filter((mesh) => !deleted.has(mesh.entityId)),
        slabs: scene.slabs?.filter((slab) => !deleted.has(slab.entityId)),
        openings: scene.openings?.filter(({ entityId }) => !deleted.has(entityId)),
        // A wall connected to a deleted one loses that connection.
        walls: scene.walls
          .filter((wall) => !deleted.has(wall.entityId))
          .map((wall) => withoutConnections(wall, (partner) => deleted.has(partner.wallId))),
      })),
    };
    // Like id-counters.json: the number of a deleted component is not given out again.
    const drawn = entityIdsOf(project);
    const counted = {
      wall: highestNumber(drawn, "wall", numbers.wall),
      slab: highestNumber(drawn, "slab", numbers.slab),
      window: highestNumber(drawn, "window", numbers.window ?? 0),
      door: highestNumber(drawn, "door", numbers.door ?? 0),
      ...undrawnNumbers(state, numbers),
    };
    const components = state.components?.filter(({ id }) => !deleted.has(id));
    const next = {
      ...state,
      project: changed,
      ...(components === undefined ? {} : { components }),
    };
    // What a deleted detail had is still there at its opening (#647).
    const takenBack = [...new Set(entityIds)].flatMap((id) => {
      const part = findPart(state, id);
      return part === null || deleted.has(part.hostId) ? [] : [part];
    });
    // The kernel names the first of what changes on a locked Layer.
    const errors = takenBack.flatMap(({ id, hostId }) => partLockErrors(next, state, id, hostId));
    if (errors.length > 0) {
      return blockedBy(errors.slice(0, 1), next);
    }
    const override = overrideNumber(state, numbers.override);
    return changedTo(next, {
      numbers: { ...counted, override },
      notice: takenBackNotice(takenBack),
    });
  };
}

/** The core's notice that the deleted `parts` went back into their openings; `null` without any. */
function takenBackNotice(parts: readonly MockPart[]): string | null {
  if (parts.length === 0) {
    return null;
  }
  const named = parts.map(({ detail, hostId }) => `${detail.label} von ${hostId}`).join(", ");
  return parts.length === 1
    ? `Detail zurückgenommen statt gelöscht: ${named}. Seine Werte stehen wieder dort.`
    : `Details zurückgenommen statt gelöscht: ${named}. Ihre Werte stehen wieder dort.`;
}
