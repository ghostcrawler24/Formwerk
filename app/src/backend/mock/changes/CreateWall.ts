import type {
  NewWall,
  ParameterValue,
  ProjectDiagnostic,
  ProjectState,
  SceneWall,
  WallChain,
  WallEnd,
  WallEndRef,
} from "../../BackendClient";
import { PLANE_TOLERANCE, distance } from "../../../plan/Plane";
import { WALL_ENDS, roundCoordinate } from "../../../plan/WallPlan";
import { MOCK_LAYERS, type MockAttributes } from "../Attributes";
import { endPoint } from "../Connections";
import { withLayerStates, type MockLayerStates } from "../LayerStates";
import type { MockContent } from "../Meshes";
import {
  blockedBy,
  changedTo,
  invalid,
  nextWall,
  type MockChange,
  type MockProjectState,
} from "../MockProject";
import { mockWallMesh } from "../Scene";
import {
  lockErrors,
  mockLayers,
  mockReferenceOffset,
  mockWallHeight,
  newWallAppearance,
  newWallValues,
  newWallsNotice,
} from "../WallParameters";

/** What the view that walls are drawn in says of the Layers, by the ID of the Storey. */
type SeenLayers = (storeyId: string) => MockLayerStates | null;

const asInProject: SeenLayers = () => null;

/** The attributes of `state` with the Layers as `seen` says for the Storey of `wall`. */
function seenIn(state: MockProjectState, seen: SeenLayers, { baseStorey }: NewWall): MockAttributes {
  return withLayerStates(state, seen(baseStorey)).attributes;
}

/**
 * „Wand anlegen“ with the parameters `wall.parameters`, like the core: thickness or the
 * thickness of its Assembly, height or Top Storey, Reference Side and arc angle shape the mesh, the rest is
 * kept as the wall's values. What the presets name and the project lacks falls back, with the
 * core's notice (see `newParameters`). A Layer counts as hidden by what `seen` says of the Layers
 * in the view the wall is drawn in, on the Storey given (#593).
 */
export function createWall(wall: NewWall, seen: SeenLayers = asInProject): MockChange {
  return (state, numbers) => {
    const placed = placedWall(state, numbers.wall, wall);
    if ("errors" in placed) {
      return blockedBy(placed.errors);
    }
    return changedTo(placed.state, {
      numbers: { wall: placed.wallNumber },
      notice: newWallsNotice(seenIn(state, seen, wall), placed.fallback, [placed.layerRef]),
    });
  };
}

/**
 * „Wände anlegen“ like the core: each wall as with {@link createWall}, in their order, and
 * in a chain connected end to start (closed, the last one to the first one as well), all
 * as the one Undo Step „Wände anlegen“. Blocked as a whole, with the errors of the first
 * wall that is blocked, and then nothing changes.
 */
export function createWalls(
  walls: NewWall[],
  chain: WallChain,
  seen: SeenLayers = asInProject,
): MockChange {
  return (state, numbers) => {
    // The kernel's invalid changes, in its wording.
    if (walls.length === 0) {
      return invalid("invalid change: creating walls needs at least one wall");
    }
    if (chain === "closed" && walls.length < 3) {
      return invalid(
        `invalid change: a closed chain needs at least three walls, not ${walls.length}`,
      );
    }
    let current = state;
    let wallNumber = numbers.wall;
    const ids: string[] = [];
    // The first notice of a value that fell back, and the Layer of each wall.
    let fallback: string | null = null;
    const layers: ParameterValue[] = [];
    for (const [index, wall] of walls.entries()) {
      // Each wall back to the one before, and the last one to the first one: the mock
      // writes the connection back into the partner, which is there already.
      const chained = chain !== "unchained";
      const start = [
        ...(wall.connections?.start ?? []),
        ...(chained && index > 0 ? [{ wallId: ids[index - 1], end: "end" as const }] : []),
      ];
      const end = [
        ...(wall.connections?.end ?? []),
        ...(chain === "closed" && index === walls.length - 1
          ? [{ wallId: ids[0], end: "start" as const }]
          : []),
      ];
      ids.push(nextWall(current.project, wallNumber).wallId);
      const placed = placedWall(current, wallNumber, {
        ...wall,
        connections: { ...wall.connections, start, end },
      });
      if ("errors" in placed) {
        return blockedBy(placed.errors);
      }
      current = placed.state;
      wallNumber = placed.wallNumber;
      fallback ??= placed.fallback;
      layers.push(placed.layerRef);
    }
    return changedTo(current, {
      numbers: { wall: wallNumber },
      notice: newWallsNotice(seenIn(state, seen, walls[0]), fallback, layers),
    });
  };
}

/**
 * The open project in `state` with the new wall `wall` (the next wall ID after the numbers up
 * to `given`), its number, the notice of its values that fell back and its Layer; or the
 * kernel's Validation Errors that block it, in its order and wording.
 */
function placedWall(
  state: MockProjectState,
  given: number,
  wall: NewWall,
):
  | { errors: ProjectDiagnostic[] }
  | {
      state: MockProjectState;
      wallNumber: number;
      fallback: string | null;
      layerRef: ParameterValue;
    } {
  const { project } = state;
  const { wallNumber, wallId: entityId } = nextWall(project, given);
  const { values, notice } = newWallValues(wall.parameters, state);
  const layers = mockLayers(values, 0.24, state.attributes);
  const thickness = roundCoordinate(layers.reduce((sum, layer) => sum + layer, 0));
  const height = mockWallHeight(project, wall.baseStorey, values) ?? 2.8;
  // Like the kernel, the arc angle goes into the placement: 0 or none is straight.
  const arcAngle = typeof values.arcAngle === "number" ? values.arcAngle : 0;
  const referenceOffset =
    mockReferenceOffset(values, layers) ?? Math.round(thickness * 5e8) / 1e9;
  // The kernel's rules a wall from the wall tool can break, in its order and wording.
  const storey = project.storeys.find((candidate) => candidate.id === wall.baseStorey);
  const errors: string[] = [];
  if (storey === undefined) {
    errors.push(`baseStorey references missing Storey ${wall.baseStorey}`);
  }
  if (wall.start[0] === wall.end[0] && wall.start[1] === wall.end[1]) {
    errors.push(`wall ${entityId} placement.axis must have a length greater than zero in plan`);
  }
  const axis: SceneWall["axis"] = [wall.start, wall.end];
  const connections: SceneWall["connections"] = {
    start: wall.connections?.start ?? [],
    end: wall.connections?.end ?? [],
    // T joints, unchecked by the mock.
    ...(wall.connections?.startOnBody?.length
      ? { startOnBody: wall.connections.startOnBody }
      : {}),
    ...(wall.connections?.endOnBody?.length ? { endOnBody: wall.connections.endOnBody } : {}),
  };
  errors.push(...connectionErrors(project, entityId, axis, connections));
  errors.push(
    ...lockErrors(state.attributes, [[entityId, values.layerRef ?? MOCK_LAYERS[0].value]]).map(
      (diagnostic) => diagnostic.message,
    ),
  );
  // A missing Storey is among the errors; checked again so that it is known below.
  if (errors.length > 0 || storey === undefined) {
    return {
      errors: errors.map(
        (message): ProjectDiagnostic => ({
          severity: "error",
          entityId,
          recordPath: `objects/${entityId}/object.json`,
          message,
        }),
      ),
    };
  }

  // The offset of the floor of the wall above its Storey, which the cut plane and the height
  // of its openings count from (#302).
  const baseOffset = typeof values.baseOffset === "number" ? values.baseOffset : null;
  const floor = storey.elevation + (baseOffset ?? 0);
  const mesh = mockWallMesh(
    entityId,
    { x: wall.start[0], y: wall.start[1] },
    { x: wall.end[0], y: wall.end[1] },
    { thickness, height, elevation: floor, referenceOffset, arcAngle },
  );
  const newWall: SceneWall = {
    entityId,
    axis,
    arcAngle,
    thickness,
    height,
    floor,
    referenceOffset,
    connections,
  };
  const changed: MockContent = {
    ...project,
    // Like the kernel, every connection stands in both walls.
    scenes: project.scenes.map((scene) => ({
      ...scene,
      meshes: scene.storeyId === storey.id ? [...scene.meshes, mesh] : scene.meshes,
      walls: [
        ...scene.walls.map((other) => connectedBack(other, newWall)),
        ...(scene.storeyId === storey.id ? [newWall] : []),
      ],
    })),
  };
  const layerRef = values.layerRef ?? MOCK_LAYERS[0].value;
  const parameters = new Map(state.parameters).set(entityId, {
    ...newWallAppearance(values),
    structure: values.structure ?? "thickness",
    materialRef: values.materialRef ?? null,
    assemblyRef: values.assemblyRef ?? null,
    layerRef,
    referenceSide: values.referenceSide ?? "center",
    referenceLayerBoundary: values.referenceLayerBoundary ?? null,
    referenceOffset: values.referenceSide === "free" ? (values.referenceOffset ?? null) : null,
    renovationStatus: values.renovationStatus ?? "new",
    ...(baseOffset === null ? {} : { baseOffset }),
    ...(values.topStorey == null
      ? {}
      : { topStorey: values.topStorey, topOffset: values.topOffset ?? 0 }),
  });
  return {
    state: { ...state, project: changed, parameters },
    wallNumber,
    fallback: notice,
    layerRef,
  };
}

/**
 * The kernel's Validation Errors of the connections of the new wall `entityId` with `axis`,
 * in its wording: a partner that is no wall of the scenes, and a partner end that does not
 * meet its end in plan (reported by the partner, whose ID comes first).
 */
function connectionErrors(
  project: ProjectState,
  entityId: string,
  axis: SceneWall["axis"],
  connections: SceneWall["connections"],
): string[] {
  const walls = project.scenes.flatMap((scene) => scene.walls);
  const errors: string[] = [];
  for (const end of WALL_ENDS) {
    for (const partner of connections[end]) {
      const other = walls.find((wall) => wall.entityId === partner.wallId);
      if (other === undefined) {
        errors.push(`wall ${entityId} is connected at its ${end} to missing wall ${partner.wallId}`);
        continue;
      }
      if (distance(endPoint(axis, end), endPoint(other.axis, partner.end)) > PLANE_TOLERANCE) {
        errors.push(
          `wall ${partner.wallId} is connected at its ${partner.end} to the ${end} of wall ${entityId}, but they do not meet in plan`,
        );
      }
    }
  }
  return errors;
}

/**
 * `wall` with the connections back to the new wall `added`, as far as it names `wall`: to
 * its ends, and to its body where an end of `added` lies on it (T).
 */
function connectedBack(wall: SceneWall, added: SceneWall): SceneWall {
  const back = (end: WallEnd): WallEndRef[] =>
    WALL_ENDS.filter((addedEnd) =>
      added.connections[addedEnd].some(
        (partner) => partner.wallId === wall.entityId && partner.end === end,
      ),
    ).map((addedEnd) => ({ wallId: added.entityId, end: addedEnd }));
  const onBody = {
    start: added.connections.startOnBody ?? [],
    end: added.connections.endOnBody ?? [],
  };
  const tees = WALL_ENDS.filter((addedEnd) => onBody[addedEnd].includes(wall.entityId)).map(
    (addedEnd): WallEndRef => ({ wallId: added.entityId, end: addedEnd }),
  );
  return {
    ...wall,
    connections: {
      ...wall.connections,
      start: [...wall.connections.start, ...back("start")],
      end: [...wall.connections.end, ...back("end")],
      ...(tees.length > 0 ? { body: [...(wall.connections.body ?? []), ...tees] } : {}),
    },
  };
}
