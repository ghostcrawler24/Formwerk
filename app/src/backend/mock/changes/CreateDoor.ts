import type { NewDoor, ProjectDiagnostic, SceneOpening } from "../../BackendClient";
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
  doorBoundErrors,
  doorKind,
  inDoorFieldOrder,
  MOCK_DOOR_PARAMETERS,
  MOCK_DOOR_PRESETS,
  withDoorValue,
  type MockDoorParameters,
} from "../Doors";
import { inRecordOrder, openingEnds, openingsOf, overlapErrors } from "../Openings";
import { typeRefError, typeValues, withoutTypeValues } from "../OpeningTypes";
import { newOpeningParameters } from "../PresetFallbacks";
import { sceneReveal } from "../Reveal";
import { openingBottom, openingCentre, openingHost, openingParameterError } from "./CreateOpening";

/**
 * „Tür anlegen“ (#335) like the core, as „Fenster anlegen“ (`CreateWindow.ts`): the next door
 * ID, in the scene of the Storey of its wall (`scene.openings`), with the standard values of
 * the door and then `door.parameters`, its hinge side and its swing side, its threshold above
 * the slab below it with the reference `slabTop` (#348, `SlabBelow.ts`); its centre half its
 * width after a left anchor point, at a centre one or half its width before a right one,
 * rounded to 1e-9 m. A host that is no wall, an unknown key and a computed value are the
 * kernel's errors; an overlap with another opening of the wall and a value outside its bounds
 * block it in the kernel's wording; what the presets name and the project lacks falls back, with
 * the core's notice (see `newOpeningParameters`).
 */
export function createDoor(door: NewDoor): MockChange {
  return (state, numbers) => {
    const { project } = state;
    const host = openingHost(state, "door", door.hostRef);
    if (typeof host === "string") {
      return invalid(host);
    }
    const { scene, wall } = host;
    const { settings, notice } = newOpeningParameters(
      "door",
      MOCK_DOOR_PARAMETERS,
      door.parameters,
      state,
    );
    const error = openingParameterError("door", settings, MOCK_DOOR_PARAMETERS);
    if (error !== null) {
      return invalid(error);
    }
    // The presets with those of the door in their place, written in the order of the fields
    // like the core: a value applying only with another (#336) after it, and only if it applies.
    const merged: MockDoorParameters = { ...MOCK_DOOR_PRESETS };
    for (const { key, value } of settings) {
      merged[key] = value;
    }
    // The sides of the tool win over those of the parameters; a sliding door (#442) has no hinge,
    // the side of the tool's hinge is the direction it runs to.
    merged.hingeSide = door.hingeSide;
    merged.swingSide = door.swingSide;
    if (doorKind(merged) === "sliding") {
      merged.slideTo = door.hingeSide;
    }
    let values: MockDoorParameters = {};
    for (const { key, value } of inDoorFieldOrder(
      Object.entries(merged).map(([key, value]) => ({ key, value: value ?? null })),
    )) {
      values = withDoorValue(values, key, value);
    }
    // With a type the door takes its values from it (#344).
    const typeRef = values.typeRef ?? null;
    if (typeRef !== null) {
      values = withoutTypeValues(values, "door");
    }
    const resolved = { ...MOCK_DOOR_PRESETS, ...typeValues(state.attributes, "door", typeRef), ...values };
    const reveal = sceneReveal(resolved);
    const doorNumber = highestNumber(entityIdsOf(project), "door", numbers.door ?? 0) + 1;
    const entityId = numberedId("door", doorNumber);
    const width = Number(values.width);
    const centre = openingCentre(door.anchor, door.distance, width);
    // From the top of the slab below it, the standard of a new door (#348).
    const bottom = openingBottom(state, scene, wall, centre, values, "thresholdHeight");
    const added: SceneOpening = {
      entityId,
      hostId: wall.entityId,
      kind: "door",
      centerDistance: centre,
      width,
      bottom,
      top: roundCoordinate(bottom + Number(values.height)),
      ends: openingEnds(wall, centre, width),
      exteriorSide: null,
      // Of a sliding door none is written: it reads as its standard value `left`.
      hingeSide: values.hingeSide === "right" ? "right" : "left",
      swingSide: door.swingSide,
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
      ...overlapErrors(added, openingsOf(scene), scene.walls),
      ...doorBoundErrors(added, resolved),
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
      { numbers: { door: doorNumber }, notice },
    );
  };
}
