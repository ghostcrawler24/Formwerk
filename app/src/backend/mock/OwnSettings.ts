/*
 * The own values of a Saved View in the mock (#594), like `saved_view.rs` in the kernel: for a
 * combination or the Override-Regeln values of its own instead of the ID of an entry. The mock
 * keeps them as the core answers them, with the marker of the Pen Set „Umbau“ beside (see
 * {@link answeredOwn}).
 */

import type {
  CadAttributeKind,
  OwnSettings,
  ParameterSetting,
  ParameterValue,
  ProjectDiagnostic,
} from "../BackendClient";
import type { JsonValue } from "../bindings";
import {
  MOCK_ATTRIBUTE_KINDS,
  MOCK_ATTRIBUTES,
  MOCK_PEN_SET_COLORED_BY_RENOVATION_STATUS,
  mockAttributeErrors,
  mockStandardAttributeValue,
  withoutRowPositions,
  withRowPositions,
  type MockAttributeEntry,
  type MockAttributes,
} from "./Attributes";
import { mockKindParameters, mockSettingsProblem } from "./OpeningTypes";
import { overrideRuleWarnings } from "./OverrideRuleChecks";

type Values = MockAttributeEntry["values"];

/** The fields the kernel keeps of an entry although no parameter shows them. */
const MARKERS: ReadonlySet<string> = new Set(
  Object.keys(MOCK_PEN_SET_COLORED_BY_RENOVATION_STATUS),
);

/** The ID an own entry has where the mock needs one; no entry of a project has it. */
const OWN_ID = "own";

/** The keys of the parameters own values of `kind` have: only a rule has a name. */
function keysOf(kind: CadAttributeKind): readonly string[] {
  return mockKindParameters(kind, MOCK_ATTRIBUTES)
    .map(({ key }) => key)
    .filter((key) => kind === "overrideRule" || key !== "name");
}

/** The own values of `kind` with the values `values` of an entry, like the kernel reads them. */
function ownEntry(kind: CadAttributeKind, values: Values): ParameterSetting[] {
  const read = withRowPositions(values);
  return [
    ...keysOf(kind).map((key) => ({
      key,
      value: read[key] ?? mockStandardAttributeValue(kind, key),
    })),
    ...Object.entries(values)
      .filter(([key]) => MARKERS.has(key))
      .map(([key, value]) => ({ key, value })),
  ];
}

/** The own values of `kind` with the values of each of `entries`. */
export function ownSettings(kind: CadAttributeKind, entries: readonly Values[]): OwnSettings {
  return { kind, entries: entries.map((values) => ownEntry(kind, values)) };
}

/** The entries `own` stands for, as entries of the project would be. */
export function ownEntries({ entries }: OwnSettings): MockAttributeEntry[] {
  return entries.map((entry) => ({
    id: OWN_ID,
    values: Object.fromEntries(entry.map(({ key, value }) => [key, withoutRowPositions(value)])),
  }));
}

/** `own` as the core answers it: without a field no parameter shows. */
export function answeredOwn({ kind, entries }: OwnSettings): OwnSettings {
  return { kind, entries: entries.map((entry) => entry.filter(({ key }) => !MARKERS.has(key))) };
}

/** The label of `kind` in the kernel's messages, e.g. „Pen Set“. */
export function labelOf(kind: CadAttributeKind): string {
  return MOCK_ATTRIBUTE_KINDS.find((entry) => entry.kind === kind)?.label ?? kind;
}

/** The kernel's error for a Saved View without own values of `kind`. */
export function noOwnValues(kind: CadAttributeKind): string {
  return `invalid change: the Saved View has no own values of the ${labelOf(kind)}`;
}

/**
 * The own values `own` with `entries`, like `edited_own` of the kernel: of a combination the values
 * that change, of the Override-Regeln all of each. Its error for what does not fit.
 */
export function editedOwn(
  own: OwnSettings | undefined,
  kind: CadAttributeKind,
  entries: readonly ParameterSetting[][],
  attributes: MockAttributes,
): OwnSettings | string {
  if (own === undefined) {
    return noOwnValues(kind);
  }
  const isCombination = kind !== "overrideRule";
  if (isCombination && entries.length !== 1) {
    return `invalid change: a Saved View has one ${labelOf(kind)}, not ${entries.length}`;
  }
  for (const entry of entries) {
    const problem = mockSettingsProblem(kind, entry, attributes);
    if (problem !== null) {
      return problem;
    }
    if (isCombination && entry.some(({ key }) => key === "name")) {
      return `invalid change: own values of the ${labelOf(kind)} have no name`;
    }
  }
  const before = isCombination ? ownEntries(own)[0]?.values : {};
  return ownSettings(
    kind,
    entries.map((entry) => ({
      ...before,
      ...Object.fromEntries(entry.map(({ key, value }) => [key, withoutRowPositions(value)])),
    })),
  );
}

/**
 * What the kernel's validation says of `own` in the field `field` of the Saved View `id` with the
 * record `recordPath`: that of an entry of the kind, about the Saved View.
 */
export function ownDiagnostics(
  own: OwnSettings,
  field: string,
  { id, recordPath }: { readonly id: string; readonly recordPath: string },
  attributes: MockAttributes,
): ProjectDiagnostic[] {
  const { kind } = own;
  const about = `${labelOf(kind)} ${OWN_ID} `;
  return ownEntries(own).flatMap((entry, index) => {
    const checked: MockAttributes = { ...attributes, [kind]: [entry] };
    const subject = `Saved View ${id} ${field}${kind === "overrideRule" ? ` ${index + 1}` : ""} `;
    const missing = missingLineTypes(kind, entry, attributes);
    return [
      ...mockAttributeErrors(checked),
      ...(kind === "overrideRule" ? overrideRuleWarnings(checked) : []),
      ...missing.map((message) => ({ severity: "error" as const, message: about + message })),
    ]
      .filter(({ message }) => message.startsWith(about))
      .map(({ severity, message }) => ({
        severity,
        entityId: id,
        recordPath,
        message: subject + message.slice(about.length),
      }));
  });
}

/** The kernel's errors for the Line Types an Umbau-Filter names that `attributes` lacks. */
function missingLineTypes(
  kind: CadAttributeKind,
  { values }: MockAttributeEntry,
  { lineType }: MockAttributes,
): string[] {
  return kind !== "renovationFilter"
    ? []
    : Object.entries(values)
        .filter(
          ([key, value]) =>
            key.endsWith(".lineTypeRef") &&
            typeof value === "string" &&
            !lineType.some((entry) => entry.id === value),
        )
        .map(([key, value]) => `${key} references missing Line Type ${String(value)}`);
}

/** The value of `own` in the record of its Saved View, like the kernel writes it. */
export function ownRecord(own: OwnSettings): JsonValue {
  const records = ownEntries(own).map(({ values }) => entryRecord(values));
  return own.kind === "overrideRule" ? records : (records[0] ?? {});
}

/** The own values of `kind` of their value `record` in the record of a Saved View. */
export function ownOfRecord(kind: CadAttributeKind, record: JsonValue): OwnSettings {
  const entries = Array.isArray(record) ? record : [record];
  return ownSettings(kind, entries.map((entry) => entryValues(entry)));
}

/** `values` as an object: a key `a.b` as the field `b` of `a`, without those not set. */
function entryRecord(values: Values): JsonValue {
  const record: Record<string, JsonValue> = {};
  for (const [key, value] of Object.entries(values)) {
    if (value === null) {
      continue;
    }
    const [field, within] = key.split(".");
    const json = valueRecord(value);
    record[field] =
      within === undefined ? json : { ...(record[field] as object | undefined), [within]: json };
  }
  return record;
}

/** `value` in a record: a table as a list of objects. */
function valueRecord(value: ParameterValue): JsonValue {
  return Array.isArray(value)
    ? value.map((row) => entryRecord(Object.fromEntries(row.map((cell) => [cell.key, cell.value]))))
    : value;
}

/** The values of the object `record`, the inverse of {@link entryRecord}. */
function entryValues(record: JsonValue): Values {
  return Object.fromEntries(
    Object.entries(record as Record<string, JsonValue>).flatMap(
      ([field, value]): [string, ParameterValue | null][] => {
        if (Array.isArray(value)) {
          const rows = value.map((row) =>
            Object.entries(entryValues(row)).map(([key, cell]) => ({ key, value: cell })),
          );
          return [[field, rows]];
        }
        return typeof value === "object" && value !== null
          ? Object.entries(entryValues(value)).map(([key, inner]) => [`${field}.${key}`, inner])
          : [[field, value]];
      },
    ),
  );
}
