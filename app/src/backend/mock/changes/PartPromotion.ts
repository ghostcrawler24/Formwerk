import type { OpeningDetailEntry, PartPromotion } from "../../BackendClient";
import { OPENING_DETAILS } from "../../OpeningDetails";
import {
  blockedBy,
  changedTo,
  highestNumber,
  invalid,
  numberedId,
  type MockChange,
  type MockProjectState,
} from "../MockProject";
import { findOpening, lockErrors, openingParameters } from "../OpeningSettings";
import {
  detailNamed,
  findPart,
  hasDetail,
  ownWithoutParts,
  partsOf,
} from "../PartDetails";
import { objectRecordPath, undrawnAmong } from "../Undrawn";
import { overrideNumber, withoutOverrides } from "../ViewOverrides";

/*
 * „Detail fördern“ and „Detail zurücknehmen“ (#647) in the mock, like the kernel's
 * `part_promotion.rs` (ADR 0022).
 */

/**
 * The details the window or door `entityId` has, each with the ID of its `part` if it is
 * promoted, in the order of the kernel's table; the kernel's text for any other ID.
 */
export function openingDetails(state: MockProjectState, entityId: string): OpeningDetailEntry[] | string {
  const values = openingParameters(state, entityId);
  const kind = findOpening(state, entityId)?.opening.kind;
  if (values === null || kind === undefined) {
    return `invalid change: ${entityId} is no window or door of the project`;
  }
  const parts = partsOf(state, entityId);
  return OPENING_DETAILS.filter(
    (detail) => detail.host === kind && hasDetail(detail, values),
  ).map((detail) => ({
    name: detail.name,
    label: detail.label,
    meshGroups: [...detail.meshGroups],
    partId: parts.find((part) => part.detail === detail)?.id ?? null,
  }));
}

/**
 * The detail `part` of the window or door `entityId` becomes a `part` with the next ID, whose
 * name is that of the detail; its values, which the opening has no longer in its record, stay
 * where the mock keeps them. What cannot be promoted is refused in the kernel's words and
 * order; an opening on a locked Layer blocks the change.
 */
export function promotePart({ entityId, part }: PartPromotion): MockChange {
  return (state, numbers) => {
    const found = findOpening(state, entityId);
    const values = openingParameters(state, entityId);
    if (found === null || values === null) {
      return invalid(`invalid change: ${entityId} is no window or door of the project`);
    }
    const detail = detailNamed(part);
    if (detail === undefined || detail.host !== found.opening.kind) {
      return invalid(`invalid change: ${part} is no detail of a ${found.opening.kind}`);
    }
    const promoted = partsOf(state, entityId).find((other) => other.detail === detail);
    if (promoted !== undefined) {
      return invalid(
        `invalid change: the ${part} of ${entityId} is promoted already: ${promoted.id}`,
      );
    }
    if (!hasDetail(detail, values)) {
      return invalid(`invalid change: ${entityId} has no ${part}`);
    }
    const listed = state.components ?? [];
    const number = highestNumber(listed.map(({ id }) => id), "part", numbers.part ?? 0) + 1;
    const id = numberedId("part", number);
    const after: MockProjectState = {
      ...state,
      components: [
        ...listed,
        { id, objectType: "part", name: detail.label, hostId: entityId, detail: detail.name },
      ],
    };
    const errors = partLockErrors(state, after, id, entityId);
    return errors.length > 0
      ? blockedBy(errors, after)
      : changedTo(after, { numbers: { part: number } });
  };
}

/**
 * „Detail zurücknehmen“ of the `part` `entityId`: it goes with its View Overrides (#591), and its
 * opening has the values again; its ID never comes back. An ID that is no `part` and one other
 * components sit in are the kernel's errors.
 */
export function demotePart(entityId: string): MockChange {
  return (state, numbers) => {
    const listed = undrawnAmong(state.components);
    if (!listed.some(({ id, objectType }) => id === entityId && objectType === "part")) {
      return invalid(`invalid change: ${entityId} is no promoted detail of the project`);
    }
    const hosted = listed.filter(({ hostId }) => hostId === entityId).map(({ id }) => id);
    if (hosted.length > 0) {
      return invalid(
        `invalid change: ${hosted.join(", ")} sits in ${entityId}, so it cannot be taken back`,
      );
    }
    const part = findPart(state, entityId);
    if (part === null || findOpening(state, part.hostId) === null) {
      return invalid(`invalid change: ${entityId} has no window or door to go back into`);
    }
    const after: MockProjectState = {
      ...state,
      project: withoutOverrides(state.project, (override) => override.entityId === entityId),
      components: state.components?.filter(({ id }) => id !== entityId),
    };
    const errors = partLockErrors(after, state, entityId, part.hostId);
    const number = highestNumber(listed.map(({ id }) => id), "part", numbers.part ?? 0);
    const override = overrideNumber(state, numbers.override);
    return errors.length > 0
      ? blockedBy(errors, after)
      : changedTo(after, { numbers: { part: number, override } });
  };
}

/**
 * Gesperrter Layer like the kernel (#171), as the Layer of a detail is that of its opening
 * `hostId`: the error names the opening if its record changes between `without` and `withPart`,
 * the states without and with the `part` `id`, else the detail.
 */
export function partLockErrors(
  without: MockProjectState,
  withPart: MockProjectState,
  id: string,
  hostId: string,
) {
  const { opening } = findOpening(withPart, hostId)!;
  const own = withPart.parameters.get(hostId) ?? {};
  const taken = (state: MockProjectState) =>
    Object.keys(ownWithoutParts(state, hostId, own)).length;
  const errors = lockErrors(withPart, [[opening, openingParameters(withPart, hostId)?.layerRef]]);
  return taken(without) !== taken(withPart)
    ? errors
    : errors.map((error) => ({
        ...error,
        entityId: id,
        recordPath: objectRecordPath(withPart, id),
        message: error.message.replace(/^(Das Fenster|Die Tür) \S+/, `Das Detail ${id}`),
      }));
}
