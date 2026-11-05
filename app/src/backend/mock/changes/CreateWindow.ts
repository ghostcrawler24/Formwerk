import type { NewWindow, ProjectDiagnostic, SceneOpening } from "../../BackendClient";
import { roundCoordinate } from "../../../plan/WallPlan";
import {
  blockedBy,
  changedTo,
  entityIdsOf,
  highestNumber,
  invalid,
  numberedId,
  type MockChange,
} from "../MockProject";
import {
  MOCK_WINDOW_PARAMETERS,
  MOCK_WINDOW_PRESETS,
  inFieldOrder,
  openingEnds,
  openingsOf,
  overlapErrors,
  windowBoundErrors,
  withWindowValue,
  type MockWindowParameters,
} from "../Openings";
import { typeRefError, typeValues, withoutTypeValues } from "../OpeningTypes";
import { MOCK_RENOVATION_STATUS, renovationStatusError } from "../RenovationStatus";
import { sceneReveal } from "../Reveal";

/**
 * „Fenster anlegen“ (#331) like the core: the next window ID, in the scene of the Storey of
 * its wall (`scene.openings`), with the standard values of the window and then
 * `window.parameters` and its exterior side; its centre half its width after a left anchor
 * point, at a centre one or half its width before a right one, rounded to 1e-9 m. A host that
 * is no wall, an unknown key and a computed value (#333) are the kernel's errors; an overlap
 * with another opening of the wall and a value outside its bounds (#333) block it in the
 * kernel's wording. The hole in the wall is the geometry's; the mock draws it only in the plan
 * (`withMockPlan`, #332).
 */
export function createWindow(window: NewWindow): MockChange {
  return (state, numbers) => {
    const { project } = state;
    const scene = project.scenes.find((candidate) =>
      candidate.walls.some((wall) => wall.entityId === window.hostRef),
    );
    const wall = scene?.walls.find((candidate) => candidate.entityId === window.hostRef);
    if (scene === undefined || wall === undefined) {
      return invalid(`invalid change: window host ${window.hostRef} is no wall of the project`);
    }
    const unknown = window.parameters.find(
      ({ key }) => !MOCK_WINDOW_PARAMETERS.some((parameter) => parameter.key === key),
    );
    if (unknown !== undefined) {
      return invalid(`invalid change: ${unknown.key} is no parameter of a window`);
    }
    const status = window.parameters.find(({ key }) => key === MOCK_RENOVATION_STATUS);
    const statusError = status === undefined ? null : renovationStatusError(status);
    if (statusError !== null) {
      return invalid(statusError);
    }
    const computed = window.parameters.find(
      ({ key, value }) =>
        value !== null &&
        MOCK_WINDOW_PARAMETERS.some((parameter) => parameter.key === key && parameter.readOnly),
    );
    if (computed !== undefined) {
      return invalid(`invalid change: ${computed.key} of a window is computed and cannot be set`);
    }
    let values: MockWindowParameters = {};
    for (const [key, value] of Object.entries(MOCK_WINDOW_PRESETS)) {
      values = withWindowValue(values, key, value);
    }
    // In the order of the fields, like the kernel: a division before its tables (#341).
    for (const { key, value } of inFieldOrder(window.parameters)) {
      values = withWindowValue(values, key, value);
    }
    values.exteriorSide = window.exteriorSide;
    // With a type the window takes its values from it (#344), whatever the presets hold.
    const typeRef = values.typeRef ?? null;
    if (typeRef !== null) {
      values = withoutTypeValues(values, "window");
    }
    const resolved = { ...MOCK_WINDOW_PRESETS, ...typeValues(state.attributes, "window", typeRef), ...values };
    const reveal = sceneReveal(resolved);
    const windowNumber =
      highestNumber(entityIdsOf(project), "window", numbers.window ?? 0) + 1;
    const entityId = numberedId("window", windowNumber);
    const width = Number(values.width);
    const bottom = Number(values.sillHeight);
    const centre = roundCoordinate(
      window.anchor === "left"
        ? window.distance + width / 2
        : window.anchor === "right"
          ? window.distance - width / 2
          : window.distance,
    );
    const added: SceneOpening = {
      entityId,
      hostId: wall.entityId,
      kind: "window",
      centerDistance: centre,
      width,
      bottom,
      top: roundCoordinate(bottom + Number(values.height)),
      ends: openingEnds(wall, centre, width),
      exteriorSide: window.exteriorSide,
      warning: false,
      locked: false,
      aiAccess: "free",
      ...(reveal === undefined ? {} : { reveal }),
    };
    const missingType = typeRefError(
      state.attributes,
      added,
      typeRef,
      `objects/${wall.entityId}/${entityId}.json`,
    );
    const errors: ProjectDiagnostic[] = [
      ...overlapErrors(added, openingsOf(scene)),
      ...windowBoundErrors(added, resolved),
      ...(missingType === null ? [] : [missingType]),
    ];
    if (errors.length > 0) {
      return blockedBy(errors);
    }
    const scenes = project.scenes.map((candidate) =>
      candidate === scene
        ? { ...candidate, openings: [...openingsOf(candidate), added] }
        : candidate,
    );
    return changedTo(
      {
        ...state,
        project: { ...project, scenes },
        parameters: new Map(state.parameters).set(entityId, values),
      },
      { numbers: { window: windowNumber } },
    );
  };
}
