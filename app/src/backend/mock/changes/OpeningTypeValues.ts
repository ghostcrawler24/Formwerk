import type {
  OpeningTypeSave,
  OpeningTypeValue,
  SceneOpening,
  ValueOrigin,
} from "../../BackendClient";
import type { MockAttributeEntry, MockAttributes } from "../Attributes";
import {
  blockedBy,
  changedTo,
  highestNumber,
  invalid,
  noChange,
  numberedId,
  type MockChange,
  type MockProjectState,
} from "../MockProject";
import { findOpening, lockErrors, openingParameters } from "../OpeningSettings";
import {
  nextTypeCode,
  typeKeys,
  typeKindOf,
  typeValues,
  withoutTypeValues,
  TYPE_REF,
} from "../OpeningTypes";
import { findPart, isValueOf, lostPart, partHasNoType, partStays } from "../PartDetails";
import { MOCK_DOOR_PARAMETERS, MOCK_DOOR_PRESETS } from "../Doors";
import { MOCK_WINDOW_PARAMETERS, MOCK_WINDOW_PRESETS, type MockWindowParameters } from "../Openings";
import { sceneReveal } from "../Reveal";

/*
 * Typwerte überschreiben (#345) in the mock, like the kernel's `opening_type_values.rs`
 * (ADR 0015): a window or door with a type overrides a value of it while the value stands in
 * what the changes gave it (its record); „Auf Typ zurücksetzen“ removes it from there, „In Typ
 * übernehmen“ moves it into the type, „Als Typ speichern“ makes a new type of the values of
 * the window. The reveal in the scene of each window whose values change is built anew.
 */

/** The prefix of the IDs of each kind of type and its label in the kernel's messages. */
const TYPE_KINDS = {
  windowType: { prefix: "window-type", label: "Window Type" },
  doorType: { prefix: "door-type", label: "Door Type" },
} as const;

/**
 * For each value of the type of the window or door `entityId` of `state`, whether it comes from
 * the type or is overridden, like the kernel's `parameter_origins`; an empty map without a type.
 */
export function valueOrigins(state: MockProjectState, entityId: string): Map<string, ValueOrigin> {
  // Those of a promoted detail are those of its opening, as far as they are its values (#647).
  const part = findPart(state, entityId);
  if (part !== null) {
    return new Map(
      [...valueOrigins(state, part.hostId)].filter(([key]) => isValueOf(part.detail, key)),
    );
  }
  const found = findOpening(state, entityId);
  const own = state.parameters.get(entityId) ?? {};
  if (found === null || typeEntry(state.attributes, found.opening.kind, own[TYPE_REF]) === null) {
    return new Map();
  }
  return new Map(
    typeKeys(typeKindOf(found.opening.kind)).map((key) => [key, key in own ? "override" : "type"]),
  );
}

/** The entry of the type `typeRef` of a window or door of `kind`, `null` for none. */
function typeEntry(
  attributes: MockAttributes,
  kind: "window" | "door",
  typeRef: unknown,
): MockAttributeEntry | null {
  return attributes[typeKindOf(kind)].find(({ id }) => id === typeRef) ?? null;
}

/**
 * The window or door `entityId`, its kind and the entry of its type, for a command on its value
 * `key`; the kernel's error for an ID that is no window or door, a key that is no value of a
 * type and an opening without a type.
 */
function typedValue(
  state: MockProjectState,
  entityId: string,
  key: string,
):
  | { readonly error: string }
  | {
      readonly opening: SceneOpening;
      readonly kind: "window" | "door";
      readonly own: MockWindowParameters;
      readonly entry: MockAttributeEntry;
    } {
  const found = findOpening(state, entityId);
  if (found === null) {
    return { error: `invalid change: ${entityId} is no window or door of the project` };
  }
  const kind = found.opening.kind;
  if (!typeKeys(typeKindOf(kind)).includes(key)) {
    return { error: `invalid change: ${key} is no value of a ${TYPE_KINDS[typeKindOf(kind)].label}` };
  }
  const own = state.parameters.get(entityId) ?? {};
  const entry = typeEntry(state.attributes, kind, own[TYPE_REF]);
  if (entry === null) {
    return { error: `invalid change: ${entityId} has no type` };
  }
  return { opening: found.opening, kind, own, entry };
}

/**
 * `own` without the value `key`; a switch of a sill or the division that its type has off goes
 * with the values in it, which then do not apply (like the kernel's object of the switch).
 */
function withoutValue(
  own: MockWindowParameters,
  key: string,
  typeValue: unknown,
): MockWindowParameters {
  const inside = typeValue !== true && own[key] === true;
  return Object.fromEntries(
    Object.entries(own).filter(
      ([candidate]) => candidate !== key && !(inside && candidate.startsWith(`${key}.`)),
    ),
  );
}

/**
 * `state` with the reveal in the scene of each opening of `entityIds` built anew from its
 * values: its own, else those of its type, else the standard ones.
 */
function withRenewedReveals(state: MockProjectState, entityIds: ReadonlySet<string>): MockProjectState {
  const scenes = state.project.scenes.map((scene) =>
    scene.openings === undefined || scene.openings === null
      ? scene
      : {
          ...scene,
          openings: scene.openings.map((opening) => {
            if (!entityIds.has(opening.entityId)) {
              return opening;
            }
            const own = state.parameters.get(opening.entityId) ?? {};
            const reveal = sceneReveal({
              ...(opening.kind === "door" ? MOCK_DOOR_PRESETS : MOCK_WINDOW_PRESETS),
              ...typeValues(state.attributes, opening.kind, own[TYPE_REF]),
              ...own,
            });
            const renewed = { ...opening };
            delete renewed.reveal;
            return reveal === undefined ? renewed : { ...renewed, reveal };
          }),
        },
  );
  return { ...state, project: { ...state.project, scenes } };
}

/**
 * `change` of the value `key` of the opening `entityId` means: of a promoted detail its opening,
 * if the value is one of the detail, else the kernel's error (#647).
 */
function ofOpening(
  { entityId, key }: OpeningTypeValue,
  change: (value: OpeningTypeValue) => MockChange,
): MockChange {
  return (state, numbers) => {
    const part = findPart(state, entityId);
    if (part !== null && !isValueOf(part.detail, key)) {
      return invalid(`invalid change: ${key} is no value of the detail ${part.detail.name}`);
    }
    return change({ entityId: part?.hostId ?? entityId, key })(state, numbers);
  };
}

/** `attributes` with `entry` in place of the entry of its ID. */
function withEntry(
  attributes: MockAttributes,
  kind: "windowType" | "doorType",
  entry: MockAttributeEntry,
): MockAttributes {
  return {
    ...attributes,
    [kind]: attributes[kind].map((candidate) => (candidate.id === entry.id ? entry : candidate)),
  };
}

/**
 * „Auf Typ zurücksetzen“ (#345) like the kernel: the value `key` leaves the record of the window
 * or door; nothing changes if it does not override it. A window on a locked Layer blocks it.
 */
export function resetToType(value: OpeningTypeValue): MockChange {
  return ofOpening(value, ({ entityId, key }) => (state) => {
    const found = typedValue(state, entityId, key);
    if ("error" in found) {
      return invalid(found.error);
    }
    const { opening, own, entry } = found;
    if (!(key in own)) {
      return noChange();
    }
    const parameters = new Map(state.parameters).set(
      entityId,
      withoutValue(own, key, entry.values[key]),
    );
    // A sill the type has off is not lost while it is promoted (#647).
    const lost = lostPart(
      state,
      entityId,
      openingParameters({ ...state, parameters }, entityId) ?? {},
    );
    if (lost !== undefined) {
      return invalid(partStays(lost));
    }
    const errors = lockErrors(state, [[opening, openingParameters(state, entityId)?.layerRef]]);
    if (errors.length > 0) {
      return blockedBy(errors);
    }
    return changedTo(withRenewedReveals({ ...state, parameters }, new Set([entityId])));
  });
}

/**
 * „In Typ übernehmen“ (#345) like the kernel: the value `key` of the window or door goes into its
 * type and leaves its record, so that every opening of the type that does not override it gets
 * it; nothing changes if it does not override it. A value whose condition does not hold in the
 * type is the kernel's error, a window on a locked Layer blocks it.
 */
export function takeIntoType(value: OpeningTypeValue): MockChange {
  return ofOpening(value, ({ entityId, key }) => (state) => {
    const found = typedValue(state, entityId, key);
    if ("error" in found) {
      return invalid(found.error);
    }
    const { opening, kind, own, entry } = found;
    if (!(key in own)) {
      return noChange();
    }
    const typeKind = typeKindOf(kind);
    const list = kind === "door" ? MOCK_DOOR_PARAMETERS : MOCK_WINDOW_PARAMETERS;
    const condition = list.find((parameter) => parameter.key === key)?.condition ?? null;
    const ofType = {
      ...(kind === "door" ? MOCK_DOOR_PRESETS : MOCK_WINDOW_PRESETS),
      ...typeValues(state.attributes, kind, entry.id),
    };
    if (
      condition !== null &&
      condition.values.includes(ofType[condition.key] ?? null) === condition.negated
    ) {
      return invalid(
        `invalid change: ${key} does not apply to ${TYPE_KINDS[typeKind].label} ${entry.id}`,
      );
    }
    const errors = lockErrors(state, [[opening, openingParameters(state, entityId)?.layerRef]]);
    if (errors.length > 0) {
      return blockedBy(errors);
    }
    const taken = { ...entry, values: { ...entry.values, [key]: own[key] ?? null } };
    const parameters = new Map(state.parameters).set(
      entityId,
      withoutValue(own, key, taken.values[key]),
    );
    // Every opening of the type, whose values the type gives.
    const ofTheType = new Set(
      [...parameters].filter(([, values]) => values[TYPE_REF] === entry.id).map(([id]) => id),
    );
    return changedTo(
      withRenewedReveals(
        { ...state, attributes: withEntry(state.attributes, typeKind, taken), parameters },
        ofTheType,
      ),
    );
  });
}

/**
 * „Als Typ speichern“ (#345) like the kernel: a new type of the kind of the window or door, with
 * the next ID and code and the name `name`, of every value of a type the window has; the window
 * names it and keeps none of them. A window on a locked Layer blocks it.
 */
export function saveAsType({ entityId, name }: OpeningTypeSave): MockChange {
  return (state, numbers) => {
    const part = findPart(state, entityId);
    if (part !== null) {
      return invalid(partHasNoType(part));
    }
    const found = findOpening(state, entityId);
    const values = openingParameters(state, entityId);
    if (found === null || values === null) {
      return invalid(`invalid change: ${entityId} is no window or door of the project`);
    }
    const kind = found.opening.kind;
    const errors = lockErrors(state, [[found.opening, values.layerRef]]);
    if (errors.length > 0) {
      return blockedBy(errors);
    }
    const typeKind = typeKindOf(kind);
    const { prefix } = TYPE_KINDS[typeKind];
    const ids = Object.values(state.attributes).flatMap((entries) => entries.map(({ id }) => id));
    const counters = new Map(numbers.attributes);
    const number = highestNumber(ids, prefix, counters.get(prefix) ?? 0) + 1;
    counters.set(prefix, number);
    const id = numberedId(prefix, number);
    const keys = typeKeys(typeKind);
    const entry: MockAttributeEntry = {
      id,
      values: {
        code: nextTypeCode(typeKind, state.attributes[typeKind]),
        name,
        ...Object.fromEntries(Object.entries(values).filter(([key]) => keys.includes(key))),
      },
    };
    const attributes = { ...state.attributes, [typeKind]: [...state.attributes[typeKind], entry] };
    const own = state.parameters.get(entityId) ?? {};
    const parameters = new Map(state.parameters).set(entityId, {
      ...withoutTypeValues(own, kind),
      [TYPE_REF]: id,
    });
    return changedTo({ ...state, attributes, parameters }, { numbers: { attributes: counters } });
  };
}
