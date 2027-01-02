import type {
  ProjectState,
  SceneOpening,
  SceneSlab,
  StoreyScene,
  WallEndRef,
} from "../../BackendClient";
import { roundCoordinate } from "../../../plan/WallPlan";
import { withoutConnections } from "../Connections";
import { copyBlockValues, idsOfCopies, undrawnCopies, type CopyIds, type MockCopySource } from "../HostedCopies";
import type { MockMesh } from "../Meshes";
import { inRecordOrder, openingsOf } from "../Openings";
import { referenceAboveFloor } from "../SlabBelow";
import { slabsOf } from "../Slabs";
import {
  changedTo,
  invalid,
  noChange,
  type MockChange,
} from "../MockProject";
import { listedComponents, undrawnAmong } from "../Undrawn";

/**
 * „Auf Geschoss verschieben“ (`copy` false) of the walls `entityIds` to the one Storey in
 * `storeys`, or „Auf Geschoss kopieren“ (`copy` true) to each of `storeys`, with the
 * kernel's texts for what it cannot take. The axes stay; the meshes follow the elevation
 * of the new Storey. Moving dissolves the connections to walls that stay behind, in both
 * walls, and a wall on that Storey already stays, so moving everything to its own Storey
 * is no Undo Step. Copies get new IDs like the kernel's, Storey by Storey, and are
 * connected among themselves as their originals are. A component no scene draws goes to the
 * Storey in the Bauteil-Liste; what sits in one of them goes along (see
 * {@link listedComponents}). The copies have the IDs `given` where stairs are copied with them,
 * and a Top Storey goes along with a copy; with what moves {@link changeWithBaseStorey} takes it.
 */
export function moveToStoreys(
  selected: string[],
  storeys: string[],
  copy: boolean,
  given?: CopyIds,
): MockChange {
  return (state, numbers) => {
    const { project } = state;
    const entityIds = listedComponents(state, selected, "goes to another storey");
    if (typeof entityIds === "string") {
      return invalid(entityIds);
    }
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
      const targetScene = project.scenes.find((scene) => scene.storeyId === target);
      const movedOpenings = project.scenes.flatMap((scene) =>
        openingsOf(scene)
          .filter((opening) => isMoving(opening.hostId))
          .map((opening) => openingOnStorey(state, scene, opening, state, targetScene)),
      );
      const changed: ProjectState = {
        ...project,
        scenes: project.scenes.map((scene) => ({
          ...scene,
          ...(movedOpenings.length === 0
            ? {}
            : {
                openings: inRecordOrder([
                  ...openingsOf(scene).filter((opening) => !isMoving(opening.hostId)),
                  ...(scene === targetScene ? movedOpenings : []),
                ]),
              }),
          // A Storey without a slab so far has no list of them.
          ...(scene.slabs == null && (scene.storeyId !== target || movedSlabs.length === 0)
            ? {}
            : {
                slabs: withMoved(
                  slabsOf(scene).filter((slab) => !isMoving(slab.entityId)),
                  scene.storeyId === target ? movedSlabs : [],
                ),
              }),
          walls: withMoved(
            scene.walls
              .filter((wall) => !isMoving(wall.entityId))
              .map((wall) =>
                goesAlong(wall.entityId)
                  ? wall
                  : withoutConnections(wall, (partner) => isMoving(partner.wallId)),
              ),
            scene.storeyId === target ? movedWalls : [],
          ),
          meshes: withMoved(
            scene.meshes.filter((mesh) => !isMoving(mesh.entityId)),
            scene.storeyId === target ? movedMeshes : [],
          ),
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

    return copiesOnStoreys(state, entityIds, storeys, given)(state, numbers);
  };
}

/** `there` with `moved` among them in the order of the kernel, by ID; as it is without any. */
function withMoved<Item extends { readonly entityId: string }>(
  there: readonly Item[],
  moved: readonly Item[],
): Item[] {
  return moved.length === 0
    ? [...there]
    : [...there, ...moved].sort((a, b) => a.entityId.localeCompare(b.entityId));
}

/**
 * `opening` of `scene` in `source`, on the scene `target` of `state` with its wall, which keeps its
 * offset from the floor of the Storey: its height keeps its value, so it lies elsewhere above the
 * floor of its wall where it is measured from something else.
 */
function openingOnStorey(
  source: MockCopySource,
  scene: StoreyScene,
  opening: SceneOpening,
  state: MockCopySource,
  target: StoreyScene | undefined,
): SceneOpening {
  const wall = scene.walls.find(({ entityId }) => entityId === opening.hostId);
  const reference = source.parameters.get(opening.entityId)?.heightReference;
  if (wall === undefined || target === undefined) {
    return opening;
  }
  // The offset of the wall is that of the original, which `state` need not have any more.
  const there = { project: state.project, parameters: source.parameters };
  const by =
    referenceAboveFloor(there, target, wall, opening.centerDistance, reference) -
    referenceAboveFloor(source, scene, wall, opening.centerDistance, reference);
  return {
    ...opening,
    bottom: roundCoordinate(opening.bottom + by),
    top: roundCoordinate(opening.top + by),
  };
}

/**
 * Copies of the components `entityIds` of `source`, the project as it is or as it was when they
 * were copied („Einfügen“, #325), on each of `storeys`, like the kernel's „Auf
 * Geschoss kopieren“: at the same place, the meshes and slabs at the elevation of the new
 * Storey; new IDs, Storey by Storey, connected among themselves as their originals are, with
 * copies of what sits in them; the IDs `given` where stairs are copied with them.
 */
export function copiesOnStoreys(
  source: MockCopySource,
  entityIds: readonly string[],
  storeys: readonly string[],
  given?: CopyIds,
): MockChange {
  return (state, numbers) => {
    const { project } = state;
    // The scene of a wall or a slab of `source`.
    const sceneOf = (wallId: string) =>
      source.project.scenes.find(
        (scene) =>
          scene.walls.some((wall) => wall.entityId === wallId) ||
          slabsOf(scene).some((slab) => slab.entityId === wallId),
      );
    // The elevation of a Storey of the project, and of one of `source`, where it was copied.
    const elevationOf = (storeyId: string) =>
      project.storeys.find((storey) => storey.id === storeyId)?.elevation ?? 0;
    const sourceElevationOf = (storeyId: string) =>
      source.project.storeys.find((storey) => storey.id === storeyId)?.elevation ?? 0;
    const raised = (mesh: MockMesh, by: number): MockMesh => ({
      ...mesh,
      positions: mesh.positions.map((value, index) => (index % 3 === 2 ? value + by : value)),
    });
    // A Top Storey goes along as many Storeys as the Base Storey, in the Storeys of the project.
    const indexOf = (storeyId: unknown) => project.storeys.findIndex(({ id }) => id === storeyId);
    const bound = entityIds.flatMap((id) => {
      const base = sceneOf(id)?.storeyId;
      const top = source.parameters.get(id)?.topStorey;
      return base === undefined || typeof top !== "string" ? [] : [{ id, base, top }];
    });
    for (const { id, base, top } of bound) {
      if (indexOf(base) < 0) {
        return invalid(
          `invalid change: ${id} stands on ${base}, which the project does not have`,
        );
      }
      if (indexOf(top) < 0) {
        return invalid(
          `invalid change: the Top Storey ${top} of ${id} is no Storey of the project`,
        );
      }
    }
    for (const target of storeys) {
      for (const { id, base, top } of bound) {
        const distance = indexOf(top) - indexOf(base);
        if (project.storeys[indexOf(target) + distance] === undefined) {
          return invalid(
            `invalid change: the Top Storey of ${id} cannot go along: the project has no storey ${Math.abs(distance)} ${distance > 0 ? "above" : "below"} ${target}`,
          );
        }
      }
    }
    const ids = idsOfCopies(state, source, entityIds, storeys.length, numbers, given);
    const parameters = new Map(state.parameters);
    const copies = storeys.map((target, index) => {
      const renamed = ids.renamed[index];
      copyBlockValues(source, renamed, parameters);
      for (const { id, base, top } of bound) {
        const copy = renamed.get(id)!;
        const along = project.storeys[indexOf(target) + indexOf(top) - indexOf(base)].id;
        parameters.set(copy, { ...parameters.get(copy), topStorey: along });
      }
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
      const targetScene = project.scenes.find((scene) => scene.storeyId === target);
      const openings = source.project.scenes.flatMap((scene) =>
        openingsOf(scene).flatMap((opening) => {
          const entityId = renamed.get(opening.entityId);
          const hostId = renamed.get(opening.hostId);
          if (entityId === undefined || hostId === undefined) {
            return [];
          }
          const own = source.parameters.get(opening.entityId);
          if (own !== undefined) {
            parameters.set(entityId, own);
          }
          return [
            { ...openingOnStorey(source, scene, opening, state, targetScene), entityId, hostId },
          ];
        }),
      );
      // Those no scene draws, by themselves or in a copied component.
      const components = undrawnCopies(source, renamed, parameters).map((entry) => ({
        ...entry,
        storeyId: target,
      }));
      return { target, walls, meshes, slabs, openings, components };
    });
    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => {
        const here = copies.filter(({ target }) => target === scene.storeyId);
        const openings = here.flatMap((copy) => copy.openings);
        const slabs = here.flatMap((copy) => copy.slabs);
        return {
          ...scene,
          ...(openings.length === 0
            ? {}
            : { openings: inRecordOrder([...openingsOf(scene), ...openings]) }),
          walls: [...scene.walls, ...here.flatMap(({ walls }) => walls)],
          meshes: [...scene.meshes, ...here.flatMap(({ meshes }) => meshes)],
          ...(scene.slabs == null && slabs.length === 0
            ? {}
            : { slabs: [...slabsOf(scene), ...slabs] }),
        };
      }),
    };
    const components = copies.flatMap((copy) => copy.components);
    return changedTo(
      {
        ...state,
        project: changed,
        parameters,
        ...(components.length === 0
          ? {}
          : { components: [...(state.components ?? []), ...components] }),
      },
      { numbers: ids.numbers },
    );
  };
}
