import type { ProjectState, SceneMesh, WallEndRef } from "../../BackendClient";
import { withoutConnections } from "../Connections";
import {
  changedTo,
  entityIdsOf,
  highestNumber,
  invalid,
  noChange,
  numberedId,
  type MockChange,
} from "../MockProject";

/**
 * „Auf Geschoss verschieben“ (`copy` false) of the walls `entityIds` to the one Storey in
 * `storeys`, or „Auf Geschoss kopieren“ (`copy` true) to each of `storeys`, with the
 * kernel's texts for what it cannot take. The axes stay; the meshes follow the elevation
 * of the new Storey. Moving dissolves the connections to walls that stay behind, in both
 * walls, and a wall on that Storey already stays, so moving everything to its own Storey
 * is no Undo Step. Copies get new IDs like the kernel's, Storey by Storey, and are
 * connected among themselves as their originals are. The mock has no Top Storeys.
 */
export function moveToStoreys(entityIds: string[], storeys: string[], copy: boolean): MockChange {
  return (state, numbers) => {
    const { project } = state;
    const sceneOf = (wallId: string) =>
      project.scenes.find((scene) => scene.walls.some((wall) => wall.entityId === wallId));
    const unknownWall = entityIds.find((id) => sceneOf(id) === undefined);
    const targets = storeys.map((id) => project.storeys.find((storey) => storey.id === id));
    const unknownStorey = storeys.find((_, index) => targets[index] === undefined);
    if (entityIds.length === 0) {
      return invalid(
        `invalid change: ${copy ? "copying" : "moving"} to a storey needs at least one 3D Object`,
      );
    }
    if (!copy && storeys.length !== 1) {
      return invalid("invalid change: moving to a storey needs exactly one storey");
    }
    if (copy && storeys.length === 0) {
      return invalid("invalid change: copying to storeys needs at least one storey");
    }
    if (unknownStorey !== undefined) {
      return invalid(`invalid change: there is no Storey ${unknownStorey}`);
    }
    if (unknownWall !== undefined) {
      return invalid(`invalid change: ${unknownWall} is no 3D Object of the project`);
    }

    const elevationOf = (storeyId: string) =>
      project.storeys.find((storey) => storey.id === storeyId)?.elevation ?? 0;
    const raised = (mesh: SceneMesh, by: number): SceneMesh => ({
      ...mesh,
      positions: mesh.positions.map((value, index) => (index % 3 === 2 ? value + by : value)),
    });
    if (!copy) {
      const target = storeys[0];
      const moving = entityIds.filter((id) => sceneOf(id)?.storeyId !== target);
      if (moving.length === 0) {
        // Like the kernel: a change that changes no file is no Undo Step.
        return noChange();
      }
      const isMoving = (wallId: string) => moving.includes(wallId);
      const goesAlong = (wallId: string) => entityIds.includes(wallId);
      const movedWalls = project.scenes.flatMap((scene) =>
        scene.walls
          .filter((wall) => isMoving(wall.entityId))
          .map((wall) => withoutConnections(wall, (partner) => !goesAlong(partner.wallId))),
      );
      const movedMeshes = project.scenes.flatMap((scene) =>
        scene.meshes
          .filter((mesh) => isMoving(mesh.entityId))
          .map((mesh) => raised(mesh, elevationOf(target) - elevationOf(scene.storeyId))),
      );
      const changed: ProjectState = {
        ...project,
        scenes: project.scenes.map((scene) => ({
          ...scene,
          walls: [
            ...scene.walls
              .filter((wall) => !isMoving(wall.entityId))
              .map((wall) =>
                goesAlong(wall.entityId)
                  ? wall
                  : withoutConnections(wall, (partner) => isMoving(partner.wallId)),
              ),
            ...(scene.storeyId === target ? movedWalls : []),
          ],
          meshes: [
            ...scene.meshes.filter((mesh) => !isMoving(mesh.entityId)),
            ...(scene.storeyId === target ? movedMeshes : []),
          ],
        })),
      };
      return changedTo({ ...state, project: changed });
    }

    let wallNumber = highestNumber(entityIdsOf(project), "wall", numbers.wall);
    const copies = storeys.map((target) => {
      const renamed = new Map(
        entityIds.map((id) => {
          wallNumber += 1;
          return [id, numberedId("wall", wallNumber)] as const;
        }),
      );
      const rename = (ends: WallEndRef[]) =>
        ends.flatMap(({ wallId, end }) => {
          const copied = renamed.get(wallId);
          return copied === undefined ? [] : [{ wallId: copied, end }];
        });
      const walls = entityIds.flatMap((id) => {
        const wall = sceneOf(id)?.walls.find((candidate) => candidate.entityId === id);
        return wall === undefined
          ? []
          : [
              {
                ...wall,
                entityId: renamed.get(id) ?? id,
                connections: {
                  start: rename(wall.connections.start),
                  end: rename(wall.connections.end),
                },
              },
            ];
      });
      const meshes = entityIds.flatMap((id) => {
        const scene = sceneOf(id);
        return (scene?.meshes ?? [])
          .filter((mesh) => mesh.entityId === id)
          .map((mesh) => ({
            ...raised(mesh, elevationOf(target) - elevationOf(scene?.storeyId ?? target)),
            entityId: renamed.get(id) ?? id,
          }));
      });
      return { target, walls, meshes };
    });
    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => {
        const here = copies.filter(({ target }) => target === scene.storeyId);
        return {
          ...scene,
          walls: [...scene.walls, ...here.flatMap(({ walls }) => walls)],
          meshes: [...scene.meshes, ...here.flatMap(({ meshes }) => meshes)],
        };
      }),
    };
    return changedTo({ ...state, project: changed }, { numbers: { wall: wallNumber } });
  };
}
