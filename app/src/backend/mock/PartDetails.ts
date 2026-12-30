/*
 * The details of windows and doors of the mock (#647, ADR 0022), like the kernel's
 * `component/opening/details.rs`: a detail, e.g. the frame, may have an ID of its own, as a
 * `part`. The mock keeps the values of every detail in the parameters of its opening, promoted
 * or not, so that a setting at the window and one at the detail are the same change and taking
 * it back brings every value to where it stood. A `part` is an entry of the Bauteil-Liste with
 * its host and the name of its detail ({@link MockListedComponent.detail}); only the records the
 * mock compares ({@link ownWithoutParts}, {@link recordedDetail}) have the values where the core
 * stores them.
 */

import type { ParameterDefinition, ParameterValue, SceneOpening } from "../BackendClient";
import { MOCK_DOOR_PARAMETERS } from "./Doors";
import type { MockProjectState } from "./MockProject";
import { MOCK_WINDOW_PARAMETERS, type MockWindowParameters } from "./Openings";
import { undrawnAmong, type MockListedComponent } from "./Undrawn";

/** A detail of a window or door, like `OpeningDetail` of the kernel. */
export interface MockOpeningDetail {
  /** Its name, e.g. `sill-interior`. */
  readonly name: string;
  readonly host: SceneOpening["kind"];
  /** What the UI calls it, e.g. „Fensterbank innen“. */
  readonly label: string;
  /** The field that holds its values, e.g. `sillInterior`; their keys start with it. */
  readonly field: string;
  /** The names of its groups in the mesh of the opening. */
  readonly meshGroups: readonly string[];
}

/** The details of windows and doors, in the order of the kernel's table. */
export const MOCK_OPENING_DETAILS: readonly MockOpeningDetail[] = [
  {
    name: "frame",
    host: "window",
    label: "Rahmen",
    field: "frame",
    meshGroups: ["frame", "mullion", "transom", "sash"],
  },
  {
    name: "glazing",
    host: "window",
    label: "Verglasung",
    field: "glazing",
    meshGroups: ["glass"],
  },
  {
    name: "sill-interior",
    host: "window",
    label: "Fensterbank innen",
    field: "sillInterior",
    meshGroups: ["sill-interior"],
  },
  {
    name: "sill-exterior",
    host: "window",
    label: "Fensterbank außen",
    field: "sillExterior",
    meshGroups: ["sill-exterior"],
  },
  {
    name: "door-frame",
    host: "door",
    label: "Zarge",
    field: "doorFrame",
    meshGroups: ["door-frame"],
  },
  {
    name: "leaf",
    host: "door",
    label: "Türblatt",
    field: "leaf",
    meshGroups: ["leaf", "leaf-glass"],
  },
];

/** The detail with the name `name`; `undefined` for a name of none. */
export function detailNamed(name: string | undefined): MockOpeningDetail | undefined {
  return MOCK_OPENING_DETAILS.find((detail) => detail.name === name);
}

/** Whether the parameter `key` is a value of `detail`; the switch of a sill is one of the window. */
export function isValueOf(detail: MockOpeningDetail, key: string): boolean {
  return key.startsWith(`${detail.field}.`);
}

/** Whether an opening can be without `detail` by a switch: a sill. */
export function isSwitched(detail: MockOpeningDetail): boolean {
  return detail.field.startsWith("sill");
}

/** Whether an opening with the values `resolved`, those of its type among them, has `detail`. */
export function hasDetail(detail: MockOpeningDetail, resolved: MockWindowParameters): boolean {
  if (isSwitched(detail)) {
    return resolved[detail.field] === true;
  }
  return detail.host !== "window" || resolved.windowKind !== "empty";
}

/** A promoted detail: its entry in the Bauteil-Liste and which detail it is. */
export interface MockPart {
  readonly id: string;
  readonly hostId: string;
  readonly detail: MockOpeningDetail;
}

/** What of the state of the mock has its promoted details. */
type Parts = Pick<MockProjectState, "components">;

function asPart({ id, objectType, hostId, detail }: MockListedComponent): MockPart[] {
  const known = objectType === "part" ? detailNamed(detail) : undefined;
  return known === undefined || hostId == null ? [] : [{ id, hostId, detail: known }];
}

/** The promoted detail `id` of `state`; `null` for any other component. */
export function findPart(state: Parts, id: string): MockPart | null {
  const entry = undrawnAmong(state.components).find((listed) => listed.id === id);
  return (entry === undefined ? undefined : asPart(entry)[0]) ?? null;
}

/** Whether the mock has the promoted detail `entityId`. */
export function isPart(state: Parts, entityId: string): boolean {
  return findPart(state, entityId) !== null;
}

/** The promoted details of the opening `hostId`; of two of one detail only the first counts. */
export function partsOf(state: Parts, hostId: string): MockPart[] {
  const parts: MockPart[] = [];
  for (const part of undrawnAmong(state.components).flatMap(asPart)) {
    if (part.hostId === hostId && !parts.some(({ detail }) => detail === part.detail)) {
      parts.push(part);
    }
  }
  return parts;
}

/** The opening a command means by `entityId`: of a promoted detail its host, else itself. */
export function openingOf(state: Parts, entityId: string): string {
  return findPart(state, entityId)?.hostId ?? entityId;
}

/** The kernel's text about a change that would take the promoted detail `part` off its opening. */
export function partStays({ id, hostId, detail }: MockPart): string {
  return (
    `${detail.label} von ${hostId} hat als ${id} eine eigene Datei und lässt sich nicht ` +
    "wegnehmen; nimm zuerst das Detail zurück („Detail zurücknehmen“)"
  );
}

/** The promoted detail the opening `hostId` would lose with the values `resolved`, if any. */
export function lostPart(
  state: Parts,
  hostId: string,
  resolved: MockWindowParameters,
): MockPart | undefined {
  return partsOf(state, hostId).find(({ detail }) => !hasDetail(detail, resolved));
}

/** The kernel's text about a type for the promoted detail `part`, which has none of its own. */
export function partHasNoType({ id, hostId, detail }: MockPart): string {
  return (
    `${id} ist ein gefördertes Detail (${detail.label}) und hat keinen eigenen Typ; ` +
    `wähle ${hostId}, dessen Typ auch für das Detail gilt`
  );
}

/** Key of the parameter of a `part` that names its detail. */
export const PART = "part";

/** The parameters of the openings of `detail` that are values of it, at its `part`. */
function detailParameters(detail: MockOpeningDetail): ParameterDefinition[] {
  const list = detail.host === "door" ? MOCK_DOOR_PARAMETERS : MOCK_WINDOW_PARAMETERS;
  return list
    .filter(({ key }) => isValueOf(detail, key))
    .map((parameter) => ({
      ...parameter,
      // A condition on what the part lacks, e.g. that the sill is on, holds by its detail.
      condition:
        parameter.condition !== null && isValueOf(detail, parameter.condition.key)
          ? parameter.condition
          : { key: PART, values: [detail.name], negated: false },
    }));
}

/** The parameter list of a promoted detail, of `detail` or of any, as the kernel describes it. */
export function partParameters(detail?: MockOpeningDetail): ParameterDefinition[] {
  const part: ParameterDefinition = {
    key: PART,
    label: "Detail",
    group: "general",
    kind: "choice",
    attributeKind: null,
    options: MOCK_OPENING_DETAILS.map(({ name, label }) => ({ value: name, label })),
    optional: false,
    min: null,
    max: null,
    condition: null,
    columns: [],
    readOnly: true,
  };
  const description = MOCK_WINDOW_PARAMETERS.filter(({ key }) => key === "description");
  const details = detail === undefined ? MOCK_OPENING_DETAILS : [detail];
  return [part, ...details.flatMap(detailParameters), ...description];
}

/** A value in the record the core keeps of an opening. */
type RecordValue =
  | ParameterValue
  | { [key: string]: RecordValue };

/**
 * What the core's record has at the field of `detail` for the own values `own` of an opening:
 * the object of its values (empty for a sill on without any), `null` for a sill its type has and
 * it has not, `undefined` for nothing.
 */
export function recordedDetail(
  detail: MockOpeningDetail,
  own: MockWindowParameters,
): { [key: string]: RecordValue } | null | undefined {
  const keys = Object.keys(own).filter((key) => isValueOf(detail, key));
  const on = own[detail.field];
  if (isSwitched(detail) && on !== true && (on !== undefined || keys.length === 0)) {
    return on !== undefined && own.typeRef != null ? null : undefined;
  }
  if (!isSwitched(detail) && keys.length === 0) {
    return undefined;
  }
  const record: { [key: string]: RecordValue } = {};
  const set = (path: readonly string[], value: ParameterValue) => {
    let place = record;
    for (const step of path.slice(0, -1)) {
      place = (place[step] ??= {}) as { [key: string]: RecordValue };
    }
    place[path.at(-1)!] = value;
  };
  for (const key of keys) {
    const value = own[key];
    const path = key.slice(detail.field.length + 1).split(".");
    if (value === null || value === undefined || !applies(detail, key, own)) {
      continue;
    }
    set(path, value);
  }
  return record;
}

/**
 * `own`, the own values of an opening, with those of `detail` as `record` has them, which
 * {@link recordedDetail} would give for them.
 */
export function withRecordedDetail(
  detail: MockOpeningDetail,
  own: MockWindowParameters,
  record: unknown,
): MockWindowParameters {
  const next: MockWindowParameters = Object.fromEntries(
    Object.entries(own).filter(([key]) => !isValueOf(detail, key) && key !== detail.field),
  );
  const on = typeof record === "object" && record !== null;
  if (isSwitched(detail) && (on || record === null || own.typeRef == null)) {
    next[detail.field] = on;
  }
  const read = (values: object, path: string) => {
    for (const [name, value] of Object.entries(values)) {
      const key = `${path}.${name}`;
      if (typeof value === "object" && value !== null && !Array.isArray(value)) {
        read(value as object, key);
      } else {
        next[key] = value as ParameterValue;
      }
    }
  };
  if (on) {
    read(record, detail.field);
  }
  if (detail.field === "frame" && Object.keys(next).some((key) => key.startsWith("frame."))) {
    // No field of the record: a frame with a width per side is `perSide` (#333).
    const perSide = Object.keys(next).some((key) => key.startsWith("frame.widths."));
    next["frame.sides"] = perSide ? "perSide" : "coupled";
  }
  return next;
}

/** Whether the record has the value `key` of `detail` beside the others of `own`. */
function applies(detail: MockOpeningDetail, key: string, own: MockWindowParameters): boolean {
  if (key === "frame.sides") {
    return false;
  }
  if (key === "frame.width" || key.startsWith("frame.widths.")) {
    return (key === "frame.width") !== (own["frame.sides"] === "perSide");
  }
  // The cutout and the panels belong to a kind of leaf, the depth to a kind of frame.
  const list = detail.host === "door" ? MOCK_DOOR_PARAMETERS : MOCK_WINDOW_PARAMETERS;
  const condition = list.find((parameter) => parameter.key === key)?.condition ?? null;
  return (
    condition === null ||
    !isValueOf(detail, condition.key) ||
    condition.values.includes(own[condition.key] ?? null) !== condition.negated
  );
}

/** `own`, the own values of the opening `hostId`, without those a promoted detail has. */
export function ownWithoutParts(
  state: Parts,
  hostId: string,
  own: MockWindowParameters,
): MockWindowParameters {
  const parts = partsOf(state, hostId);
  return parts.length === 0
    ? own
    : Object.fromEntries(
        Object.entries(own).filter(
          ([key]) =>
            !parts.some(({ detail }) => isValueOf(detail, key) || detail.field === key),
        ),
      );
}
