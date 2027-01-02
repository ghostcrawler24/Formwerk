import type { ProjectState } from "../../BackendClient";
import { withoutConnections } from "../Connections";
import { changedTo, invalid, type MockChange } from "../MockProject";
import { transformedSlab } from "../Slabs";
import { listedComponents } from "../Undrawn";

/**
 * „Verschieben“ of the walls and slabs `entityIds` by `offset`: their meshes and axes (a slab's
 * outline, #306) move along x and y; z stays. A connection to a wall that stays where it is dissolves, in both walls.
 * What sits in one of them goes along (see {@link listedComponents}).
 */
export function moveObjects(selected: string[], offset: [number, number]): MockChange {
  return (state) => {
    const { project } = state;
    const entityIds = listedComponents(state, selected, "moves");
    if (typeof entityIds === "string") {
      return invalid(entityIds);
    }
    // The kernel's invalid changes the UI can send, in its wording. The mock knows walls only
    // by their meshes, so it has neither Subblocks nor components without an axis.
    const shown = new Set(
      project.scenes.flatMap((scene) => scene.meshes.map((mesh) => mesh.entityId)),
    );
    const unknown = entityIds.find((id) => !shown.has(id));
    if (entityIds.length === 0) {
      return invalid("invalid change: moving needs at least one 3D Object");
    }
    if (unknown !== undefined) {
      return invalid(`invalid change: ${unknown} is no 3D Object of the project`);
    }

    // The meshes and axes of the walls move along x and y; z stays. A connection to a wall
    // that stays where it is dissolves, in both walls.
    const [dx, dy] = offset;
    const isMoved = (wallId: string) => entityIds.includes(wallId);
    const moved: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => ({
        ...scene,
        walls: scene.walls.map((wall) =>
          isMoved(wall.entityId)
            ? {
                ...withoutConnections(wall, (partner) => !isMoved(partner.wallId)),
                axis: [
                  [wall.axis[0][0] + dx, wall.axis[0][1] + dy],
                  [wall.axis[1][0] + dx, wall.axis[1][1] + dy],
                ],
              }
            : withoutConnections(wall, (partner) => isMoved(partner.wallId)),
        ),
        slabs: scene.slabs?.map((slab) =>
          isMoved(slab.entityId)
            ? transformedSlab(slab, { kind: "move", offset: [dx, dy] })
            : slab,
        ),
        meshes: scene.meshes.map((mesh) =>
          entityIds.includes(mesh.entityId)
            ? {
                ...mesh,
                positions: mesh.positions.map((value, index) =>
                  index % 3 === 0 ? value + dx : index % 3 === 1 ? value + dy : value,
                ),
              }
            : mesh,
        ),
      })),
    };
    return changedTo({ ...state, project: moved });
  };
}
