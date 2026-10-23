import type { ObjectParameter, ParameterDefinition, ProjectUnits } from "../backend/BackendClient";
import {
  PARAMETER_GROUPS,
  VARIED,
  applies,
  cellValue,
  fieldLabel,
  isInvalid,
  isNumeric,
  newRow,
  tableRows,
  tableText,
  type ParameterForm,
  type TableRow,
  withWallSides,
} from "./ParameterForm";
import { useUnits } from "./Units";

/**
 * The building block „Parameterliste“: a form built from a parameter list alone, without
 * code of its own per tool. Each group with a field that applies is a fieldset with its
 * heading (Geometrie, Geschosse, Aufbau, Darstellung; Projektinfo, Einheiten, Höhenbezug;
 * Allgemein; Oberflächen, with „Außen“ and „Innen“ after the Reference Side, see
 * {@link withWallSides}); a field whose condition does not hold with the fields as they are
 * is left out. Numbers are text fields (lengths in the length unit of the project, see
 * {@link useUnits}, angles in °, with its decimals), texts text fields, colours colour
 * fields, choices, CAD Attributes and Storeys lists to choose from, a switch a checkbox. A
 * table (e.g. the layers of an Assembly) has a row per entry with a field per column,
 * buttons to move a row up or down or remove it, and „Zeile hinzufügen“. A field whose
 * components have different `values` starts empty with „verschieden“; one that holds no
 * valid value (no number, outside the bounds, nothing chosen) is marked. What the fields
 * hold is `form`, kept by the caller; each entry goes to `onEdit` with the key and the new
 * text. See {@link changedSettings} for what OK sends.
 */
export function ParameterList({
  parameters,
  values,
  form,
  onEdit,
}: {
  parameters: readonly ParameterDefinition[];
  values: readonly ObjectParameter[];
  form: ParameterForm;
  onEdit: (key: string, text: string) => void;
}) {
  const units = useUnits();
  return (
    <div className="parameter-list">
      {PARAMETER_GROUPS.map(({ group, label }) => {
        const shown = withWallSides(
          parameters.filter(
            (parameter) =>
              parameter.group === group && applies(parameter, parameters, form, units),
          ),
          form,
        );
        if (shown.length === 0) {
          return null;
        }
        return (
          <fieldset key={group} className="parameter-group">
            <legend>{label}</legend>
            {shown.map((parameter) =>
              parameter.kind === "table" ? (
                <TableField
                  key={parameter.key}
                  parameter={parameter}
                  text={form[parameter.key] ?? ""}
                  units={units}
                  onEdit={(text) => onEdit(parameter.key, text)}
                />
              ) : (
                <ParameterField
                  key={parameter.key}
                  parameter={parameter}
                  varied={values.find((value) => value.key === parameter.key)?.varied ?? false}
                  text={form[parameter.key] ?? ""}
                  units={units}
                  invalid={isInvalid(parameter, values, form, units)}
                  onEdit={(text) => onEdit(parameter.key, text)}
                />
              ),
            )}
          </fieldset>
        );
      })}
    </div>
  );
}

/** The field of one parameter with its label. */
function ParameterField({
  parameter,
  varied,
  text,
  units,
  invalid,
  onEdit,
}: {
  parameter: ParameterDefinition;
  varied: boolean;
  text: string;
  units: ProjectUnits;
  invalid: boolean;
  onEdit: (text: string) => void;
}) {
  const label = fieldLabel(parameter, units);
  return (
    <label className="parameter-field">
      <span>{label}</span>
      <FieldInput
        parameter={parameter}
        label={label}
        varied={varied}
        text={text}
        invalid={invalid}
        onEdit={onEdit}
      />
    </label>
  );
}

/** The input of a field or of a cell of a table, named `label`. */
function FieldInput({
  parameter,
  label,
  varied,
  text,
  invalid,
  onEdit,
}: {
  parameter: ParameterDefinition;
  label: string;
  varied: boolean;
  text: string;
  invalid: boolean;
  onEdit: (text: string) => void;
}) {
  if (parameter.kind === "text") {
    return (
      <input
        className="field-input"
        type="text"
        aria-label={label}
        aria-invalid={invalid}
        placeholder={varied ? VARIED : undefined}
        value={text}
        onChange={(event) => onEdit(event.target.value)}
      />
    );
  }
  if (isNumeric(parameter)) {
    return (
      <input
        className="field-input"
        type="text"
        inputMode="decimal"
        aria-label={label}
        aria-invalid={invalid}
        placeholder={varied ? VARIED : undefined}
        value={text}
        onChange={(event) => onEdit(event.target.value)}
      />
    );
  }
  if (parameter.kind === "switch") {
    return (
      <input
        type="checkbox"
        aria-label={label}
        checked={text === "true"}
        onChange={(event) => onEdit(event.target.checked ? "true" : "false")}
      />
    );
  }
  if (parameter.kind === "color") {
    return (
      <input
        className="field-color"
        type="color"
        aria-label={label}
        aria-invalid={invalid}
        value={/^#[0-9a-fA-F]{6}$/.test(text) ? text : "#000000"}
        onChange={(event) => onEdit(event.target.value)}
      />
    );
  }
  // An empty entry for none („keines“ for a Storey), for „verschieden“, or while nothing is
  // chosen.
  const none = parameter.kind === "storey" ? "keines" : "–";
  const empty = varied ? VARIED : parameter.optional ? none : text === "" ? "" : null;
  return (
    <select
      className="field-input"
      aria-label={label}
      aria-invalid={invalid}
      value={text}
      onChange={(event) => onEdit(event.target.value)}
    >
      {empty === null ? null : <option value="">{empty}</option>}
      {parameter.options.map((option) => (
        <option key={option.value} value={option.value}>
          {option.label}
        </option>
      ))}
    </select>
  );
}

/**
 * The field of a table: a row per entry with a field per column, each named with its row
 * (e.g. „Dicke (m) in Zeile 2“), buttons to move a row and to remove it, and „Zeile
 * hinzufügen“ below.
 */
function TableField({
  parameter,
  text,
  units,
  onEdit,
}: {
  parameter: ParameterDefinition;
  text: string;
  units: ProjectUnits;
  onEdit: (text: string) => void;
}) {
  const rows = tableRows(text) ?? [];
  const edit = (next: TableRow[]) => onEdit(tableText(next));
  const move = (index: number, by: number) => {
    const next = [...rows];
    const [row] = next.splice(index, 1);
    next.splice(index + by, 0, row);
    edit(next);
  };
  return (
    <div className="parameter-field parameter-table">
      <span>{parameter.label}</span>
      <table aria-label={parameter.label}>
        <thead>
          <tr>
            {parameter.columns.map((column) => (
              <th key={column.key}>{fieldLabel(column, units)}</th>
            ))}
            <th />
          </tr>
        </thead>
        <tbody>
          {rows.map((row, index) => (
            // Rows have no identity of their own; their place is what they are.
            <tr key={index}>
              {parameter.columns.map((column) => (
                <td key={column.key}>
                  <FieldInput
                    parameter={column}
                    label={`${fieldLabel(column, units)} in Zeile ${index + 1}`}
                    varied={false}
                    text={row.cells[column.key] ?? ""}
                    invalid={cellValue(column, row, units) === undefined}
                    onEdit={(cell) =>
                      edit(
                        rows.map((other, at) =>
                          at === index
                            ? { ...other, cells: { ...other.cells, [column.key]: cell } }
                            : other,
                        ),
                      )
                    }
                  />
                </td>
              ))}
              <td className="table-row-buttons">
                <button
                  type="button"
                  className="btn"
                  aria-label={`Zeile ${index + 1} nach oben`}
                  disabled={index === 0}
                  onClick={() => move(index, -1)}
                >
                  ↑
                </button>
                <button
                  type="button"
                  className="btn"
                  aria-label={`Zeile ${index + 1} nach unten`}
                  disabled={index === rows.length - 1}
                  onClick={() => move(index, 1)}
                >
                  ↓
                </button>
                <button
                  type="button"
                  className="btn"
                  aria-label={`Zeile ${index + 1} entfernen`}
                  onClick={() => edit(rows.filter((_, at) => at !== index))}
                >
                  ×
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <button
        type="button"
        className="btn"
        onClick={() => edit([...rows, newRow(parameter.columns)])}
      >
        Zeile hinzufügen
      </button>
    </div>
  );
}
