import type {
  ObjectParameter,
  ParameterDefinition,
  ParameterGroup,
  ParameterSetting,
  ParameterValue,
} from "../backend/BackendClient";

/**
 * What the fields of a parameter list hold, by key: the text of a number field, the value
 * of a choice (`""` for none), `"true"` or `"false"` of a switch; `""` where the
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
];

/** Shown in an empty field whose components have different values. */
export const VARIED = "verschieden";

/** Lengths are entered and shown in metres, with three decimals, until the project units come. */
const LENGTH_DECIMALS = 3;

/** Whether `parameter` holds a number. */
export function isNumeric(parameter: ParameterDefinition): boolean {
  return ["length", "angle", "number", "integer"].includes(parameter.kind);
}

/** The label of the field of `parameter`, with the unit, e.g. „Dicke (m)“. */
export function fieldLabel(parameter: ParameterDefinition): string {
  switch (parameter.kind) {
    case "length":
      return `${parameter.label} (m)`;
    case "angle":
      return `${parameter.label} (°)`;
    default:
      return parameter.label;
  }
}

/** The fields as the dialog opens: each with the value of the components, empty if varied. */
export function initialForm(
  parameters: readonly ParameterDefinition[],
  values: readonly ObjectParameter[],
): ParameterForm {
  const form: Record<string, string> = {};
  for (const parameter of parameters) {
    const value = valueOf(values, parameter.key);
    form[parameter.key] = value === undefined || value.varied ? "" : text(parameter, value.value);
  }
  return form;
}

/**
 * The value the field of `parameter` holds: a number for a number field, a text for a
 * choice, a switch; `null` for none, `undefined` if the text is no valid value (no number,
 * a fraction for a whole number, outside the bounds) or the field is empty.
 */
export function fieldValue(
  parameter: ParameterDefinition,
  form: ParameterForm,
): ParameterValue | null | undefined {
  const entered = (form[parameter.key] ?? "").trim();
  if (isNumeric(parameter)) {
    if (entered === "") {
      return undefined;
    }
    const number = Number(entered.replace(",", "."));
    if (!Number.isFinite(number) || (parameter.kind === "integer" && !Number.isInteger(number))) {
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
 * condition, otherwise while the field it names holds one of its values.
 */
export function applies(
  parameter: ParameterDefinition,
  parameters: readonly ParameterDefinition[],
  form: ParameterForm,
): boolean {
  const condition = parameter.condition;
  if (condition === null) {
    return true;
  }
  const other = parameters.find((candidate) => candidate.key === condition.key);
  if (other === undefined) {
    return false;
  }
  const value = fieldValue(other, form);
  return value !== undefined && value !== null && condition.values.includes(value);
}

/**
 * Whether the field of `parameter` holds something that cannot be sent: no valid value,
 * while it was changed or the components had one value.
 */
export function isInvalid(
  parameter: ParameterDefinition,
  values: readonly ObjectParameter[],
  form: ParameterForm,
): boolean {
  if (fieldValue(parameter, form) !== undefined) {
    return false;
  }
  const value = valueOf(values, parameter.key);
  const untouchedVaried =
    (value === undefined || value.varied) && (form[parameter.key] ?? "") === "";
  return !untouchedVaried;
}

/**
 * What OK sends: the parameters whose field applies and holds another value than the
 * components had, in the order of the list; `null` while a field that applies is invalid.
 */
export function changedSettings(
  parameters: readonly ParameterDefinition[],
  values: readonly ObjectParameter[],
  form: ParameterForm,
): ParameterSetting[] | null {
  const settings: ParameterSetting[] = [];
  for (const parameter of parameters) {
    if (!applies(parameter, parameters, form)) {
      continue;
    }
    if (isInvalid(parameter, values, form)) {
      return null;
    }
    const value = fieldValue(parameter, form);
    if (value === undefined) {
      continue;
    }
    const before = valueOf(values, parameter.key);
    if (before === undefined || before.varied || before.value !== value) {
      settings.push({ key: parameter.key, value });
    }
  }
  return settings;
}

function valueOf(values: readonly ObjectParameter[], key: string): ObjectParameter | undefined {
  return values.find((value) => value.key === key);
}

/** `value` as the text of the field of `parameter`. */
function text(parameter: ParameterDefinition, value: ParameterValue | null): string {
  if (value === null) {
    return "";
  }
  if (typeof value === "number" && parameter.kind === "length") {
    return value.toFixed(LENGTH_DECIMALS);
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
