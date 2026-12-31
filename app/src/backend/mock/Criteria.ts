/*
 * The criteria of „Nach Kriterien auswählen“ and of the Criteria Sets, as the core checks and
 * evaluates them, in its words.
 */

import type { Criterion } from "../BackendClient";
import { PLANE_TOLERANCE } from "../../plan/Plane";
import { MOCK_RENOVATION_STATUSES } from "./RenovationStatus";

/** What a criterion compares of a component, by field. */
export type CriterionProperties = Record<string, string | number | null | readonly string[]>;

/** The operators of each field of a criterion, as in the core. */
const CRITERION_OPERATORS: Record<string, readonly string[] | undefined> = {
  type: ["is", "isNot"],
  layer: ["is", "isNot"],
  assembly: ["is", "isNot"],
  buildingMaterial: ["is", "isNot"],
  storey: ["is", "isNot"],
  height: ["is", "isNot", "lessThan", "greaterThan"],
  thickness: ["is", "isNot", "lessThan", "greaterThan"],
  name: ["is", "isNot", "contains"],
  renovationStatus: ["is", "isNot"],
  function: ["is", "isNot"],
  windowType: ["is", "isNot"],
  doorType: ["is", "isNot"],
  typeRef: ["is", "isNot"],
  host: ["is", "isNot"],
  block: ["is", "isNot"],
  id: ["is", "isNot", "contains"],
  part: ["is", "isNot"],
};

/** The names of the details of windows and doors, like `opening_details` of the core. */
const DETAIL_NAMES = ["frame", "glazing", "sill-interior", "sill-exterior", "door-frame", "leaf"];

/** `names` as a choice in the core's words: „a, b or c“. */
function oneOf(names: readonly string[]): string {
  return names.join(", ").replace(/, ([^,]*)$/, " or $1");
}

/** Why `criterion` is invalid, in the core's words; `null` if it is valid. */
export function criterionProblem({ field, operator, value }: Criterion): string | null {
  const operators = CRITERION_OPERATORS[field];
  if (operators === undefined) {
    return `unknown field "${field}"; the fields are ${Object.keys(CRITERION_OPERATORS).join(", ")}`;
  }
  if (!["is", "isNot", "lessThan", "greaterThan", "contains"].includes(operator)) {
    return `unknown operator "${operator}"; the operators are is, isNot, lessThan, greaterThan, contains`;
  }
  if (!operators.includes(operator)) {
    return `the field "${field}" has no operator "${operator}"; it has ${operators.join(", ")}`;
  }
  const shown = JSON.stringify(value);
  if (field === "height" || field === "thickness") {
    return typeof value === "number"
      ? null
      : `the value of "${field}" needs to be a number in metres, not ${shown}`;
  }
  if (field === "renovationStatus") {
    return typeof value === "string" && MOCK_RENOVATION_STATUSES.some((s) => s.value === value)
      ? null
      : `the value of "${field}" needs to be ${oneOf(MOCK_RENOVATION_STATUSES.map((s) => s.value))}, not ${shown}`;
  }
  if (field === "part") {
    return typeof value === "string" && DETAIL_NAMES.includes(value)
      ? null
      : `the value of "${field}" needs to be ${oneOf(DETAIL_NAMES)}, not ${shown}`;
  }
  if (
    field === "layer" ||
    field === "assembly" ||
    field === "buildingMaterial" ||
    field === "windowType" ||
    field === "doorType" ||
    field === "typeRef" ||
    field === "host" ||
    field === "block"
  ) {
    return typeof value === "string" || value === null
      ? null
      : `the value of "${field}" needs to be an ID or null, not ${shown}`;
  }
  return typeof value === "string"
    ? null
    : `the value of "${field}" needs to be a text, not ${shown}`;
}

/** Whether a component with `properties` meets the valid `criterion`, as in the core. */
export function criterionHolds(
  { field, operator, value }: Criterion,
  properties: CriterionProperties,
): boolean {
  const actual = properties[field] ?? null;
  if (typeof actual === "object" && actual !== null) {
    const has = value === null ? actual.length === 0 : actual.includes(String(value));
    return has === (operator === "is");
  }
  if (typeof value === "number") {
    if (typeof actual !== "number") {
      return operator === "isNot";
    }
    const equal = Math.abs(actual - value) <= PLANE_TOLERANCE;
    switch (operator) {
      case "is":
        return equal;
      case "isNot":
        return !equal;
      case "lessThan":
        return actual < value && !equal;
      default:
        return actual > value && !equal;
    }
  }
  // The ID is known in two forms (#461): its Main ID and the Branch ID it had before.
  const actuals = field === "id" ? [actual, properties.branchId ?? null] : [actual];
  if (operator === "contains") {
    return actuals.some(
      (text) =>
        typeof text === "string" &&
        typeof value === "string" &&
        text.toLowerCase().includes(value.toLowerCase()),
    );
  }
  return actuals.includes(value as string | null) === (operator === "is");
}

/**
 * `criterion` with the ID the components have: `id`, `host` and `block` name one by its ID, and either
 * form of `aliases` finds it (#461), also in a branch that still has the Branch ID in its
 * records; `known` are the IDs of the components.
 */
export function withRecordId(
  criterion: Criterion,
  aliases: readonly { readonly earlier: string; readonly current: string }[],
  known: ReadonlySet<string>,
): Criterion {
  const { field, operator, value } = criterion;
  const alias =
    ["id", "host", "block"].includes(field) && operator !== "contains"
      ? aliases.find(({ earlier, current }) => earlier === value || current === value)
      : undefined;
  const id =
    alias === undefined
      ? undefined
      : [alias.current, alias.earlier].find((candidate) => known.has(candidate));
  return id === undefined ? criterion : { ...criterion, value: id };
}

/**
 * The properties `id` and `branchId` of the entity `entityId` for a criterion on its ID (#461):
 * `branchId` is the Branch ID it had before it got its Main ID, when `aliases` give one.
 */
export function idProperties(
  entityId: string,
  aliases: readonly { readonly earlier: string; readonly current: string }[],
): CriterionProperties {
  const alias = aliases.find(({ earlier, current }) => earlier === entityId || current === entityId);
  return { id: entityId, branchId: alias?.earlier ?? null };
}
