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
import { sceneCorner } from "../Corner";
import {
  MOCK_WINDOW_PARAMETERS,
  MOCK_WINDOW_PRESETS,
  cornerErrors,
  inFieldOrder,
  inRecordOrder,
  openingEnds,
  openingsOf,
  overlapErrors,
  windowBoundErrors,
  windowValues,
  withWindowValue,
  type MockWindowParameters,
} from "../Openings";
import { typeRefError, typeValues, withoutTypeValues } from "../OpeningTypes";
import { newOpeningParameters } from "../PresetFallbacks";
import { sceneReveal } from "../Reveal";
import { sceneShape } from "../WindowShape";
import { openingBottom, openingCentre, openingHost, openingParameterError } from "./CreateOpening";

/**
 * „Fenster anlegen“ (#331) like the core: the next window ID, in the scene of the Storey of
 * its wall (`scene.openings`), with the standard values of the window and then
 * `window.parameters` and its exterior side; its centre half its width after a left anchor
 * point, at a centre one or half its width before a right one, rounded to 1e-9 m. A host that
 * is no wall, an unknown key and a computed value (#333) are the kernel's errors; an overlap
 * with another opening of the wall and a value outside its bounds (#333) block it in the
 * kernel's wording. The hole in the wall is the geometry's; the mock draws it only in the plan
 * (`withMockPlan`, #332). What the presets name and the project lacks falls back, with the
 * core's notice (see `newOpeningParameters`).
 */
export function createWindow(window: NewWindow): MockChange {
  return (state, numbers) => {
    const { project } = state;
    const host = openingHost(state, "window", window.hostRef);
    if (typeof host === "string") {
      return invalid(host);
    }
    const { scene, wall } = host;
    const { settings, notice } = newOpeningParameters(
      "window",
      MOCK_WINDOW_PARAMETERS,
      window.parameters,
      state,
    );
    const error = openingParameterError("window", settings, MOCK_WINDOW_PARAMETERS);
    if (error !== null) {
      return invalid(error);
    }
    // The presets with those of the window and its exterior side in their place, written in
    // the order of the fields like the core: a division before its tables (#341).
    const merged: MockWindowParameters = { ...MOCK_WINDOW_PRESETS };
    for (const { key, value } of settings) {
      merged[key] = value;
    }
    merged.exteriorSide = window.exteriorSide;
    let values: MockWindowParameters = {};
    for (const { key, value } of inFieldOrder(
      Object.entries(merged).map(([key, value]) => ({ key, value: value ?? null })),
    )) {
      values = withWindowValue(values, key, value);
    }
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
    const centre = openingCentre(window.anchor, window.distance, width);
    const bottom = openingBottom(state, scene, wall, centre, values, "sillHeight");
    // The corner of a corner window (#441), with the partner wall as far as it has one.
    const read = windowValues(resolved);
    const corner =
      resolved.corner === true
        ? sceneCorner({ hostId: wall.entityId }, scene.walls, {
            end: read["corner.end"] === "start" ? "start" : "end",
            legWidth: Number(read["corner.legWidth"]),
            post: read["corner.post"] === false ? null : Number(read["corner.post.width"]),
          })
        : undefined;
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
      locked: false,
      aiAccess: "free",
      ...(reveal === undefined ? {} : { reveal }),
      ...sceneShape(resolved),
      ...(corner === undefined ? {} : { corner }),
    };
    const missingType = typeRefError(
      state.attributes,
      added,
      typeRef,
      `objects/${wall.entityId}/${entityId}.json`,
    );
    const errors: ProjectDiagnostic[] = [
      ...overlapErrors(added, openingsOf(scene), scene.walls),
      ...windowBoundErrors(added, resolved),
      ...cornerErrors(added, resolved, scene.walls),
      ...(missingType === null ? [] : [missingType]),
    ];
    if (errors.length > 0) {
      return blockedBy(errors);
    }
    const scenes = project.scenes.map((candidate) =>
      candidate === scene
        ? { ...candidate, openings: inRecordOrder([...openingsOf(candidate), added]) }
        : candidate,
    );
    return changedTo(
      {
        ...state,
        project: { ...project, scenes },
        parameters: new Map(state.parameters).set(entityId, values),
      },
      { numbers: { window: windowNumber }, notice },
    );
  };
}
