import type {
  ObjectParameter,
  ParameterDefinition,
  ParameterGroup,
  ParameterSetting,
  ParameterValue,
  ProjectUnits,
} from "../backend/BackendClient";
import { angleText, lengthSymbol, lengthText, parseLength, parseNumber } from "./Units";

/**
 * What the fields of a parameter list hold, by key: the text of a number field (a length in
 * the length unit of the project, an angle in its angle unit), the text of a text field, the
 * value of a choice (`""` for none), `"true"` or `"false"` of a switch; `""` where the
 * components have different values and nothing was entered.
 */
export type ParameterForm = Readonly<Record<string, string>>;

/** The groups in the order of the dialog, with their headings. */
export const PARAMETER_GROUPS: readonly {
  group: ParameterGroup;
  label: string;
}[] = [
  { group: "geometry", label: "Geometrie" },
  { group: "storeys", label: "Geschosse" },
  { group: "structure", label: "Aufbau" },
  { group: "display", label: "Darstellung" },
  { group: "projectInfo", label: "Projektinfo" },
  { group: "units", label: "Einheiten" },
  { group: "elevation", label: "Höhenbezug" },
  { group: "general", label: "Allgemein" },
];

/** Shown in an empty field whose components have different values. */
export const VARIED = "verschieden";

/** Whether `parameter` holds a number. */
export function isNumeric(parameter: ParameterDefinition): boolean {
  return ["length", "angle", "number", "integer"].includes(parameter.kind);
}

/** The label of the field of `parameter`, with the unit of `units`, e.g. „Dicke (cm)“. */
export function fieldLabel(parameter: ParameterDefinition, units: ProjectUnits): string {
  switch (parameter.kind) {
    case "length":
      return `${parameter.label} (${lengthSymbol(units)})`;
    case "angle":
      return `${parameter.label} (°)`;
    default:
      return parameter.label;
  }
}

/**
 * The fields as the dialog opens: each with the value of the components, empty if varied;
 * lengths and angles in `units`, with their decimals.
 */
export function initialForm(
  parameters: readonly ParameterDefinition[],
  values: readonly ObjectParameter[],
  units: ProjectUnits,
): ParameterForm {
  const form: Record<string, string> = {};
  for (const parameter of parameters) {
    const value = valueOf(values, parameter.key);
    form[parameter.key] =
      value === undefined || value.varied ? "" : text(parameter, value.value, units);
  }
  return form;
}

/**
 * The value the field of `parameter` holds: a number for a number field (a length typed in
 * the length unit of `units`, in metres), a text for a choice or a text field, a switch;
 * `null` for none, `undefined` if the text is no valid value (no number, a fraction for a
 * whole number, outside the bounds) or the field is empty.
 */
export function fieldValue(
  parameter: ParameterDefinition,
  form: ParameterForm,
  units: ProjectUnits,
): ParameterValue | null | undefined {
  return valueOfText(parameter, form[parameter.key] ?? "", units);
}

/** The value of `typed` in the field of `parameter`, like {@link fieldValue}. */
function valueOfText(
  parameter: ParameterDefinition,
  typed: string,
  units: ProjectUnits,
): ParameterValue | null | undefined {
  const entered = typed.trim();
  if (isNumeric(parameter)) {
    const number =
      parameter.kind === "length" ? parseLength(entered, units) : parseNumber(entered);
    if (number === null || (parameter.kind === "integer" && !Number.isInteger(number))) {
      return undefined;
    }
    return withinBounds(parameter, number) ? number : undefined;
  }
  if (parameter.kind === "switch") {
    return entered === "" ? undefined : entered === "true";
  }
  if (entered === "") {
    return parameter.optional ? null : undefined;
  }
  return entered;
}

/**
 * Whether the field of `parameter` applies with the fields as they are: always without a
 * condition, otherwise while the field it names holds one of its values (`null` for none),
 * or with `negated` while it holds none of them. Never while that field holds no valid
 * value, e.g. „verschieden“.
 */
export function applies(
  parameter: ParameterDefinition,
  parameters: readonly ParameterDefinition[],
  form: ParameterForm,
  units: ProjectUnits,
): boolean {
  const condition = parameter.condition;
  if (condition === null) {
    return true;
  }
  const other = parameters.find((candidate) => candidate.key === condition.key);
  if (other === undefined) {
    return false;
  }
  const value = fieldValue(other, form, units);
  return value !== undefined && condition.values.includes(value) !== condition.negated;
}

/**
 * Whether the field of `parameter` holds something that cannot be sent: no valid value,
 * while it was changed or the components had one value.
 */
export function isInvalid(
  parameter: ParameterDefinition,
  values: readonly ObjectParameter[],
  form: ParameterForm,
  units: ProjectUnits,
): boolean {
  if (fieldValue(parameter, form, units) !== undefined) {
    return false;
  }
  const value = valueOf(values, parameter.key);
  const untouchedVaried =
    (value === undefined || value.varied) && (form[parameter.key] ?? "") === "";
  return !untouchedVaried;
}

/**
 * What OK sends: the parameters whose field applies and holds another value than it showed
 * when the dialog opened (see {@link initialForm}), in the order of the list; `null` while a
 * field that applies is invalid. A value shown rounded, e.g. 0.365 m as „0.37“, is not sent
 * as long as its field shows the same number.
 */
export function changedSettings(
  parameters: readonly ParameterDefinition[],
  values: readonly ObjectParameter[],
  form: ParameterForm,
  units: ProjectUnits,
): ParameterSetting[] | null {
  const initial = initialForm(parameters, values, units);
  const settings: ParameterSetting[] = [];
  for (const parameter of parameters) {
    if (!applies(parameter, parameters, form, units)) {
      continue;
    }
    if (isInvalid(parameter, values, form, units)) {
      return null;
    }
    const value = fieldValue(parameter, form, units);
    if (value === undefined) {
      continue;
    }
    const before = valueOf(values, parameter.key);
    const shown = valueOfText(parameter, initial[parameter.key] ?? "", units);
    if (before === undefined || before.varied || shown !== value) {
      settings.push({ key: parameter.key, value });
    }
  }
  return settings;
}

function valueOf(values: readonly ObjectParameter[], key: string): ObjectParameter | undefined {
  return values.find((value) => value.key === key);
}

/** `value` as the text of the field of `parameter`, lengths and angles in `units`. */
function text(
  parameter: ParameterDefinition,
  value: ParameterValue | null,
  units: ProjectUnits,
): string {
  if (value === null) {
    return "";
  }
  if (typeof value === "number" && parameter.kind === "length") {
    return lengthText(value, units);
  }
  if (typeof value === "number" && parameter.kind === "angle") {
    return angleText(value, units);
  }
  return String(value);
}

function withinBounds(parameter: ParameterDefinition, number: number): boolean {
  const { min, max } = parameter;
  if (min !== null && (min.inclusive ? number < min.value : number <= min.value)) {
    return false;
  }
  return max === null || (max.inclusive ? number <= max.value : number < max.value);
}
