import type {
  ParameterSetting,
  ParameterValue,
  ProjectDiagnostic,
  SceneWall,
} from "../../BackendClient";
import { roundCoordinate } from "../../../plan/WallPlan";
import type { MockContent } from "../Meshes";
import {
  blockedBy,
  changedTo,
  invalid,
  noChange,
  type MockChange,
  type MockProjectState,
} from "../MockProject";
import { MOCK_RENOVATION_STATUS, renovationStatusError } from "../RenovationStatus";
import { rebuiltMesh } from "../Scene";
import { MOCK_WALL_SIDES, sprayedSettings } from "../SideSurfaces";
import {
  MOCK_DESCRIPTION,
  MOCK_WALL_PARAMETERS,
  MOCK_WALL_PRESET_PARAMETERS,
  MOCK_WALL_PRESETS,
  REFERENCE_LINE,
  descriptionError,
  lockErrors,
  mockLayers,
  mockReferenceOffset,
  mockWallHeight,
  referenceLineError,
  wallParameters,
  withReferenceOffset,
  withSettings,
  type MockWallParameters,
} from "../WallParameters";

/**
 * „Einstellungen ändern“ of the walls `entityIds`: a new thickness or Assembly (with the
 * thickness of its layers) rebuilds the mesh around the same axis, a new height with
 * the same elevation, a new Reference Side moves the axis so that the body stays. Like the
 * kernel, a thickness or height of zero or less and a description of more than 500
 * characters are blocked, and an unknown key or ID or a description that is no text is an
 * error.
 */
export function changeParameters(entityIds: string[], settings: ParameterSetting[]): MockChange {
  return (state) => {
    if (entityIds.length === 0) {
      return invalid("invalid change: changing the settings needs at least one component");
    }
    const unknownKey = settings.find(
      (setting) => !MOCK_WALL_PARAMETERS.some((parameter) => parameter.key === setting.key),
    );
    if (unknownKey !== undefined) {
      return invalid(`invalid change: ${unknownKey.key} is no parameter of a wall`);
    }
    if (
      settings.some(
        ({ key, value }) => key === MOCK_DESCRIPTION && value !== null && typeof value !== "string",
      )
    ) {
      return invalid(`invalid change: ${MOCK_DESCRIPTION} takes a text`);
    }
    for (const setting of settings) {
      const message = setting.key === MOCK_RENOVATION_STATUS ? renovationStatusError(setting) : null;
      if (message !== null) {
        return invalid(message);
      }
    }
    const after = new Map(state.parameters);
    for (const id of entityIds) {
      const values = wallParameters(state, id);
      if (values === null) {
        return invalid(`invalid change: ${id} is no 3D Object of the project`);
      }
      after.set(id, withSettings(values, settings));
    }

    // The Layer of each wall before and after the change (#171).
    const errors: ProjectDiagnostic[] = lockErrors(
      state.attributes,
      entityIds.flatMap((id): [string, ParameterValue | null | undefined][] => [
        [id, wallParameters(state, id)?.layerRef],
        [id, after.get(id)?.layerRef],
      ]),
    );
    for (const id of entityIds) {
      const values = after.get(id) ?? {};
      const messages = [
        referenceLineError(id, values, state.attributes),
        descriptionError(id, values),
      ];
      for (const message of messages) {
        if (message !== null) {
          errors.push({
            severity: "error",
            entityId: id,
            recordPath: `objects/${id}/object.json`,
            message,
          });
        }
      }
      for (const key of ["height", "thickness"]) {
        const value = values[key];
        if (typeof value === "number" && !(value > 0)) {
          errors.push({
            severity: "error",
            entityId: id,
            recordPath: `objects/${id}/object.json`,
            message: `wall ${id} parameters.${key} must be greater than zero`,
          });
        }
      }
    }
    if (errors.length > 0) {
      return blockedBy(errors);
    }

    // A new reference line keeps the left face where it is; otherwise the axis stays.
    const moves = settings.some(({ key }) => REFERENCE_LINE.includes(key));
    const changed = withWallValues(state, entityIds, after, moves);
    return changedTo({ ...state, project: changed, parameters: after });
  };
}

/**
 * The open project in `state` with thickness, height, reference line, arc angle and mesh of
 * the walls `entityIds` as their values in `after` and the Assemblies of the project give
 * them, each mesh raised as its offset; with `moves` the axis goes to the new reference line,
 * else it stays.
 */
export function withWallValues(
  { project, parameters, attributes }: MockProjectState,
  entityIds: readonly string[],
  after: ReadonlyMap<string, MockWallParameters>,
  moves: boolean,
): MockContent {
  const changedWall = (wall: SceneWall, storeyId: string): SceneWall => {
    const values = after.get(wall.entityId);
    if (values === undefined || !entityIds.includes(wall.entityId)) {
      return wall;
    }
    const layers = mockLayers(values, wall.thickness, attributes);
    const thickness = layers.reduce((sum, layer) => sum + layer, 0);
    const offset = mockReferenceOffset(values, layers) ?? wall.referenceOffset;
    const moved = moves ? withReferenceOffset(wall, offset) : wall;
    const arcAngle = typeof values.arcAngle === "number" ? values.arcAngle : wall.arcAngle;
    return {
      ...moved,
      thickness: roundCoordinate(thickness),
      height: mockWallHeight(project, storeyId, values) ?? wall.height,
      referenceOffset: offset,
      arcAngle,
    };
  };
  return {
    ...project,
    scenes: project.scenes.map((scene) => ({
      ...scene,
      walls: scene.walls.map((wall) => changedWall(wall, scene.storeyId)),
      meshes: scene.meshes.map((mesh) => {
        const wall = scene.walls.find((candidate) => candidate.entityId === mesh.entityId);
        if (wall === undefined || !entityIds.includes(mesh.entityId)) {
          return mesh;
        }
        const values = after.get(mesh.entityId);
        const height = values === undefined ? null : mockWallHeight(project, scene.storeyId, values);
        const offset = (of: MockWallParameters | undefined) => Number(of?.baseOffset ?? 0);
        const raisedBy =
          values === undefined ? 0 : offset(values) - offset(parameters.get(mesh.entityId));
        return rebuiltMesh(mesh, changedWall(wall, scene.storeyId), height, raisedBy);
      }),
    })),
  };
}

/**
 * „Spritze“ of the wall `entityId` like the core: the presets `saved` of the wall (the
 * standard ones where it saved none, never a description) without arc angle and the fields
 * of the Storeys, those that apply to the wall as it then is, as {@link changeParameters}. A
 * wall that already has them changes nothing.
 */
export function sprayToolPresets(
  entityId: string,
  saved: Readonly<Record<string, ParameterValue | null>>,
): MockChange {
  return (state, numbers) => {
    const values = wallParameters(state, entityId);
    if (values === null) {
      return invalid(`invalid change: ${entityId} is no 3D Object of the project`);
    }
    const transferred = MOCK_WALL_PRESET_PARAMETERS.filter(
      ({ key, group }) => key !== "arcAngle" && group !== "storeys",
    );
    const after: MockWallParameters = { ...values };
    for (const { key } of transferred) {
      after[key] = key in saved ? (saved[key] ?? null) : (MOCK_WALL_PRESETS[key] ?? null);
    }
    const applicable = transferred
      .filter(
        ({ key, optional, condition }) =>
          (after[key] != null || optional) &&
          (condition === null ||
            condition.values.includes(after[condition.key] ?? null) !== condition.negated),
      )
      .map(({ key }) => ({ key, value: after[key] ?? null }));
    const settings = sprayedSettings(applicable, values, MOCK_WALL_SIDES);
    // A wall that already has the presets: no Undo Step, like the core.
    if (settings.length === 0) {
      return noChange();
    }
    return changeParameters([entityId], settings)(state, numbers);
  };
}
