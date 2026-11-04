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
  openingEnds,
  openingsOf,
  overlapErrors,
  type MockWindowParameters,
} from "../Openings";
import { MOCK_RENOVATION_STATUS, renovationStatusError } from "../RenovationStatus";

/**
 * „Fenster anlegen“ (#331) like the core: the next window ID, in the scene of the Storey of
 * its wall (`scene.openings`), with the standard values of the window and then
 * `window.parameters` and its exterior side; its centre half its width after a left anchor
 * point, at a centre one or half its width before a right one, rounded to 1e-9 m. A host that
 * is no wall and an unknown key are the kernel's errors; an overlap with another opening of
 * the wall blocks it in the kernel's wording. The hole in the wall is the geometry's; the mock
 * draws it only in the plan (`withMockPlan`, #332).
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
    const values: MockWindowParameters = { ...MOCK_WINDOW_PRESETS };
    for (const { key, value } of window.parameters) {
      values[key] = value;
    }
    values.exteriorSide = window.exteriorSide;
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
    };
    const errors: ProjectDiagnostic[] = overlapErrors(added, openingsOf(scene));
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
