/*
 * The criteria of „Nach Kriterien auswählen“ and of the Criteria Sets, as the core checks and
 * evaluates them, in its words.
 */

import type { Criterion } from "../BackendClient";
import { PLANE_TOLERANCE } from "../../plan/Plane";
import { MOCK_RENOVATION_STATUSES } from "./RenovationStatus";

/** What a criterion compares of a component, by field. */
export type CriterionProperties = Record<string, string | number | null>;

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
};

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
      : `the value of "${field}" needs to be ${MOCK_RENOVATION_STATUSES.map((s) => s.value)
          .join(", ")
          .replace(/, ([^,]*)$/, " or $1")}, not ${shown}`;
  }
  if (
    field === "layer" ||
    field === "assembly" ||
    field === "buildingMaterial" ||
    field === "windowType" ||
    field === "doorType" ||
    field === "typeRef" ||
    field === "host"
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
  if (operator === "contains") {
    return (
      typeof actual === "string" &&
      typeof value === "string" &&
      actual.toLowerCase().includes(value.toLowerCase())
    );
  }
  return (actual === value) === (operator === "is");
}
