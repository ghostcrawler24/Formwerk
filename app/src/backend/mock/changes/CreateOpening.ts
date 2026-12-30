import type {
  OpeningAnchor,
  ParameterDefinition,
  ParameterSetting,
  ParameterValue,
  SceneWall,
  StoreyScene,
} from "../../BackendClient";
import { roundCoordinate } from "../../../plan/WallPlan";
import type { MockProjectState } from "../MockProject";
import { MOCK_RENOVATION_STATUS, renovationStatusError } from "../RenovationStatus";
import { referenceAboveFloor } from "../SlabBelow";

/**
 * What „Fenster anlegen“ (`CreateWindow.ts`) and „Tür anlegen“ (`CreateDoor.ts`) share, like
 * `opening_creation.rs` of the core (#302): the wall `hostRef` of the new opening of `kind`
 * with its scene, or the kernel's error for a host that is no wall.
 */
export function openingHost(
  state: MockProjectState,
  kind: "window" | "door",
  hostRef: string,
): { scene: StoreyScene; wall: SceneWall } | string {
  const scene = state.project.scenes.find((candidate) =>
    candidate.walls.some((wall) => wall.entityId === hostRef),
  );
  const wall = scene?.walls.find((candidate) => candidate.entityId === hostRef);
  return scene === undefined || wall === undefined
    ? `invalid change: ${kind} host ${hostRef} is no wall of the project`
    : { scene, wall };
}

/**
 * The kernel's error for `parameters` of a new opening of `kind` with the parameter list
 * `list`: an unknown key, a Renovation Status it does not know, a computed value (#333);
 * `null` for none.
 */
export function openingParameterError(
  kind: "window" | "door",
  parameters: readonly ParameterSetting[],
  list: readonly ParameterDefinition[],
): string | null {
  const unknown = parameters.find(({ key }) => !list.some((parameter) => parameter.key === key));
  if (unknown !== undefined) {
    return `invalid change: ${unknown.key} is no parameter of a ${kind}`;
  }
  const status = parameters.find(({ key }) => key === MOCK_RENOVATION_STATUS);
  const statusError = status === undefined ? null : renovationStatusError(status);
  if (statusError !== null) {
    return statusError;
  }
  const computed = parameters.find(
    ({ key, value }) =>
      value !== null && list.some((parameter) => parameter.key === key && parameter.readOnly),
  );
  return computed === undefined
    ? null
    : `invalid change: ${computed.key} of a ${kind} is computed and cannot be set`;
}

/**
 * The centre of a new opening `width` wide whose anchor point `anchor` lies `distance` along
 * its wall: half its width after a left anchor point, at a centre one or half its width before
 * a right one, rounded to 1e-9 m.
 */
export function openingCentre(anchor: OpeningAnchor, distance: number, width: number): number {
  return roundCoordinate(
    anchor === "left" ? distance + width / 2 : anchor === "right" ? distance - width / 2 : distance,
  );
}

/**
 * The height of the bottom edge of a new opening with `values`, whose centre lies `centre` along
 * `wall`, above the floor of the wall, like the kernel's `bottom_above_floor`: the height of the
 * bottom edge `edge`, or with the anchor at the top the head height less the height of the
 * opening, from its reference. The head height without a value is that of the bottom edge plus
 * the height.
 */
export function openingBottom(
  state: MockProjectState,
  scene: StoreyScene,
  wall: SceneWall,
  centre: number,
  values: Readonly<Record<string, ParameterValue | null>>,
  edge: "sillHeight" | "thresholdHeight",
): number {
  const { headHeight } = values;
  const fixed =
    values.heightAnchor === "top" && typeof headHeight === "number"
      ? headHeight - Number(values.height)
      : Number(values[edge]);
  return roundCoordinate(
    fixed + referenceAboveFloor(state, scene, wall, centre, values.heightReference),
  );
}
