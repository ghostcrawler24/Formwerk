import type { ProjectState } from "../../BackendClient";
import { withoutConnections } from "../Connections";
import {
  changedTo,
  entityIdsOf,
  highestNumber,
  invalid,
  type MockChange,
} from "../MockProject";
import { undrawnAmong } from "../Undrawn";

/**
 * Deletes the walls, slabs, windows and doors `entityIds`, the components the mock knows (from
 * the scenes and the geometry hints), and those no scene draws (from the Bauteil-Liste), with
 * the kernel's texts for no ID and an unknown one. What sits in a deleted component goes with it
 * (#332), at any depth (#641); a deleted window leaves its wall as it is. Every deletion is
 * accepted.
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
    const changed: ProjectState = {
      ...project,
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
    // Like id-counters.json: the number of a deleted wall or window is not given out again.
    const wall = highestNumber(entityIdsOf(project), "wall", numbers.wall);
    const slab = highestNumber(entityIdsOf(project), "slab", numbers.slab);
    const window = highestNumber(entityIdsOf(project), "window", numbers.window ?? 0);
    const components = state.components?.filter(({ id }) => !deleted.has(id));
    const next = {
      ...state,
      project: changed,
      ...(components === undefined ? {} : { components }),
    };
    return changedTo(next, { numbers: { wall, slab, window } });
  };
}
