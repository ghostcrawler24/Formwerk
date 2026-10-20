import type { ObjectParameter, ParameterDefinition, ProjectUnits } from "../backend/BackendClient";
import {
  PARAMETER_GROUPS,
  VARIED,
  applies,
  fieldLabel,
  isInvalid,
  isNumeric,
  type ParameterForm,
} from "./ParameterForm";
import { useUnits } from "./Units";

/**
 * The building block „Parameterliste“: a form built from a parameter list alone, without
 * code of its own per tool. Each group with a field that applies is a fieldset with its
 * heading (Geometrie, Geschosse, Aufbau, Darstellung; Projektinfo, Einheiten, Höhenbezug); a
 * field whose condition does not hold with the fields as they are is left out. Numbers are
 * text fields (lengths in the length unit of the project, see {@link useUnits}, angles in
 * °, with its decimals), texts text fields, choices, CAD Attributes and Storeys lists to
 * choose from, a switch a checkbox. A field
 * whose components have different `values` starts empty with „verschieden“; one that holds
 * no valid value (no number, outside the bounds, nothing chosen) is marked. What the fields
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
        const shown = parameters.filter(
          (parameter) =>
            parameter.group === group && applies(parameter, parameters, form, units),
        );
        if (shown.length === 0) {
          return null;
        }
        return (
          <fieldset key={group} className="parameter-group">
            <legend>{label}</legend>
            {shown.map((parameter) => (
              <ParameterField
                key={parameter.key}
                parameter={parameter}
                varied={values.find((value) => value.key === parameter.key)?.varied ?? false}
                text={form[parameter.key] ?? ""}
                units={units}
                invalid={isInvalid(parameter, values, form, units)}
                onEdit={(text) => onEdit(parameter.key, text)}
              />
            ))}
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
  let field;
  if (parameter.kind === "text") {
    field = (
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
  } else if (isNumeric(parameter)) {
    field = (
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
  } else if (parameter.kind === "switch") {
    field = (
      <input
        type="checkbox"
        aria-label={label}
        checked={text === "true"}
        onChange={(event) => onEdit(event.target.checked ? "true" : "false")}
      />
    );
  } else {
    // An empty entry for none („keines“ for a Storey), for „verschieden“, or while nothing is
    // chosen.
    const none = parameter.kind === "storey" ? "keines" : "–";
    const empty = varied ? VARIED : parameter.optional ? none : text === "" ? "" : null;
    field = (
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
  return (
    <label className="parameter-field">
      <span>{label}</span>
      {field}
    </label>
  );
}
