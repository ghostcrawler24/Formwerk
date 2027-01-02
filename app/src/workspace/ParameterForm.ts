import type {
  ObjectParameter,
  ParameterDefinition,
  ParameterGroup,
  ParameterSetting,
  ParameterValue,
  ProjectUnits,
} from "../backend/BackendClient";
import { roundToMillimetres } from "./Millimetres";
import { angleText, lengthSymbol, lengthText, parseLength, parseNumber } from "./Units";

/**
 * What the fields of a parameter list hold, by key: the text of a number field (a length in
 * the length unit of the project, an angle in its angle unit), the text of a text or colour
 * field, the value of a choice (`""` for none), `"true"` or `"false"` of a switch, the rows
 * of a table as JSON (see {@link TableRow}); `""` where the components have different values
 * and nothing was entered.
 */
export type ParameterForm = Readonly<Record<string, string>>;

/**
 * A row of a table field: what the field of each column holds, by key, like a
 * {@link ParameterForm}, and the values the row had when the dialog opened (`null` for a new
 * row). A cell that still shows its value as it was keeps it, even if it is shown rounded.
 * The cells of `original` that are no column, e.g. the position `row` the core gives each row
 * it reads, go back with the row unchanged, wherever it moved, so that the core keeps the
 * fields of the row the dialog does not show (#168).
 */
export interface TableRow {
  readonly cells: Readonly<Record<string, string>>;
  readonly original: readonly ParameterSetting[] | null;
}

/** The rows of the table field text `typed`; `null` if it holds none. */
export function tableRows(typed: string): TableRow[] | null {
  try {
    const rows: unknown = JSON.parse(typed);
    return Array.isArray(rows) ? (rows as TableRow[]) : null;
  } catch {
    return null;
  }
}

/** The text of a table field with `rows`. */
export function tableText(rows: readonly TableRow[]): string {
  return JSON.stringify(rows);
}

/**
 * A new row of a table with `columns`: the first option of a choice that needs a value, a
 * switch off, the other cells empty, also an optional choice, e.g. the Line Type of a layer's
 * boundary (#180).
 */
export function newRow(columns: readonly ParameterDefinition[]): TableRow {
  return {
    cells: Object.fromEntries(
      columns.map((column) => [
        column.key,
        column.kind === "switch"
          ? "false"
          : column.optional
            ? ""
            : (column.options[0]?.value ?? ""),
      ]),
    ),
    original: null,
  };
}

/**
 * The value of the cell of `column` in `row`: the value it had if it still shows it, else
 * like {@link fieldValue}.
 */
export function cellValue(
  column: ParameterDefinition,
  row: TableRow,
  units: ProjectUnits,
): ParameterValue | null | undefined {
  const typed = row.cells[column.key] ?? "";
  const original = row.original?.find((cell) => cell.key === column.key);
  if (original !== undefined && typed === text(column, original.value, units)) {
    return original.value;
  }
  return valueOfText(column, typed, units);
}

/** The cells of `row` as it was read that are no column of the table `parameter`. */
function cellsWithoutColumn(parameter: ParameterDefinition, row: TableRow): ParameterSetting[] {
  return (row.original ?? []).filter(
    (cell) => !parameter.columns.some((column) => column.key === cell.key),
  );
}

/** The groups in the order of the dialog, with their headings. */
export const PARAMETER_GROUPS: readonly {
  group: ParameterGroup;
  label: string;
}[] = [
  { group: "geometry", label: "Geometrie" },
  { group: "storeys", label: "Geschosse" },
  { group: "structure", label: "Aufbau" },
  // Of a stair (#603).
  { group: "rise", label: "Steigung" },
  { group: "construction", label: "Konstruktion" },
  { group: "steps", label: "Stufen" },
  { group: "landing", label: "Podest" },
  { group: "handrail", label: "Handlauf" },
  // Of a window or door (#331).
  { group: "placement", label: "Lage" },
  { group: "corner", label: "Eckfenster" },
  { group: "dimensions", label: "Maße" },
  { group: "shape", label: "Form" },
  { group: "height", label: "Höhe" },
  { group: "frame", label: "Rahmen" },
  { group: "division", label: "Teilung" },
  { group: "glazing", label: "Verglasung" },
  { group: "sill", label: "Fensterbank" },
  { group: "reveal", label: "Laibung" },
  { group: "leaf", label: "Türblatt" },
  { group: "doorFrame", label: "Zarge" },
  { group: "swing", label: "Aufschlag" },
  { group: "display", label: "Darstellung" },
  { group: "projectInfo", label: "Projektinfo" },
  { group: "units", label: "Einheiten" },
  { group: "elevation", label: "Höhenbezug" },
  { group: "slope", label: "Gefälle" },
  { group: "general", label: "Allgemein" },
  { group: "surfaces", label: "Oberflächen" },
];

/** The keys of the Surface of the left and of the right side of a wall (#187). */
const WALL_SIDE_KEYS = { left: "sideSurfaces.left", right: "sideSurfaces.right" } as const;

/**
 * `shown`, fields of one group in their order, with the Surfaces of the left and the right
 * side of a wall (#187) as „Außen“ and „Innen“, „Außen“ first: outside is the side of the
 * reference line, the right one with the Reference Side `right`, else the left one (also
 * centre, layer boundary and free). While `form` holds no Reference Side (walls with
 * different ones), they keep their labels „Links“ and „Rechts“.
 */
export function withWallSides(
  shown: readonly ParameterDefinition[],
  form: ParameterForm,
): readonly ParameterDefinition[] {
  const side = form.referenceSide ?? "";
  const left = shown.findIndex((parameter) => parameter.key === WALL_SIDE_KEYS.left);
  const right = shown.findIndex((parameter) => parameter.key === WALL_SIDE_KEYS.right);
  if (side === "" || left < 0 || right < 0) {
    return shown;
  }
  const [outside, inside] = side === "right" ? [right, left] : [left, right];
  const sides = shown.slice();
  sides[Math.min(left, right)] = { ...shown[outside]!, label: "Außen" };
  sides[Math.max(left, right)] = { ...shown[inside]!, label: "Innen" };
  return sides;
}

/** The key of the switch „Seiten einzeln“ of a wall and of its Surface „Alle Seiten“ (#196). */
const SEPARATE_SIDES = "separateSides";
const ALL_SIDES = "surface";

/** The keys of a wall's Top Storey and of its offsets at the bottom and at the top (#323). */
const TOP_STOREY = "topStorey";
const STOREY_OFFSETS = ["baseOffset", "topOffset"] as const;

/**
 * `form` with `text` entered into the field `key`. Choosing another Top Storey of a wall
 * (#323), from „keines“ or another Storey, sets „Versatz“ and „Versatz oben“ to 0 (in `units`),
 * like the core; both stay editable afterwards. Switching „Seiten einzeln“ of a wall on
 * (#196) fills every side with what „Alle Seiten“ holds; switching it off asks nothing:
 * „Alle Seiten“ holds again, and the sides, which then do not apply, are not sent.
 */
export function editedForm(
  form: ParameterForm,
  key: string,
  text: string,
  units?: ProjectUnits,
): ParameterForm {
  const edited = { ...form, [key]: text };
  if (key === TOP_STOREY && text !== "" && text !== form[key] && units !== undefined) {
    for (const offset of STOREY_OFFSETS.filter((offset) => offset in form)) {
      edited[offset] = lengthText(0, units);
    }
  }
  if (key === SEPARATE_SIDES && text === "true") {
    for (const side of Object.keys(form).filter((field) => field.startsWith("sideSurfaces."))) {
      edited[side] = form[ALL_SIDES] ?? "";
    }
  }
  return edited;
}

/** Shown in an empty field whose components have different values. */
export const VARIED = "verschieden";

/** Whether `parameter` holds a number, also a pen (#186), which is a whole number. */
export function isNumeric(parameter: ParameterDefinition): boolean {
  return ["length", "angle", "number", "integer", "pen"].includes(parameter.kind);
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
 * the length unit of `units`, in metres, rounded to millimetres), a text for a choice or a
 * text field, a switch; `null` for none, `undefined` if the text is no valid value (no
 * number, a fraction for a whole number, outside the bounds) or the field is empty.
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
  if (parameter.kind === "table") {
    const rows = tableRows(entered);
    if (rows === null) {
      return undefined;
    }
    const values: ParameterSetting[][] = [];
    for (const row of rows) {
      const cells: ParameterSetting[] = [];
      for (const column of parameter.columns) {
        const value = cellValue(column, row, units);
        if (value === undefined) {
          return undefined;
        }
        cells.push({ key: column.key, value });
      }
      values.push([...cells, ...cellsWithoutColumn(parameter, row)]);
    }
    return values;
  }
  if (isNumeric(parameter)) {
    if (entered === "" && parameter.optional) {
      return null;
    }
    const typedNumber =
      parameter.kind === "length" ? parseLength(entered, units) : parseNumber(entered);
    // A length, also a sum like „1/3“, goes to the kernel rounded to millimetres.
    const number =
      typedNumber !== null && parameter.kind === "length"
        ? roundToMillimetres(typedNumber)
        : typedNumber;
    const whole = parameter.kind === "integer" || parameter.kind === "pen";
    if (number === null || (whole && !Number.isInteger(number))) {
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
 * value, e.g. „verschieden“. A field that does not apply itself holds none of the values: so
 * not with a plain condition (#333: the widths of the frame of an empty window, whose choice
 * of coupled widths does not apply), but with `negated` (the swing side of a hinged door, whose
 * kind of sliding does not apply, Review M5.1).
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
  if (!applies(other, parameters, form, units)) {
    return condition.negated;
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
    if (before === undefined || before.varied || !sameValue(shown, value)) {
      settings.push({ key: parameter.key, value });
    }
  }
  return settings;
}

/** Whether `a` and `b` are the same value, the rows of a table cell by cell. */
function sameValue(a: ParameterValue | null | undefined, b: ParameterValue | null): boolean {
  return a === b || (Array.isArray(a) && Array.isArray(b) && JSON.stringify(a) === JSON.stringify(b));
}

/**
 * The field `key` among `values`, the values of an entry or component, the settings of a
 * row of a table or the parameters of a list; `undefined` without it.
 */
export function valueOf<T extends { readonly key: string }>(
  values: readonly T[],
  key: string,
): T | undefined {
  return values.find((value) => value.key === key);
}

/** `value` as the text of the field of `parameter`, lengths and angles in `units`. */
function text(
  parameter: ParameterDefinition,
  value: ParameterValue | null,
  units: ProjectUnits,
): string {
  if (parameter.kind === "table") {
    const rows = Array.isArray(value) ? value : [];
    return tableText(
      rows.map((row) => ({
        cells: Object.fromEntries(
          parameter.columns.map((column) => [
            column.key,
            text(column, row.find((cell) => cell.key === column.key)?.value ?? null, units),
          ]),
        ),
        original: row,
      })),
    );
  }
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

/** Whether `number` lies within the bounds of `parameter`; without any, every number does. */
export function withinBounds(parameter: ParameterDefinition, number: number): boolean {
  const { min, max } = parameter;
  if (min !== null && (min.inclusive ? number < min.value : number <= min.value)) {
    return false;
  }
  return max === null || (max.inclusive ? number <= max.value : number < max.value);
}
