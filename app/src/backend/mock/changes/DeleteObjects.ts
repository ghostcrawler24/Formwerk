import type { ProjectState } from "../../BackendClient";
import { withoutConnections } from "../Connections";
import {
  changedTo,
  entityIdsOf,
  highestNumber,
  invalid,
  type MockChange,
} from "../MockProject";

/**
 * Deletes the walls and slabs `entityIds`, the components the mock knows (from the scenes and the
 * geometry hints), with the kernel's texts for no ID and an unknown one. It has no files,
 * so nothing sits in a wall, and every deletion is accepted.
 */
export function deleteObjects(entityIds: string[]): MockChange {
  return (state, numbers) => {
    const { project } = state;
    if (entityIds.length === 0) {
      return invalid("invalid change: nothing to delete: no ID given");
    }
    const known = new Set(entityIdsOf(project));
    const unknown = entityIds.find((id) => !known.has(id));
    if (unknown !== undefined) {
      return invalid(`invalid change: cannot delete ${unknown}: no Project Entity has this ID`);
    }

    const deleted = new Set(entityIds);
    const changed: ProjectState = {
      ...project,
      geometryHints: project.geometryHints.filter((hint) => !deleted.has(hint.entityId)),
      scenes: project.scenes.map((scene) => ({
        ...scene,
        meshes: scene.meshes.filter((mesh) => !deleted.has(mesh.entityId)),
        slabs: scene.slabs?.filter((slab) => !deleted.has(slab.entityId)),
        // A wall connected to a deleted one loses that connection.
        walls: scene.walls
          .filter((wall) => !deleted.has(wall.entityId))
          .map((wall) => withoutConnections(wall, (partner) => deleted.has(partner.wallId))),
      })),
    };
    // Like id-counters.json: the number of a deleted wall is not given out again.
    const wall = highestNumber(entityIdsOf(project), "wall", numbers.wall);
    const slab = highestNumber(entityIdsOf(project), "slab", numbers.slab);
    return changedTo({ ...state, project: changed }, { numbers: { wall, slab } });
  };
}
