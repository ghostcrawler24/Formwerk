/*
 * The Working Changes of the mock (#357), like `Orchestrator::working_changes`: the Change
 * Summary of the kernel from the state of the last Model Commit to the state now. The mock has
 * no Project Records, so it compares record-like values it derives from its states (see
 * {@link mockRecords}): a wall with its `references`, `placement.axis` and
 * `parameters.height`/`thickness` as the kernel writes them, an opening with the kernel's paths as near as the scene allows, a Storey
 * with `id`, `name` and `elevation`, a View with its fields (#577), a CAD Attribute entry with its
 * values, a component that stands only in the Bauteil-Liste with its role, host and Storey (#642),
 * the values of a window or door with those of its details where the core stores them, in it or in
 * a `part` (#647). Other components (slabs) compare as a whole, like a record that is no JSON:
 * updated without parameters.
 */

import type {
  CadAttributeKind,
  ChangedEntityKind,
  ChangeOperation,
  ChangeValidation,
  ParameterChange,
  ParameterDefinition,
  ParameterKind,
  ParameterState,
  ProjectState,
  SceneOpening,
  WallConnections,
  WorkingChange,
  WorkingChanges,
} from "../BackendClient";
import type { JsonValue } from "../bindings";
import { OPENING_DETAILS, type OpeningDetail } from "../OpeningDetails";
import { roundCoordinate } from "../../plan/WallPlan";
import { mockAttributeParameters, mockRecordPath } from "./Attributes";
import { commentRecord, commentRecordPath, commentThreads } from "./Comments";
import { idForm } from "./Ids";
import { noteRecord, noteRecordPath, notes } from "./Notes";
import { MOCK_DOOR_PARAMETERS } from "./Doors";
import { savedViewRecord, savedViewRecordPath, savedViews } from "./SavedViews";
import {
  viewOverrideParameters,
  viewOverrideRecord,
  viewOverrideRecordPath,
  viewOverrides,
} from "./ViewOverrides";
import { viewRecord, viewRecordPath, views } from "./Views";
import { mockEntities, type MockProjectState } from "./MockProject";
import { MOCK_WINDOW_PARAMETERS } from "./Openings";
import { comparedValues } from "./OpeningSettings";
import { TYPE_REF } from "./OpeningTypes";
import {
  findPart,
  isValueOf,
  partParameters,
  partsOf,
  recordedDetail,
} from "./PartDetails";
import { MOCK_RENOVATION_STATUS } from "./RenovationStatus";
import { undrawnAmong, type MockListedComponent } from "./Undrawn";
import { MOCK_WALL_PARAMETERS } from "./WallParameters";

/** A Project Entity of the mock as the kernel would compare it. */
export interface MockRecord {
  readonly entityKind: ChangedEntityKind;
  readonly name: string;
  readonly hostId: string | null;
  readonly recordPath: string;
  /** The record-like value; `null` for an entity that compares as a whole, by `text`. */
  readonly record: JsonValue | null;
  readonly text: string;
  /** The kind of a CAD Attribute entry, for the names of its fields. */
  readonly attributeKind?: CadAttributeKind;
}

/**
 * `item`, a changed parameter or a contradiction at its path in `record`, with the label and
 * kind of its field, like the orchestrator names it after the kernel's parameter lists (#354):
 * for the paths the mock's records have, a wall's parameters under `parameters`, its axis and
 * its connections (#375), the place of a component no scene draws (#642), a CAD Attribute entry's
 * fields and those of a View Override (#591).
 */
export function namedParameter<T extends { readonly path: string }>(record: MockRecord, item: T): T {
  const list = record.entityKind === "object3d" ? OPENING_LISTS[record.name]?.() : undefined;
  const field =
    record.entityKind === "object3d" && record.name === "Wand"
      ? (MOCK_WALL_PARAMETERS.find(({ key }) => `parameters.${key}` === item.path) ??
        WALL_RECORD_FIELDS[item.path])
      : record.entityKind === "viewOverride"
        ? viewOverrideParameters().find(({ key }) => `parameters.${key}` === item.path)
        : record.attributeKind === undefined
          ? (list?.find(({ key }) => openingRecordPath(key) === item.path) ??
            UNDRAWN_RECORD_FIELDS[item.path])
          : mockAttributeParameters(record.attributeKind).find(({ key }) => key === item.path);
  return field === undefined ? item : { ...item, label: field.label, kind: field.kind };
}

/** The parameter lists of the components whose record has values of details, by its name (#647). */
const OPENING_LISTS: Readonly<Record<string, (() => readonly ParameterDefinition[]) | undefined>> = {
  Fenster: () => MOCK_WINDOW_PARAMETERS,
  Tür: () => MOCK_DOOR_PARAMETERS,
  Detail: () => partParameters(),
};

/** The path of the parameter `key` in the record of a window, a door or a promoted detail. */
export function openingRecordPath(key: string): string {
  return key === TYPE_REF
    ? "references.typeRef"
    : RECORD_FIELDS.includes(key)
      ? key
      : key === "width" || key === "height"
        ? `parameters.opening.${key}`
        : `parameters.${key}`;
}

/**
 * The Working Changes from `committed`, the state of the last Model Commit (`null` before the
 * first one: an empty project), to `current`, in the kernel's order: updated, then created,
 * then deleted, each by record path and ID; what was deleted with its host has an entry of its
 * own (#641).
 */
export function workingChanges(
  committed: MockProjectState | null,
  current: MockProjectState,
): WorkingChanges {
  const blocked = commitBlocked(current.project);
  const commit = blocked === null ? {} : { commitBlocked: blocked };
  if (committed === current) {
    return { entries: [], ...commit };
  }
  const before = committed === null ? new Map<string, MockRecord>() : mockRecords(committed);
  const after = mockRecords(current);
  const entries: (WorkingChange & { recordPath: string })[] = [];
  const entry = (
    record: MockRecord,
    entityId: string,
    operation: ChangeOperation,
    parameters: ParameterChange[],
    project: ProjectState,
  ) => ({
    entityId,
    entityKind: record.entityKind,
    name: record.name,
    operation,
    hostId: record.hostId,
    parameters: parameters.map((parameter) => namedParameter(record, parameter)),
    validation: validationOf(project, record.recordPath),
    recordPath: record.recordPath,
  });
  for (const [entityId, record] of after) {
    const old = before.get(entityId);
    if (old === undefined) {
      entries.push(entry(record, entityId, "created", [], current.project));
      continue;
    }
    const moved = old.recordPath !== record.recordPath || old.entityKind !== record.entityKind;
    const parameters =
      old.record !== null && record.record !== null
        ? parameterChanges(old.record, record.record)
        : [];
    const changed =
      old.record !== null && record.record !== null
        ? parameters.length > 0
        : old.text !== record.text;
    if (moved || changed) {
      entries.push(entry(record, entityId, "updated", parameters, current.project));
    }
  }
  for (const [entityId, record] of before) {
    if (!after.has(entityId)) {
      // Like the kernel, a deleted entity by the check of the state before.
      entries.push(entry(record, entityId, "deleted", [], committed!.project));
    }
  }
  const rank = { updated: 0, created: 1, deleted: 2 } as const;
  const order = (left: string, right: string) => (left < right ? -1 : left > right ? 1 : 0);
  entries.sort(
    (left, right) =>
      rank[left.operation] - rank[right.operation] ||
      order(left.recordPath, right.recordPath) ||
      order(left.entityId, right.entityId),
  );
  return {
    entries: entries.map(({ recordPath: _recordPath, ...change }) => change),
    ...commit,
  };
}

/**
 * Why no Model Commit can be made of `project`, in the core's words: its Validation Errors
 * (the diagnostics of the folder count, as the core checks the folder again); `null` if it
 * has none.
 */
export function commitBlocked(project: ProjectState): string | null {
  const errorCount = project.diagnostics.filter(
    (diagnostic) => diagnostic.severity === "error",
  ).length;
  return errorCount > 0 ? `Kein Model Commit möglich: Das Projekt hat ${errorCount} Fehler.` : null;
}

/** What the kernel calls a component the scenes do not list, by the prefix of its ID. */
const UNDRAWN_NAMES: Readonly<Record<string, string>> = {
  freeform: "Freiform",
  part: "Detail",
  stair: "Treppe",
};

/** The Project Entities of `state` as {@link MockRecord}s, by ID; the merge (#363) uses them too. */
export function mockRecords(state: MockProjectState): Map<string, MockRecord> {
  const { project, attributes } = state;
  const records = new Map<string, MockRecord>();
  const entities = mockEntities(state);
  // Of several with the same ID the first one counts.
  const byId = <Shape extends { readonly entityId: string }>(shapes: readonly Shape[]) =>
    new Map(shapes.map((shape) => [shape.entityId, shape] as const).reverse());
  const walls = byId(project.scenes.flatMap((scene) => scene.walls));
  const openings = byId(project.scenes.flatMap((scene) => scene.openings ?? []));
  const slabs = byId(project.scenes.flatMap((scene) => scene.slabs ?? []));
  const undrawn = new Map(undrawnAmong(state.components).map((entry) => [entry.id, entry]));
  for (const [entityId, entity] of entities) {
    const wall = walls.get(entityId);
    const opening = openings.get(entityId);
    const slab = slabs.has(entityId);
    const object = (name: string, hostId: string | null, record: JsonValue | null) =>
      records.set(entityId, {
        entityKind: "object3d",
        name,
        hostId,
        recordPath: entity.recordPath,
        record,
        text: entity.contents,
      });
    if (wall !== undefined) {
      const given = state.parameters.get(entityId);
      const baseStorey = project.scenes.find((scene) => scene.walls.includes(wall))!.storeyId;
      const floor = project.storeys.find((storey) => storey.id === baseStorey)?.elevation ?? 0;
      // The axis lies on the floor of the Base Storey plus the offset of the wall.
      const z = roundCoordinate(floor + Number(given?.baseOffset ?? 0));
      object("Wand", null, {
        references: { baseStorey, ...wallConnections(wall.connections) },
        placement: { axis: wall.axis.map(([x, y]) => [x, y, z]) },
        // With an Assembly the thickness is that of its layers, not one of the wall.
        parameters: {
          height: wall.height,
          ...(given?.structure === "assembly" && typeof given.assemblyRef === "string"
            ? { assemblyRef: given.assemblyRef }
            : { thickness: wall.thickness }),
        },
      });
    } else if (opening !== undefined) {
      object(opening.kind === "door" ? "Tür" : "Fenster", opening.hostId, {
        parameters: {
          opening: {
            centerDistanceAlongHost: opening.centerDistance,
            width: opening.width,
            height: opening.top - opening.bottom,
          },
          sillHeight: opening.bottom,
          ...detailsRecord(state, opening),
          ...ownRecord(state, entityId, (key) => !RECORD_FIELDS.includes(key)),
        },
        ...ownRecord(state, entityId, (key) => RECORD_FIELDS.includes(key)),
        ...typeReference(state, entityId),
      });
    } else {
      // The scene has at most the mesh of a component no tool draws, whose ID names the kind; its
      // host stands in the Bauteil-Liste.
      const prefix = idForm(entityId)?.prefix;
      const named = UNDRAWN_NAMES[prefix ?? ""] ?? "Bauteil";
      const listed = undrawn.get(entityId);
      const drawn = project.scenes.some((scene) =>
        scene.meshes.some((mesh) => mesh.entityId === entityId),
      );
      object(
        slab ? "Decke" : named,
        listed?.hostId ?? null,
        listed === undefined || drawn
          ? null
          : (promotedRecord(state, entityId) ?? undrawnRecord(listed)),
      );
    }
  }
  for (const storey of project.storeys) {
    records.set(storey.id, {
      entityKind: "storey",
      name: "Geschoss",
      hostId: null,
      recordPath: "storeys.json",
      record: { id: storey.id, name: storey.name, elevation: storey.elevation },
      text: "",
    });
  }
  for (const view of views(project)) {
    records.set(view.id, {
      entityKind: "view",
      name: "View",
      hostId: null,
      recordPath: viewRecordPath(view.id),
      record: viewRecord(view),
      text: "",
    });
  }
  for (const override of viewOverrides(project)) {
    records.set(override.id, {
      entityKind: "viewOverride",
      name: `View Override ${override.entityId ?? ""}`,
      hostId: null,
      recordPath: viewOverrideRecordPath(override),
      record: viewOverrideRecord(override),
      text: "",
    });
  }
  for (const kind of Object.keys(attributes) as CadAttributeKind[]) {
    for (const { id, values } of attributes[kind]) {
      records.set(id, {
        entityKind: "cadAttribute",
        name: `${CAD_ATTRIBUTE_LABELS[kind]} ${typeof values.name === "string" && values.name !== "" ? values.name : id}`,
        hostId: null,
        recordPath: mockRecordPath(kind),
        record: { id, ...values } as JsonValue,
        text: "",
        attributeKind: kind,
      });
    }
  }
  for (const thread of commentThreads(state)) {
    records.set(thread.id, {
      entityKind: "commentThread",
      name: "Kommentar",
      hostId: null,
      recordPath: commentRecordPath(thread.id),
      record: commentRecord(thread),
      text: "",
    });
  }
  for (const note of notes(state)) {
    records.set(note.id, {
      entityKind: "note",
      name: "Notiz",
      hostId: null,
      recordPath: noteRecordPath(note.id),
      record: noteRecord(note),
      text: "",
    });
  }
  for (const savedView of savedViews(project)) {
    records.set(savedView.id, {
      entityKind: "savedView",
      name: `Saved View ${savedView.name}`,
      hostId: null,
      recordPath: savedViewRecordPath(savedView.id),
      record: savedViewRecord(savedView),
      text: "",
    });
  }
  return records;
}

/** The values of the details of `opening` it has itself, by the field of each (#647). */
function detailsRecord(state: MockProjectState, opening: SceneOpening): { [key: string]: JsonValue } {
  const { entityId, kind } = opening;
  const own = comparedValues(state, entityId);
  const promoted = partsOf(state, entityId).map(({ detail }) => detail);
  return Object.fromEntries(
    OPENING_DETAILS.filter((detail) => detail.host === kind && !promoted.includes(detail)).flatMap(
      (detail) => {
        const values = recordedDetail(detail, own);
        return values === undefined ? [] : [[detail.field, values as JsonValue]];
      },
    ),
  );
}

/** The fields of an opening beside its `parameters`. */
const RECORD_FIELDS: readonly string[] = ["description", "layerRef", MOCK_RENOVATION_STATUS];

/**
 * The own values of the opening `id` that are none of a detail, of its place or its type and
 * whose key is `wanted`, by the key, which is the rest of the path: `division.fields`.
 */
function ownRecord(
  state: MockProjectState,
  id: string,
  wanted: (key: string) => boolean,
): { [key: string]: JsonValue } {
  const ofDetail = (key: string) =>
    OPENING_DETAILS.some((detail) => detail.field === key || isValueOf(detail, key));
  return Object.fromEntries(
    Object.entries(comparedValues(state, id)).flatMap(([key, value]) =>
      value === null || ["width", "height", TYPE_REF].includes(key) || ofDetail(key) || !wanted(key)
        ? []
        : [[key, value as JsonValue]],
    ),
  );
}

/** The `references` of the opening `id` if it has a type. */
function typeReference(state: MockProjectState, id: string): { references?: JsonValue } {
  const typeRef = state.parameters.get(id)?.[TYPE_REF];
  return typeof typeRef === "string" ? { references: { typeRef } } : {};
}

/** The record of the promoted detail `id` (#647); `null` for any other component. */
function promotedRecord(state: MockProjectState, id: string): JsonValue | null {
  const part = findPart(state, id);
  if (part === null) {
    return null;
  }
  const { hostId, detail } = part;
  const values = recordedDetail(detail, comparedValues(state, hostId)) ?? {};
  const description = state.parameters.get(id)?.description;
  return partRecord(
    hostId,
    detail,
    values as { [key: string]: JsonValue },
    typeof description === "string" ? description : undefined,
  );
}

/** The record of a promoted detail with `values`, like `part_record` of the kernel (#647). */
export function partRecord(
  hostRef: string,
  { name, label, field }: OpeningDetail,
  values: { [key: string]: JsonValue },
  description?: string,
): { [key: string]: JsonValue } {
  return {
    role: "subblock",
    name: label,
    ...(description === undefined ? {} : { description }),
    references: { hostRef },
    placement: { coordinateFrame: "host" },
    parameters: { part: name, [field]: values },
  };
}

/**
 * The connections in the `references` of a wall with `connections` as the kernel writes them
 * (`connection.rs`): per end the wall ends it is connected to, then the walls on whose body it
 * lies (`end: "body"`), then the ends on its own body; without `connections` when there are none.
 */
function wallConnections(connections: WallConnections): { [key: string]: JsonValue } {
  const entry = (wallRef: string, end: string) => ({ wallRef, end });
  const stored: Record<string, JsonValue> = {};
  for (const [end, onBody] of [
    ["start", connections.startOnBody],
    ["end", connections.endOnBody],
  ] as const) {
    const entries = [
      ...connections[end].map((partner) => entry(partner.wallId, partner.end)),
      ...(onBody ?? []).map((through) => entry(through, "body")),
    ];
    if (entries.length > 0) {
      stored[end] = entries;
    }
  }
  if ((connections.body ?? []).length > 0) {
    stored.body = connections.body!.map((partner) => entry(partner.wallId, partner.end));
  }
  return Object.keys(stored).length === 0 ? {} : { connections: stored };
}

/**
 * The label and kind of the fields of a wall's record outside its parameter list, as the
 * orchestrator names them (`parameter_names.rs`, #375).
 */
const WALL_RECORD_FIELDS: Readonly<Record<string, { label: string; kind: ParameterKind }>> = {
  "placement.axis": { label: "Achse", kind: "axis" },
  "references.baseStorey": { label: "Bezugsgeschoss", kind: "storey" },
  "references.connections": { label: "Anschlüsse", kind: "connections" },
  "references.connections.start": { label: "Anschluss Anfang", kind: "connection" },
  "references.connections.end": { label: "Anschluss Ende", kind: "connection" },
  "references.connections.body": { label: "Anschluss Körper", kind: "connection" },
};

/** Likewise the fields of the record of a component no scene draws. */
const UNDRAWN_RECORD_FIELDS: Readonly<Record<string, { label: string; kind: ParameterKind }>> = {
  role: { label: "Rolle", kind: "text" },
  "placement.coordinateFrame": { label: "Koordinatensystem", kind: "text" },
  "references.baseStorey": { label: "Geschoss", kind: "storey" },
  "references.hostRef": { label: "Host", kind: "text" },
};

/** What the Bauteil-Liste says of the record of a component no scene draws (#642). */
function undrawnRecord({ name, layerRef, storeyId, hostId }: MockListedComponent): JsonValue {
  const hosted = hostId != null;
  return {
    role: hosted ? "subblock" : "block",
    ...(name == null ? {} : { name }),
    ...(layerRef === undefined ? {} : { layerRef }),
    references: hosted ? { hostRef: hostId } : { baseStorey: storeyId ?? null },
    placement: { coordinateFrame: hosted ? "host" : "project" },
  };
}

/** The entry `entry` of the Bauteil-Liste with the values of `record`, see {@link undrawnRecord}. */
export function listedAs(entry: MockListedComponent, record: JsonValue): MockListedComponent {
  const { name, layerRef, references } = record as {
    name?: string;
    layerRef?: string;
    references: { hostRef?: string; baseStorey?: string | null };
  };
  return {
    ...entry,
    name,
    layerRef,
    hostId: references.hostRef ?? null,
    storeyId: references.baseStorey ?? null,
  };
}

/** What the UI calls the entries of each kind of CAD Attribute, as the orchestrator does. */
const CAD_ATTRIBUTE_LABELS: Record<CadAttributeKind, string> = {
  layer: "Layer",
  penSet: "Stiftset",
  hatchPattern: "Schraffur",
  surface: "Oberfläche",
  buildingMaterial: "Baustoff",
  assembly: "Aufbau",
  lineType: "Linientyp",
  criteriaSet: "Criteria Set",
  renovationFilter: "Umbau-Filter",
  modelViewOptions: "Modellansichtsoptionen",
  overrideRule: "Override-Regel",
  layerCombination: "Layer-Kombination",
  windowType: "Fenstertyp",
  doorType: "Türtyp",
};

/** The check of the entity in the record `recordPath` of `project`, like the kernel's. */
function validationOf(project: ProjectState, recordPath: string): ChangeValidation {
  const diagnostics = project.diagnostics.filter(
    (diagnostic) => diagnostic.recordPath === recordPath,
  );
  if (diagnostics.some(({ severity }) => severity === "error")) {
    return "error";
  }
  return diagnostics.some(({ severity }) => severity === "warning") ? "warning" : "valid";
}

/**
 * The parameters that differ between `before` and `after`, like `record_diff` in the kernel:
 * objects key by key, anything else as one value; a missing key is not `null`.
 */
export function parameterChanges(before: JsonValue, after: JsonValue): ParameterChange[] {
  const changes: ParameterChange[] = [];
  const compare = (path: string[], old: JsonValue | undefined, now: JsonValue | undefined) => {
    if (isObject(old) && isObject(now)) {
      const keys = [...Object.keys(old), ...Object.keys(now).filter((key) => !(key in old))];
      for (const key of keys) {
        compare([...path, key], old[key], now[key]);
      }
    } else if (!(old === undefined ? now === undefined : now !== undefined && sameJson(old, now))) {
      changes.push({ path: path.join("."), before: stateOf(old), after: stateOf(now) });
    }
  };
  compare([], before, after);
  return changes;
}

function isObject(value: JsonValue | undefined): value is { [key: string]: JsonValue } {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** Whether two record-like values mean the same, like `same_value` in the kernel. */
export function sameJson(left: JsonValue, right: JsonValue): boolean {
  if (Array.isArray(left) && Array.isArray(right)) {
    return left.length === right.length && left.every((value, index) => sameJson(value, right[index]));
  }
  if (isObject(left) && isObject(right)) {
    const keys = Object.keys(left);
    return (
      keys.length === Object.keys(right).length &&
      keys.every((key) => key in right && sameJson(left[key]!, right[key]!))
    );
  }
  return left === right;
}

function stateOf(value: JsonValue | undefined): ParameterState {
  return value === undefined ? { state: "missing" } : { state: "set", value };
}
