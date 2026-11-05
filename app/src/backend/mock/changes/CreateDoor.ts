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
  inDoorFieldOrder,
  MOCK_DOOR_PARAMETERS,
  MOCK_DOOR_PRESETS,
  withDoorValue,
  type MockDoorParameters,
} from "../Doors";
import { openingEnds, openingsOf, overlapErrors } from "../Openings";
import { typeRefError, typeValues, withoutTypeValues } from "../OpeningTypes";
import { MOCK_RENOVATION_STATUS, renovationStatusError } from "../RenovationStatus";
import { referenceAboveFloor } from "../SlabBelow";
import { sceneReveal } from "../Reveal";

/**
 * „Tür anlegen“ (#335) like the core, as „Fenster anlegen“ (`CreateWindow.ts`): the next door
 * ID, in the scene of the Storey of its wall (`scene.openings`), with the standard values of
 * the door and then `door.parameters`, its hinge side and its swing side, its threshold above
 * the slab below it with the reference `slabTop` (#348, `SlabBelow.ts`); its centre half its
 * width after a left anchor point, at a centre one or half its width before a right one,
 * rounded to 1e-9 m. A host that is no wall, an unknown key and a computed value are the
 * kernel's errors; an overlap with another opening of the wall and a value outside its bounds
 * block it in the kernel's wording.
 */
export function createDoor(door: NewDoor): MockChange {
  return (state, numbers) => {
    const { project } = state;
    const scene = project.scenes.find((candidate) =>
      candidate.walls.some((wall) => wall.entityId === door.hostRef),
    );
    const wall = scene?.walls.find((candidate) => candidate.entityId === door.hostRef);
    if (scene === undefined || wall === undefined) {
      return invalid(`invalid change: door host ${door.hostRef} is no wall of the project`);
    }
    const unknown = door.parameters.find(
      ({ key }) => !MOCK_DOOR_PARAMETERS.some((parameter) => parameter.key === key),
    );
    if (unknown !== undefined) {
      return invalid(`invalid change: ${unknown.key} is no parameter of a door`);
    }
    const status = door.parameters.find(({ key }) => key === MOCK_RENOVATION_STATUS);
    const statusError = status === undefined ? null : renovationStatusError(status);
    if (statusError !== null) {
      return invalid(statusError);
    }
    const computed = door.parameters.find(
      ({ key, value }) =>
        value !== null &&
        MOCK_DOOR_PARAMETERS.some((parameter) => parameter.key === key && parameter.readOnly),
    );
    if (computed !== undefined) {
      return invalid(`invalid change: ${computed.key} of a door is computed and cannot be set`);
    }
    // The presets with those of the door in their place, written in the order of the fields
    // like the core: a value applying only with another (#336) after it, and only if it applies.
    const merged: MockDoorParameters = { ...MOCK_DOOR_PRESETS };
    for (const { key, value } of door.parameters) {
      merged[key] = value;
    }
    let values: MockDoorParameters = {};
    for (const { key, value } of inDoorFieldOrder(
      Object.entries(merged).map(([key, value]) => ({ key, value: value ?? null })),
    )) {
      values = withDoorValue(values, key, value);
    }
    values.hingeSide = door.hingeSide;
    values.swingSide = door.swingSide;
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
    const centre = roundCoordinate(
      door.anchor === "left"
        ? door.distance + width / 2
        : door.anchor === "right"
          ? door.distance - width / 2
          : door.distance,
    );
    // From the top of the slab below it, the standard of a new door (#348).
    const bottom = roundCoordinate(
      Number(values.thresholdHeight) +
        referenceAboveFloor(state, scene, wall, centre, values.heightReference),
    );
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
      hingeSide: door.hingeSide,
      swingSide: door.swingSide,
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
      ...doorBoundErrors(added, resolved),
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
      { numbers: { door: doorNumber } },
    );
  };
}
