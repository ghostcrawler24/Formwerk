import type {
  ObjectTransform,
  ProjectState,
  SceneOpening,
  SceneSlab,
  SceneWall,
  Transformation,
  WallEndRef,
} from "../../BackendClient";
import { roundCoordinate } from "../../../plan/WallPlan";
import {
  isIdentity,
  timesOver,
  transformedPoint,
  transformWording,
} from "../../../plan/Transformation";
import { withoutConnections } from "../Connections";
import { copyBlockValues, idsOfCopies, undrawnCopies, type CopyIds } from "../HostedCopies";
import type { MockMesh } from "../Meshes";
import { mirroredWithWall } from "../MirroredOpenings";
import {
  changedTo,
  invalid,
  noChange,
  type MockChange,
  type MockIdNumbers,
  type MockOutcome,
  type MockProjectState,
} from "../MockProject";
import { inRecordOrder, openingsOf, type MockWindowParameters } from "../Openings";
import { rebuiltMesh } from "../Scene";
import { slabMesh, slabsOf, transformedSlab } from "../Slabs";
import { listedComponents } from "../Undrawn";
import { wallParameters, type MockWallParameters } from "../WallParameters";

/**
 * The name of the Undo Step of `transform` and why it is not done, like the orchestrator's:
 * with copies `copyStep`, „Kopieren“ or „Multiplizieren“ for a row, otherwise after the
 * transformation, e.g. „Drehen“.
 */
export function transformNames(
  { transformation, copies }: ObjectTransform,
  copyStep: "Kopieren" | "Multiplizieren",
): { step: string; notDone: string } {
  if (copies !== 0) {
    return {
      step: copyStep,
      notDone:
        copyStep === "Kopieren"
          ? "Die Bauteile wurden nicht kopiert"
          : "Die Bauteile wurden nicht multipliziert",
    };
  }
  const notDone = {
    move: "Die Bauteile wurden nicht verschoben",
    rotate: "Die Bauteile wurden nicht gedreht",
    raise: "Die Bauteile wurden nicht erhöht",
    mirror: "Die Bauteile wurden nicht gespiegelt",
  }[transformation.kind];
  return { step: transformWording(transformation).step, notDone };
}

/** What a Subblock does only with its host, in the kernel's wording. */
const GOES = {
  move: "moves",
  rotate: "rotates",
  raise: "is raised",
  mirror: "mirrors",
} as const;

/**
 * „Transformieren“ like the kernel, „Drehen“ and „Spiegeln“: the axes and meshes of the
 * walls `entityIds` turn about the centre, x and y rounded to 1e-9 m, z stays; a connection
 * to a wall not turned dissolves, in both walls. A rotation by a multiple of 360° changes
 * nothing and is no Undo Step. „Spiegeln“ mirrors the axes at the line and swaps start and
 * end, connections included, and mirrors the windows and doors of the walls (#654). The
 * kernel's invalid changes the UI can send are errors in its wording; the mock knows walls only
 * by their meshes, so it has no components without an axis. „Verschieben“ moves them by the
 * offset. „Erhöhen“ goes to
 * {@link raiseObjects}. With `copies` ≥ 1 the walls stay and copies are made instead (see
 * {@link withCopies}), with the IDs `given` where stairs are copied with them. What sits in one of the walls goes along (see {@link listedComponents}).
 */
export function transformObjects(
  { entityIds: selected, transformation, copies }: ObjectTransform,
  given?: CopyIds,
): MockChange {
  return (state, numbers) => {
    const entityIds = listedComponents(state, selected, GOES[transformation.kind]);
    if (typeof entityIds === "string") {
      return invalid(entityIds);
    }
    if (transformation.kind === "raise") {
      return raiseObjects(state, numbers, entityIds, transformation.difference, copies, given);
    }
    const { project } = state;
    const shown = new Set(
      project.scenes.flatMap((scene) => scene.meshes.map((mesh) => mesh.entityId)),
    );
    const unknown = entityIds.find((id) => !shown.has(id));
    const { gerund } = transformWording(transformation);
    if (entityIds.length === 0) {
      return invalid(`invalid change: ${gerund} needs at least one 3D Object`);
    }
    if (unknown !== undefined) {
      return invalid(`invalid change: ${unknown} is no 3D Object of the project`);
    }
    if (copies !== 0) {
      if (transformation.kind === "mirror" && copies > 1) {
        return invalid("invalid change: mirroring makes at most one copy");
      }
      return withCopies(state, numbers, entityIds, transformation, copies, given);
    }
    if (isIdentity(transformation)) {
      return noChange();
    }

    const isTurned = (wallId: string) => entityIds.includes(wallId);
    const parameters = new Map(state.parameters);
    for (const id of entityIds) {
      const values = transformedValues(state.parameters.get(id), "wall", transformation);
      if (values !== undefined) {
        parameters.set(id, values);
      }
    }
    const point = ([x, y]: readonly number[]) => transformedPoint(transformation, x, y);
    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => ({
        ...scene,
        walls: scene.walls.map((wall) =>
          transformation.kind === "mirror" && isTurned(wall.entityId)
            ? mirroredWall(withoutConnections(wall, (partner) => !isTurned(partner.wallId)), point)
            : isTurned(wall.entityId)
            ? {
                ...withoutConnections(wall, (partner) => !isTurned(partner.wallId)),
                axis: [point(wall.axis[0]), point(wall.axis[1])],
              }
            : withoutConnections(wall, (partner) => isTurned(partner.wallId)),
        ),
        slabs: scene.slabs?.map((slab) =>
          isTurned(slab.entityId) ? transformedSlab(slab, transformation) : slab,
        ),
        ...(transformation.kind !== "mirror" || openingsOf(scene).length === 0
          ? {}
          : {
              openings: openingsOf(scene).map((opening) => {
                if (!isTurned(opening.hostId)) {
                  return opening;
                }
                const mirrored = transformedOpening(state, scene.walls, opening, transformation);
                if (mirrored.own !== undefined) {
                  parameters.set(opening.entityId, mirrored.own);
                }
                return mirrored.opening;
              }),
            }),
        meshes: scene.meshes.map((mesh) => {
          if (!isTurned(mesh.entityId)) {
            return mesh;
          }
          const slab = slabsOf(scene).find((candidate) => candidate.entityId === mesh.entityId);
          if (slab !== undefined) {
            return slabMesh(transformedSlab(slab, transformation));
          }
          if (transformation.kind === "mirror") {
            const wall = scene.walls.find((candidate) => candidate.entityId === mesh.entityId);
            return wall === undefined ? mesh : rebuiltMesh(mesh, mirroredWall(wall, point));
          }
          const positions = [...mesh.positions];
          for (let index = 0; index + 1 < positions.length; index += 3) {
            [positions[index], positions[index + 1]] = point([
              positions[index],
              positions[index + 1],
            ]);
          }
          return { ...mesh, positions };
        }),
      })),
    };
    return changedTo({ ...state, project: changed, parameters });
  };
}

/**
 * „Erhöhen“ like the kernel: the meshes of the walls `entityIds` go up by `difference`
 * metres (down if negative), z rounded to 1e-9 m, and their base offset changes by it; the
 * plan and every connection stay. 0 changes nothing and is no Undo Step. With `copies` ≥ 1
 * the walls stay and raised copies are made instead (see {@link withCopies}). The kernel's
 * invalid changes the UI can send are errors in its wording.
 */
function raiseObjects(
  state: MockProjectState,
  numbers: MockIdNumbers,
  entityIds: string[],
  difference: number,
  copies: number,
  given?: CopyIds,
): MockOutcome {
  const { project } = state;
  if (entityIds.length === 0) {
    return invalid("invalid change: raising needs at least one 3D Object");
  }
  const parameters = new Map(state.parameters);
  const slabIds = new Set(project.scenes.flatMap(slabsOf).map((slab) => slab.entityId));
  for (const id of entityIds) {
    if (slabIds.has(id)) {
      // The offset of a slab is its top in the scene, and its setting once it has its
      // parameters (#305).
      const values = state.parameters.get(id);
      if (values !== undefined) {
        const offset = typeof values.baseOffset === "number" ? values.baseOffset : 0;
        parameters.set(id, { ...values, baseOffset: roundCoordinate(offset + difference) });
      }
      continue;
    }
    const values = wallParameters(state, id);
    if (values === null) {
      return invalid(`invalid change: ${id} is no 3D Object of the project`);
    }
    const offset = typeof values.baseOffset === "number" ? values.baseOffset : 0;
    parameters.set(id, { ...values, baseOffset: roundCoordinate(offset + difference) });
  }
  if (copies !== 0) {
    return withCopies(state, numbers, entityIds, { kind: "raise", difference }, copies, given);
  }
  if (difference === 0) {
    return noChange();
  }

  const changed: ProjectState = {
    ...project,
    scenes: project.scenes.map((scene) => ({
      ...scene,
      slabs: scene.slabs?.map((slab) =>
        entityIds.includes(slab.entityId)
          ? transformedSlab(slab, { kind: "raise", difference })
          : slab,
      ),
      meshes: scene.meshes.map((mesh) =>
        entityIds.includes(mesh.entityId)
          ? {
              ...mesh,
              positions: mesh.positions.map((value, index) =>
                index % 3 === 2 ? roundCoordinate(value + difference) : value,
              ),
            }
          : mesh,
      ),
    })),
  };
  return changedTo({ ...state, project: changed, parameters });
}

/**
 * The copies of „Transformieren“ like the kernel (#147): `copies` rounds of copies of the
 * walls `entityIds` in the open project, round `i` with `transformation` applied `i` times,
 * each copy with the next wall ID, round by round in the order of `entityIds`. Connections
 * among the originals go over to the copies of the same round, every other one is left out.
 * What sits in a wall, at any depth, is copied along: its windows and doors, mirrored where the
 * wall is, and the components no scene draws. The originals stay as they are.
 */
function withCopies(
  state: MockProjectState,
  numbers: MockIdNumbers,
  entityIds: readonly string[],
  transformation: Transformation,
  copies: number,
  given?: CopyIds,
): MockOutcome {
  const { project } = state;
  const ids = idsOfCopies(state, state, entityIds, copies, numbers, given);
  const rounds = ids.renamed.map((renamed, index) => ({
    step: timesOver(transformation, index + 1),
    renamed,
  }));
  const parameters = new Map(state.parameters);
  const components = rounds.flatMap(({ renamed }) => undrawnCopies(state, renamed, parameters));
  for (const { step, renamed } of rounds) {
    copyBlockValues(state, renamed, parameters, (own, kind) => transformedValues(own, kind, step));
  }
  const changed: ProjectState = {
    ...project,
    scenes: project.scenes.map((scene) => {
      const walls: SceneWall[] = [];
      const meshes: MockMesh[] = [];
      const slabs: SceneSlab[] = [];
      const openings: SceneOpening[] = [];
      for (const { step, renamed } of rounds) {
        for (const opening of openingsOf(scene)) {
          const id = renamed.get(opening.entityId);
          const hostId = renamed.get(opening.hostId);
          if (id !== undefined && hostId !== undefined) {
            const copy = transformedOpening(state, scene.walls, opening, step);
            openings.push({ ...copy.opening, entityId: id, hostId });
            if (copy.own !== undefined) {
              parameters.set(id, copy.own);
            }
          }
        }
        for (const slab of slabsOf(scene)) {
          const id = renamed.get(slab.entityId);
          if (id !== undefined) {
            const copy = { ...transformedSlab(slab, step), entityId: id };
            slabs.push(copy);
            meshes.push(slabMesh(copy));
          }
        }
        const rename = (ends: readonly WallEndRef[]) =>
          ends.flatMap(({ wallId, end }) => {
            const copied = renamed.get(wallId);
            return copied === undefined ? [] : [{ wallId: copied, end }];
          });
        for (const wall of scene.walls) {
          const id = renamed.get(wall.entityId);
          if (id === undefined) {
            continue;
          }
          const copy = transformedWall(wall, step);
          walls.push({
            ...copy,
            entityId: id,
            connections: {
              start: rename(copy.connections.start),
              end: rename(copy.connections.end),
            },
          });
          const mesh = scene.meshes.find((candidate) => candidate.entityId === wall.entityId);
          if (mesh !== undefined) {
            meshes.push({ ...transformedMesh(mesh, wall, step), entityId: id });
          }
        }
      }
      return {
        ...scene,
        walls: [...scene.walls, ...walls],
        meshes: [...scene.meshes, ...meshes],
        ...(scene.slabs === undefined || scene.slabs === null
          ? {}
          : { slabs: [...scene.slabs, ...slabs] }),
        ...(openings.length === 0
          ? {}
          : { openings: inRecordOrder([...openingsOf(scene), ...openings]) }),
      };
    }),
  };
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
}

/**
 * `opening` of `state` in one of `walls`, gone through `transformation` with it, and its own
 * values, if it has some: „Spiegeln“ mirrors it, any other leaves it as it is in its wall.
 */
function transformedOpening(
  state: MockProjectState,
  walls: readonly SceneWall[],
  opening: SceneOpening,
  transformation: Transformation,
): { opening: SceneOpening; own: MockWindowParameters | undefined } {
  const wall = walls.find(({ entityId }) => entityId === opening.hostId);
  return transformation.kind === "mirror" && wall !== undefined
    ? mirroredWithWall(state, opening, wall)
    : { opening, own: state.parameters.get(opening.entityId) };
}

/**
 * The values `own` of a wall or slab gone through `transformation`, `undefined` for none:
 * „Erhöhen“ changes the base offset, which a slab without values has only in the scene (#305);
 * „Spiegeln“ swaps the Surfaces of start and end of a wall, as its axis turns round (#187).
 */
function transformedValues(
  own: MockWallParameters | undefined,
  kind: "wall" | "slab",
  transformation: Transformation,
): MockWallParameters | undefined {
  if (transformation.kind === "raise") {
    return own === undefined && kind === "slab"
      ? undefined
      : {
          ...own,
          baseOffset: roundCoordinate(Number(own?.baseOffset ?? 0) + transformation.difference),
        };
  }
  const [start, end] = ["sideSurfaces.start", "sideSurfaces.end"];
  return transformation.kind !== "mirror" || own === undefined || (own[start] ?? own[end]) == null
    ? own
    : { ...own, [start]: own[end] ?? null, [end]: own[start] ?? null };
}

/** `wall` gone through `transformation` like the kernel does it, its connections as they are. */
function transformedWall(wall: SceneWall, transformation: Transformation): SceneWall {
  if (transformation.kind === "raise") {
    // The plan stays.
    return wall;
  }
  const point = ([x, y]: readonly number[]) => transformedPoint(transformation, x, y);
  return transformation.kind === "mirror"
    ? mirroredWall(wall, point)
    : { ...wall, axis: [point(wall.axis[0]), point(wall.axis[1])] };
}

/** The display mesh `mesh` of `wall` gone through `transformation`. */
function transformedMesh(
  mesh: MockMesh,
  wall: SceneWall,
  transformation: Transformation,
): MockMesh {
  if (transformation.kind === "mirror") {
    return rebuiltMesh(mesh, transformedWall(wall, transformation));
  }
  if (transformation.kind === "raise") {
    return {
      ...mesh,
      positions: mesh.positions.map((value, index) =>
        index % 3 === 2 ? roundCoordinate(value + transformation.difference) : value,
      ),
    };
  }
  const positions = [...mesh.positions];
  for (let index = 0; index + 1 < positions.length; index += 3) {
    [positions[index], positions[index + 1]] = transformedPoint(
      transformation,
      positions[index],
      positions[index + 1],
    );
  }
  return { ...mesh, positions };
}

/**
 * `wall` mirrored like the kernel does it: its axis points taken by `point`, start and end
 * swapped, and so its connections at the start and at the end; every partner left is
 * mirrored too, so each names the other end.
 */
function mirroredWall(
  wall: SceneWall,
  point: (xy: readonly number[]) => [number, number],
): SceneWall {
  const swapped = (partners: readonly WallEndRef[]): WallEndRef[] =>
    partners.map((partner) => ({ ...partner, end: partner.end === "start" ? "end" : "start" }));
  return {
    ...wall,
    axis: [point(wall.axis[1]), point(wall.axis[0])],
    connections: {
      ...wall.connections,
      start: swapped(wall.connections.end),
      end: swapped(wall.connections.start),
    },
  };
}
