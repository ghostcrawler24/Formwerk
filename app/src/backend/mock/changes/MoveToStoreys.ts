import type { ProjectState, SceneSlab, WallEndRef } from "../../BackendClient";
import { withoutConnections } from "../Connections";
import { idForm } from "../Ids";
import type { MockMesh } from "../Meshes";
import { slabsOf } from "../Slabs";
import {
  changedTo,
  entityIdsOf,
  highestNumber,
  invalid,
  noChange,
  numberedId,
  type MockChange,
  type MockProjectState,
} from "../MockProject";
import { undrawnAmong } from "../Undrawn";
import { withOffsetsOf } from "../WallParameters";

/**
 * „Auf Geschoss verschieben“ (`copy` false) of the walls `entityIds` to the one Storey in
 * `storeys`, or „Auf Geschoss kopieren“ (`copy` true) to each of `storeys`, with the
 * kernel's texts for what it cannot take. The axes stay; the meshes follow the elevation
 * of the new Storey. Moving dissolves the connections to walls that stay behind, in both
 * walls, and a wall on that Storey already stays, so moving everything to its own Storey
 * is no Undo Step. Copies get new IDs like the kernel's, Storey by Storey, and are
 * connected among themselves as their originals are. A component no scene draws goes to the
 * Storey in the Bauteil-Liste. The mock has no Top Storeys.
 */
export function moveToStoreys(entityIds: string[], storeys: string[], copy: boolean): MockChange {
  return (state, numbers) => {
    const { project } = state;
    // The scene of a wall or a slab (#306).
    const sceneOf = (wallId: string) =>
      project.scenes.find(
        (scene) =>
          scene.walls.some((wall) => wall.entityId === wallId) ||
          slabsOf(scene).some((slab) => slab.entityId === wallId),
      );
    const undrawn = new Map(undrawnAmong(state.components).map((entry) => [entry.id, entry]));
    const storeyOf = (id: string) => sceneOf(id)?.storeyId ?? undrawn.get(id)?.storeyId;
    const unknownWall = entityIds.find((id) => sceneOf(id) === undefined && !undrawn.has(id));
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
    const raised = (mesh: MockMesh, by: number): MockMesh => ({
      ...mesh,
      positions: mesh.positions.map((value, index) => (index % 3 === 2 ? value + by : value)),
    });
    if (!copy) {
      const target = storeys[0];
      const moving = entityIds.filter((id) => storeyOf(id) !== target);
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
      const movedSlabs = project.scenes.flatMap((scene) =>
        slabsOf(scene)
          .filter((slab) => isMoving(slab.entityId))
          .map((slab): SceneSlab => ({
            ...slab,
            top: slab.top + elevationOf(target) - elevationOf(scene.storeyId),
          })),
      );
      const changed: ProjectState = {
        ...project,
        scenes: project.scenes.map((scene) => ({
          ...scene,
          ...(scene.slabs === undefined || scene.slabs === null
            ? {}
            : {
                slabs: [
                  ...scene.slabs.filter((slab) => !isMoving(slab.entityId)),
                  ...(scene.storeyId === target ? movedSlabs : []),
                ],
              }),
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
      const components = state.components?.map((entry) =>
        isMoving(entry.id) ? { ...entry, storeyId: target } : entry,
      );
      return changedTo({
        ...state,
        project: changed,
        ...(components === undefined ? {} : { components }),
      });
    }

    const drawn = entityIds.filter((id) => !undrawn.has(id));
    const outcome = copiesOnStoreys(state, drawn, storeys)(state, numbers);
    if (drawn.length === entityIds.length || outcome.status !== "changed") {
      return outcome;
    }
    // The copies of those no scene draws, each with the next number of its prefix.
    const components = [...(state.components ?? [])];
    for (const storeyId of storeys) {
      for (const id of entityIds) {
        const entry = undrawn.get(id);
        if (entry !== undefined) {
          const prefix = idForm(id)?.prefix ?? entry.objectType;
          const number = highestNumber(components.map((other) => other.id), prefix, 0) + 1;
          components.push({ ...entry, id: numberedId(prefix, number), storeyId });
        }
      }
    }
    return { ...outcome, state: { ...outcome.state, components } };
  };
}

/**
 * Copies of the walls and slabs `entityIds` of `source`, the state as it is or as it was
 * when they were copied („Einfügen“, #325), on each of `storeys`, like the kernel's „Auf
 * Geschoss kopieren“: at the same place, the meshes and slabs at the elevation of the new
 * Storey; new IDs, Storey by Storey, connected among themselves as their originals are.
 */
export function copiesOnStoreys(
  { project: source, parameters: given }: Pick<MockProjectState, "project" | "parameters">,
  entityIds: readonly string[],
  storeys: readonly string[],
): MockChange {
  return (state, numbers) => {
    const { project } = state;
    // The scene of a wall or a slab of `source`.
    const sceneOf = (wallId: string) =>
      source.scenes.find(
        (scene) =>
          scene.walls.some((wall) => wall.entityId === wallId) ||
          slabsOf(scene).some((slab) => slab.entityId === wallId),
      );
    // The elevation of a Storey of the project, and of one of `source`, where it was copied.
    const elevationOf = (storeyId: string) =>
      project.storeys.find((storey) => storey.id === storeyId)?.elevation ?? 0;
    const sourceElevationOf = (storeyId: string) =>
      source.storeys.find((storey) => storey.id === storeyId)?.elevation ?? 0;
    const raised = (mesh: MockMesh, by: number): MockMesh => ({
      ...mesh,
      positions: mesh.positions.map((value, index) => (index % 3 === 2 ? value + by : value)),
    });
    let wallNumber = highestNumber(entityIdsOf(project), "wall", numbers.wall);
    let slabNumber = highestNumber(entityIdsOf(project), "slab", numbers.slab);
    const slabIds = new Set(source.scenes.flatMap(slabsOf).map((slab) => slab.entityId));
    const copies = storeys.map((target) => {
      // Each kind of component counts its own IDs, like the kernel's prefixes.
      const renamed = new Map(
        entityIds.map((id) => {
          if (slabIds.has(id)) {
            slabNumber += 1;
            return [id, numberedId("slab", slabNumber)] as const;
          }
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
            ...raised(mesh, elevationOf(target) - sourceElevationOf(scene?.storeyId ?? target)),
            entityId: renamed.get(id) ?? id,
          }));
      });
      const slabs = entityIds.flatMap((id) => {
        const scene = sceneOf(id);
        const slab = slabsOf(scene ?? { slabs: [] }).find((candidate) => candidate.entityId === id);
        return slab === undefined
          ? []
          : [
              {
                ...slab,
                entityId: renamed.get(id) ?? id,
                top: slab.top + elevationOf(target) - sourceElevationOf(scene?.storeyId ?? target),
              },
            ];
      });
      return { target, renamed, walls, meshes, slabs };
    });
    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => {
        const here = copies.filter(({ target }) => target === scene.storeyId);
        return {
          ...scene,
          walls: [...scene.walls, ...here.flatMap(({ walls }) => walls)],
          meshes: [...scene.meshes, ...here.flatMap(({ meshes }) => meshes)],
          ...(scene.slabs === undefined || scene.slabs === null
            ? {}
            : { slabs: [...scene.slabs, ...here.flatMap(({ slabs }) => slabs)] }),
        };
      }),
    };
    const parameters = withOffsetsOf(
      state.parameters,
      copies.flatMap(({ renamed }) =>
        [...renamed].flatMap(([id, copy]) => (slabIds.has(id) ? [] : [[copy, id] as const])),
      ),
      given,
    );
    return changedTo(
      { ...state, project: changed, parameters },
      { numbers: { wall: wallNumber, slab: slabNumber } },
    );
  };
}
