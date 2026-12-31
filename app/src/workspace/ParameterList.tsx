import { useState, type ReactNode } from "react";

import type {
  CadAttributeList,
  ObjectParameter,
  ParameterDefinition,
  ProjectUnits,
  TableGrid,
} from "../backend/BackendClient";
import { SymbolButton } from "../layout/SymbolButton";
import { PreviewSelect } from "../preview";
import { hasPreviews, previewOptions, useCadAttributeLists } from "./AttributePreviews";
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
import "./ParameterList.css";

/**
 * The building block „Parameterliste“: a form built from a parameter list alone, without
 * code of its own per tool. Each group with a field that applies is a fieldset with its
 * heading (Geometrie, Geschosse, Aufbau, Darstellung; Projektinfo, Einheiten, Höhenbezug, Gefälle;
 * Allgemein; Oberflächen, with „Außen“ and „Innen“ after the Reference Side, see
 * {@link withWallSides}); a field whose condition does not hold with the fields as they are
 * is left out. Numbers are text fields (lengths in the length unit of the project, see
 * {@link useUnits}, angles in °, with its decimals), texts text fields, colours colour
 * fields, choices, CAD Attributes and Storeys lists to choose from, a switch a checkbox. A
 * pen and a reference to a Hatch Pattern, Building Material, Surface, Assembly or Line Type
 * is a choice with preview ({@link PreviewSelect}, #186), drawn from the CAD Attributes of the
 * project, which the list loads for it. A
 * table (e.g. the layers of an Assembly) has a row per entry with a field per column,
 * buttons to move a row up or down or remove it, and „Zeile hinzufügen“, its detail columns
 * below it for the chosen row (see {@link TableField}, #275); a table with fixed
 * rows that the kernel shows as a grid (the pens of a Pen Set, #185) is a grid of its rows
 * with the fields of the chosen one beside it (see {@link TableGridField}). A field whose
 * components have different `values` starts empty with „verschieden“; one that holds no
 * valid value (no number, outside the bounds, nothing chosen) is marked. What the fields
 * hold is `form`, kept by the caller; each entry goes to `onEdit` with the key and the new
 * text. See {@link changedSettings} for what OK sends.
 *
 * A value of a window or door that overrides its type (`origin` `override`, #345) is marked:
 * its field stands in a group named „<Feld>: überschrieben“, with the buttons „In Typ
 * übernehmen“ and „Auf Typ zurücksetzen“ beside it where `typeValues` is given.
 *
 * With `markInherited` a value it has from the type (`origin` `type`) says „aus dem Typ“ (#648).
 *
 * With `branch` it shows components on that Model Branch only to look at (#472): the previews are
 * drawn from the CAD Attributes of the branch, and every field is locked, whatever its kind. It
 * shows its value, a preview folds out nothing, a table keeps its rows; only the row of a table
 * can still be chosen, to look at its details.
 */
export function ParameterList({
  parameters: given,
  values,
  form,
  onEdit,
  typeValues,
  markInherited = false,
  branch,
}: {
  parameters: readonly ParameterDefinition[];
  values: readonly ObjectParameter[];
  form: ParameterForm;
  onEdit: (key: string, text: string) => void;
  typeValues?: TypeValueActions;
  markInherited?: boolean;
  branch?: string;
}) {
  const units = useUnits();
  const parameters = branch === undefined ? given : given.map(locked);
  const attributes = useCadAttributeLists(
    parameters.some(
      (parameter) => hasPreviews(parameter) || parameter.columns.some(hasPreviews),
    ),
    branch,
  );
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
            {shown.map((parameter) => {
              const field = parameter.kind === "table" && parameter.grid != null ? (
                <TableGridField
                  key={parameter.key}
                  parameter={parameter}
                  grid={parameter.grid}
                  text={form[parameter.key] ?? ""}
                  units={units}
                  attributes={attributes}
                  onEdit={(text) => onEdit(parameter.key, text)}
                />
              ) : parameter.kind === "table" ? (
                <TableField
                  key={parameter.key}
                  parameter={parameter}
                  text={form[parameter.key] ?? ""}
                  units={units}
                  attributes={attributes}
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
                  attributes={attributes}
                  onEdit={(text) => onEdit(parameter.key, text)}
                />
              );
              const origin = values.find((value) => value.key === parameter.key)?.origin;
              return origin === "override" ? (
                <OverriddenField
                  key={parameter.key}
                  label={fieldLabel(parameter, units)}
                  onTake={typeValues === undefined ? undefined : () => typeValues.onTake(parameter.key)}
                  onReset={typeValues === undefined ? undefined : () => typeValues.onReset(parameter.key)}
                >
                  {field}
                </OverriddenField>
              ) : markInherited && origin === "type" ? (
                <div key={parameter.key} className="parameter-inherited">
                  {field}
                  <span className="parameter-origin">aus dem Typ</span>
                </div>
              ) : (
                field
              );
            })}
          </fieldset>
        );
      })}
    </div>
  );
}

/** `parameter` and its columns only to look at, like a computed value. */
function locked(parameter: ParameterDefinition): ParameterDefinition {
  return { ...parameter, readOnly: true, columns: parameter.columns.map(locked) };
}

/** What the buttons at a value that overrides the type of a window or door do (#345). */
export interface TypeValueActions {
  /** „In Typ übernehmen“ of the value `key`. */
  readonly onTake: (key: string) => void;
  /** „Auf Typ zurücksetzen“ of the value `key`. */
  readonly onReset: (key: string) => void;
}

/**
 * The field `children` of a value that overrides the type (#345), marked: a group named
 * „`label`: überschrieben“, with „In Typ übernehmen“ and „Auf Typ zurücksetzen“ beside the field
 * where they are given.
 */
function OverriddenField({
  label,
  onTake,
  onReset,
  children,
}: {
  label: string;
  onTake?: () => void;
  onReset?: () => void;
  children: ReactNode;
}) {
  return (
    <div className="parameter-overridden" role="group" aria-label={`${label}: überschrieben`}>
      {children}
      {onTake === undefined || onReset === undefined ? null : (
        <div className="parameter-type-actions">
          <SymbolButton
            icon="take-into-type"
            name="In Typ übernehmen"
            size={16}
            className="btn parameter-type-action"
            onClick={onTake}
          />
          <SymbolButton
            icon="reset-to-type"
            name="Auf Typ zurücksetzen"
            size={16}
            className="btn parameter-type-action"
            onClick={onReset}
          />
        </div>
      )}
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
  attributes,
  onEdit,
}: {
  parameter: ParameterDefinition;
  varied: boolean;
  text: string;
  units: ProjectUnits;
  invalid: boolean;
  attributes: readonly CadAttributeList[] | null;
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
        attributes={attributes}
        onEdit={onEdit}
      />
    </label>
  );
}

/**
 * The input of a field or of a cell of a table, named `label`; a choice with preview from
 * `attributes` (see {@link hasPreviews}). A computed value, e.g. the frame size of a window
 * (#333) or the direction of rotation of a door (#335), and every one of a list only to look at
 * (#472) is shown and not changed.
 */
function FieldInput({
  parameter,
  label,
  varied,
  text,
  invalid,
  attributes,
  onEdit,
}: {
  parameter: ParameterDefinition;
  label: string;
  varied: boolean;
  text: string;
  invalid: boolean;
  attributes: readonly CadAttributeList[] | null;
  onEdit: (text: string) => void;
}) {
  const readOnly = parameter.readOnly === true;
  // An empty entry for none („keines“ for a Storey), for „verschieden“, or while nothing is
  // chosen.
  const none = parameter.kind === "storey" ? "keines" : "–";
  const empty = varied ? VARIED : parameter.optional ? none : text === "" ? "" : null;
  if (hasPreviews(parameter)) {
    const options = previewOptions(parameter, attributes);
    return (
      <PreviewSelect
        className="field-input"
        label={label}
        value={text}
        invalid={invalid}
        disabled={readOnly}
        options={empty === null ? options : [{ value: "", label: empty, preview: null }, ...options]}
        onChoose={onEdit}
      />
    );
  }
  if (parameter.kind === "text") {
    return (
      <input
        className="field-input"
        type="text"
        readOnly={readOnly}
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
        readOnly={readOnly}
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
        disabled={readOnly}
        checked={text === "true"}
        onChange={(event) => onEdit(event.target.checked ? "true" : "false")}
      />
    );
  }
  if (parameter.kind === "color") {
    // The colour of a Renovation Status of an Umbau-Filter (#587) and the colour and fill of an
    // Override-Regel (#590) may be empty: the input has no „none“, so a switch beside it sets or
    // removes it, with „verschieden“ behind it where the components do not agree (#592).
    const removable =
      parameter.optional && /^((existing|demolish|new)\.color|color|fill)$/.test(parameter.key);
    const input = (
      <input
        className="field-color"
        type="color"
        aria-label={label}
        disabled={readOnly || (removable && text === "")}
        aria-invalid={invalid}
        value={/^#[0-9a-fA-F]{6}$/.test(text) ? text : "#000000"}
        onChange={(event) => onEdit(event.target.value)}
      />
    );
    return !removable ? (
      input
    ) : (
      <span className="field-optional-color">
        <input
          type="checkbox"
          aria-label={`${label} festlegen`}
          disabled={readOnly}
          checked={text !== ""}
          onChange={(event) => onEdit(event.target.checked ? "#000000" : "")}
        />
        {input}
        {varied ? <span className="field-varied">{VARIED}</span> : null}
      </span>
    );
  }
  return (
    <select
      className="field-input"
      aria-label={label}
      aria-invalid={invalid}
      disabled={readOnly}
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
 * Which row of a table with `count` rows is chosen (#275): the first at the start, a new row
 * once added, after removing the chosen row its neighbour, a moved row stays chosen. `at` is
 * the chosen row, -1 without rows.
 */
function useChosenRow(count: number) {
  const [chosen, setChosen] = useState(0);
  const at = Math.min(chosen, count - 1);
  return {
    at,
    choose: setChosen,
    afterAdd: () => setChosen(count),
    // The chosen row stays chosen, wherever it moved.
    afterMove: (index: number, by: number) =>
      setChosen(at === index ? index + by : at === index + by ? index : at),
    // The neighbour of the chosen row takes its place: the one after it, the last the one
    // before it.
    afterRemove: (index: number) =>
      setChosen(index < at || at === count - 1 ? Math.max(at - 1, 0) : at),
  };
}

/**
 * The field of a table: a row per entry with a field per column, each named with its row
 * (e.g. „Dicke (m) in Zeile 2“), buttons to move a row and to remove it, and „Zeile
 * hinzufügen“ below. A table with detail columns (the lines and the hatch of the layers of
 * an Assembly, #275) shows only its other columns in the row, which starts with a button to
 * choose it („Schicht 2 wählen“, with the name of a row from the kernel, „Zeile“ without
 * one); the focus in a field of a row chooses it, too. Below the table stand the fields of
 * the detail columns of the chosen row in the group named after it („Schicht 2“), like the
 * fields beside the grid of a Pen Set (#185). The first row is chosen at the start, a new
 * row is chosen, after removing the chosen row its neighbour is, a moved row stays chosen;
 * without rows there is no group. Only to look at (#472), its rows can be chosen, not added,
 * moved or removed.
 */
function TableField({
  parameter,
  text,
  units,
  attributes,
  onEdit,
}: {
  parameter: ParameterDefinition;
  text: string;
  units: ProjectUnits;
  attributes: readonly CadAttributeList[] | null;
  onEdit: (text: string) => void;
}) {
  const rows = tableRows(text) ?? [];
  const { at, choose, afterAdd, afterMove, afterRemove } = useChosenRow(rows.length);
  const details = parameter.columns.filter((column) => column.detail === true);
  const columns = parameter.columns.filter((column) => column.detail !== true);
  const choosing = details.length > 0;
  const rowName = parameter.rowLabel ?? "Zeile";
  const readOnly = parameter.readOnly === true;
  const edit = (next: TableRow[]) => onEdit(tableText(next));
  const editCell = (index: number, key: string, cell: string) =>
    edit(
      rows.map((other, place) =>
        place === index ? { ...other, cells: { ...other.cells, [key]: cell } } : other,
      ),
    );
  const move = (index: number, by: number) => {
    const next = [...rows];
    const [moved] = next.splice(index, 1);
    next.splice(index + by, 0, moved);
    afterMove(index, by);
    edit(next);
  };
  const remove = (index: number) => {
    afterRemove(index);
    edit(rows.filter((_, place) => place !== index));
  };
  return (
    <div className="parameter-field parameter-table">
      <span>{parameter.label}</span>
      <table aria-label={parameter.label}>
        <thead>
          <tr>
            {choosing && <th />}
            {columns.map((column) => (
              <th key={column.key}>{fieldLabel(column, units)}</th>
            ))}
            <th />
          </tr>
        </thead>
        <tbody>
          {rows.map((other, index) => (
            // Rows have no identity of their own; their place is what they are.
            <tr key={index} onFocus={choosing ? () => choose(index) : undefined}>
              {choosing && (
                <td>
                  <button
                    type="button"
                    className="btn table-row-choose"
                    aria-label={`${rowName} ${index + 1} wählen`}
                    aria-pressed={index === at}
                    onClick={() => choose(index)}
                  >
                    {index + 1}
                  </button>
                </td>
              )}
              {columns.map((column) => (
                <td key={column.key}>
                  <FieldInput
                    parameter={column}
                    label={`${fieldLabel(column, units)} in Zeile ${index + 1}`}
                    varied={false}
                    text={other.cells[column.key] ?? ""}
                    invalid={cellValue(column, other, units) === undefined}
                    attributes={attributes}
                    onEdit={(cell) => editCell(index, column.key, cell)}
                  />
                </td>
              ))}
              <td className="table-row-buttons">
                <button
                  type="button"
                  className="btn"
                  aria-label={`Zeile ${index + 1} nach oben`}
                  disabled={readOnly || index === 0}
                  onClick={() => move(index, -1)}
                >
                  ↑
                </button>
                <button
                  type="button"
                  className="btn"
                  aria-label={`Zeile ${index + 1} nach unten`}
                  disabled={readOnly || index === rows.length - 1}
                  onClick={() => move(index, 1)}
                >
                  ↓
                </button>
                <button
                  type="button"
                  className="btn"
                  aria-label={`Zeile ${index + 1} entfernen`}
                  disabled={readOnly}
                  onClick={() => remove(index)}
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
        disabled={readOnly}
        onClick={() => {
          afterAdd();
          edit([...rows, newRow(parameter.columns)]);
        }}
      >
        Zeile hinzufügen
      </button>
      {choosing && rows[at] !== undefined && (
        <TableDetail
          name={`${rowName} ${at + 1}`}
          columns={details}
          row={rows[at]}
          units={units}
          attributes={attributes}
          onEdit={(key, cell) => editCell(at, key, cell)}
        />
      )}
    </div>
  );
}

/**
 * The group `name` (e.g. „Schicht 2“) with a field for each detail column of the chosen `row`
 * of a table, named by its column only (#275).
 */
function TableDetail({
  name,
  columns,
  row,
  units,
  attributes,
  onEdit,
}: {
  name: string;
  columns: readonly ParameterDefinition[];
  row: TableRow;
  units: ProjectUnits;
  attributes: readonly CadAttributeList[] | null;
  onEdit: (key: string, cell: string) => void;
}) {
  return (
    <div role="group" aria-label={name} className="table-detail">
      <span className="table-detail-name">{name}</span>
      {columns.map((column) => (
        <label key={column.key} className="parameter-field">
          <span>{fieldLabel(column, units)}</span>
          <FieldInput
            parameter={column}
            label={fieldLabel(column, units)}
            varied={false}
            text={row.cells[column.key] ?? ""}
            invalid={cellValue(column, row, units) === undefined}
            attributes={attributes}
            onEdit={(cell) => onEdit(column.key, cell)}
          />
        </label>
      ))}
    </div>
  );
}

/**
 * The field of a table with fixed rows shown as a grid (#185), e.g. the 255 pens of a Pen
 * Set: a field per row, named with the cell of the column `grid.label` (the number of the
 * pen), filled with the colour of the column `grid.color`, with the cell of the column
 * `grid.title` (the description) as its title. A click chooses the row, the first at the
 * start; beside the grid stand the fields of its other columns (e.g. „Farbe“, „Dicke (mm)“,
 * „Beschreibung“) under the label and cell of the row („Nummer 9“). No row is added,
 * removed or moved, and the label of a row does not change.
 */
function TableGridField({
  parameter,
  grid,
  text,
  units,
  attributes,
  onEdit,
}: {
  parameter: ParameterDefinition;
  grid: TableGrid;
  text: string;
  units: ProjectUnits;
  attributes: readonly CadAttributeList[] | null;
  onEdit: (text: string) => void;
}) {
  const rows = tableRows(text) ?? [];
  const [chosen, setChosen] = useState(0);
  const at = Math.min(chosen, rows.length - 1);
  const row = rows[at];
  const label = parameter.columns.find((column) => column.key === grid.label);
  const name = row === undefined ? "" : `${label?.label ?? ""} ${row.cells[grid.label] ?? ""}`;
  return (
    <div className="parameter-field parameter-grid">
      <span>{parameter.label}</span>
      <div className="table-grid-body">
        <div role="group" aria-label={parameter.label} className="table-grid">
          {rows.map((other, index) => {
            const color = other.cells[grid.color] ?? "";
            return (
              // Rows have no identity of their own; their place is what they are.
              <button
                key={index}
                type="button"
                className="table-grid-field"
                aria-pressed={index === at}
                title={other.cells[grid.title] ?? ""}
                style={{ backgroundColor: color, color: readableOn(color) }}
                onClick={() => setChosen(index)}
              >
                {other.cells[grid.label] ?? ""}
              </button>
            );
          })}
        </div>
        {row !== undefined && (
          <div role="group" aria-label={name} className="table-grid-row">
            <span className="table-grid-name">{name}</span>
            {parameter.columns
              .filter((column) => column.key !== grid.label)
              .map((column) => (
                <label key={column.key} className="parameter-field">
                  <span>{fieldLabel(column, units)}</span>
                  <FieldInput
                    parameter={column}
                    label={fieldLabel(column, units)}
                    varied={false}
                    text={row.cells[column.key] ?? ""}
                    invalid={cellValue(column, row, units) === undefined}
                    attributes={attributes}
                    onEdit={(cell) =>
                      onEdit(
                        tableText(
                          rows.map((other, index) =>
                            index === at
                              ? { ...other, cells: { ...other.cells, [column.key]: cell } }
                              : other,
                          ),
                        ),
                      )
                    }
                  />
                </label>
              ))}
          </div>
        )}
      </div>
    </div>
  );
}

/** Black or white, whichever reads better on the colour `color` (`#rrggbb`). */
function readableOn(color: string): string {
  const channels = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(color);
  if (channels === null) {
    return "#000000";
  }
  const [red, green, blue] = channels.slice(1).map((channel) => parseInt(channel, 16));
  return 0.299 * red + 0.587 * green + 0.114 * blue > 140 ? "#000000" : "#ffffff";
}
