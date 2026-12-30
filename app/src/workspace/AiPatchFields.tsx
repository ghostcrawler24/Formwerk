import { useState } from "react";

import type {
  AiPatch,
  AiPatchedField,
  ParameterChange,
  ParameterState,
  ProjectUnits,
} from "../backend/BackendClient";
import { parameterName, parameterText, stateText } from "./GitWorkingChanges";
import { angleText, lengthWithSymbol, useUnits } from "./Units";

/**
 * So many fields of an entry stand in it; the others are counted (those of a patch stand in its
 * details).
 */
export const SHOWN_FIELDS = 5;

/** So many characters of a value stand in the entry; the whole of it in the details. */
const SHOWN_LENGTH = 80;

/**
 * What an AI Patch (#513) changes, for a user who knows no JSON (#514): each field as „Name:
 * „Wand“ → „Mauer““, by its label or, without one, by its JSON Pointer, under the name of its
 * entry when the patch changes several; then its file and how many components use a changed CAD
 * Attribute. It stands in the button of an entry, so it holds nothing to click on; the
 * details are {@link AiPatchDetails}.
 */
export function AiPatchFields({ patch }: { patch: AiPatch }) {
  const units = useUnits();
  const fields = patch.entries.flatMap((entry) =>
    entry.fields.map((field, index) => ({
      field,
      heading: index === 0 ? entry.name : null,
    })),
  );
  const more = fields.length - SHOWN_FIELDS;
  return (
    <>
      {fields.slice(0, SHOWN_FIELDS).map(({ field, heading }) => (
        <span key={field.pointer} className="ai-patch-field">
          {heading !== null && patch.entries.length > 1 ? (
            <span className="ai-patch-entry">{heading}</span>
          ) : null}
          <span>
            {`${field.label ?? field.pointer}: `}
            <FieldValues field={field} units={units} />
          </span>
        </span>
      ))}
      <AiMoreFields more={more} />
      <span className="ai-change-detail">{`Datei ${patch.file}`}</span>
      {patch.file.startsWith("cad/") && patch.components.length > 0 ? (
        <span className="ai-change-detail">
          {patch.components.length === 1
            ? "Verwendet von 1 Bauteil"
            : `Verwendet von ${patch.components.length} Bauteilen`}
        </span>
      ) : null}
    </>
  );
}

/** „und 2 weitere Felder“ below the fields shown; nothing without more. */
export function AiMoreFields({ more }: { more: number }) {
  return more > 0 ? (
    <span className="ai-change-detail">
      {more === 1 ? "und 1 weiteres Feld" : `und ${more} weitere Felder`}
    </span>
  ) : null;
}

/**
 * A field a command changes of a component (#612), written like a field of a patch,
 * „Laufbreite: 1.00 m → 1.20 m“; an axis, e.g. a Walking Line, and connections as the Working
 * Changes write them.
 */
export function AiCommandField({ parameter }: { parameter: ParameterChange }) {
  const units = useUnits();
  const { path, label, kind, before, after } = parameter;
  return (
    <span className="ai-patch-field">
      <span>
        {kind === "axis" || kind === "connection" || kind === "connections" ? (
          parameterText(parameter, units)
        ) : (
          <>
            {`${parameterName(parameter)}: `}
            <FieldValues field={{ pointer: path, label, kind, before, after }} units={units} />
          </>
        )}
      </span>
    </span>
  );
}

/** The value of `field` before and after; says so when both look the same once shortened. */
function FieldValues({ field, units }: { field: AiPatchedField; units: ProjectUnits }) {
  const before = valueText(field.before, field.beforeName, field, units);
  const after =
    field.after.state === "missing"
      ? "entfernt"
      : valueText(field.after, field.afterName, field, units);
  return (
    <>
      <Swatch field={field} state={field.before} />
      {`${before} → `}
      <Swatch field={field} state={field.after} />
      {after}
      {before === after ? " (Unterschied in den Details)" : null}
    </>
  );
}

/** The colour of `state` as a small square, for a field that is a colour. */
function Swatch({ field, state }: { field: AiPatchedField; state: ParameterState }) {
  return field.kind === "color" &&
    state.state === "set" &&
    typeof state.value === "string" &&
    /^#[0-9a-f]{6}$/i.test(state.value) ? (
    <span className="ai-patch-swatch" style={{ backgroundColor: state.value }} aria-hidden="true" />
  ) : null;
}

/**
 * A value of `field` as the entry shows it: the `name` of a choice or reference, „(leer)“ for
 * none, a free text in quotes, a length or an angle with its unit, anything else like the
 * Working Changes ({@link stateText}); cut at {@link SHOWN_LENGTH} characters.
 */
function valueText(
  state: ParameterState,
  name: string | null | undefined,
  { kind }: AiPatchedField,
  units: ProjectUnits,
): string {
  if (name != null) {
    return cut(name);
  }
  if (state.state === "missing" && kind === "switch") {
    return stateText(state, kind, units);
  }
  if (state.state === "missing" || state.value === null || state.value === "") {
    return "(leer)";
  }
  const { value } = state;
  if (typeof value === "string") {
    return kind == null || kind === "text" ? `„${cut(value)}“` : cut(value);
  }
  if (typeof value === "number" && kind === "length") {
    return lengthWithSymbol(value, units);
  }
  if (typeof value === "number" && kind === "angle") {
    return `${angleText(value, units)}°`;
  }
  return cut(stateText(state, kind, units));
}

function cut(text: string): string {
  return text.length > SHOWN_LENGTH ? `${text.slice(0, SHOWN_LENGTH - 1)}…` : text;
}

/**
 * „Details“ below the entry of an AI Patch: unfolded, every field with its JSON Pointer and its
 * values before and after as they stand in the file, whole, so that nothing is accepted
 * unseen. `label` names the list.
 */
export function AiPatchDetails({ patch, label }: { patch: AiPatch; label: string }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        className="ai-patch-toggle"
        aria-expanded={open}
        onClick={() => setOpen((shown) => !shown)}
      >
        Details
      </button>
      {open ? (
        <ul className="ai-patch-details" aria-label={label}>
          {patch.entries.flatMap((entry) =>
            entry.fields.map((field) => (
              <li key={field.pointer}>
                <span>{field.label == null ? entry.name : `${entry.name}: ${field.label}`}</span>
                <code>{field.pointer}</code>
                <WholeValue word="Vorher" state={field.before} />
                <WholeValue word="Nachher" state={field.after} />
              </li>
            )),
          )}
        </ul>
      ) : null}
    </>
  );
}

function WholeValue({ word, state }: { word: string; state: ParameterState }) {
  return (
    <span className="ai-patch-whole">
      <span className="ai-patch-word">{word}</span>
      <pre>
        {state.state === "missing" ? "(nicht vorhanden)" : JSON.stringify(state.value, null, 2)}
      </pre>
    </span>
  );
}
