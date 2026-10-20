import { useId, useRef, useState } from "react";

import { useInfoboxFields, type InfoboxCycleField, type InfoboxLengthField } from "./contract";

/**
 * The infobox: the fields offered with `useInfobox`, side by side, like the info box of
 * ArchiCAD. Without fields it stays empty. Keys typed into a field stay there: no shortcut
 * of a view acts in it (see `useShortcuts`).
 */
export function Infobox() {
  const fields = useInfoboxFields();
  return (
    <div className="infobox" role="group" aria-label="Infobox">
      {fields.map((field) =>
        field.kind === "length" ? (
          <LengthField key={field.id} field={field} />
        ) : (
          <CycleField key={field.id} field={field} />
        ),
      )}
    </div>
  );
}

/**
 * A length in metres with three decimals. What is typed stays until Enter or leaving the
 * field: a number greater than 0 (point or comma), rounded to millimetres, goes to
 * `onCommit` if it differs from the value; anything else marks the field and goes nowhere.
 * After the commit, and after Escape, the field shows the value of the project again, and
 * also whenever that value changes.
 */
function LengthField({ field }: { field: InfoboxLengthField }) {
  // What is typed; `null` while the field shows the value of the project.
  const [draft, setDraft] = useState<string | null>(null);
  const [shownValue, setShownValue] = useState(field.value);
  if (shownValue !== field.value) {
    setShownValue(field.value);
    setDraft(null);
  }
  // While a commit is on its way, so that Enter and then leaving the field send it once.
  const committing = useRef(false);
  const text = draft ?? formatMetres(field.value);
  const metres = metresOf(text);
  const valid = metres !== null && metres > 0;

  async function commit() {
    if (draft === null || committing.current || !valid) {
      return;
    }
    if (metres === field.value) {
      setDraft(null);
      return;
    }
    committing.current = true;
    try {
      await field.onCommit(metres);
    } finally {
      committing.current = false;
      setDraft(null);
    }
  }

  return (
    <label className="infobox-field">
      <span className="infobox-label">{field.label}</span>
      <input
        className="field-input infobox-metres"
        type="text"
        inputMode="decimal"
        aria-label={field.label}
        aria-invalid={!valid}
        value={text}
        onChange={(event) => setDraft(event.target.value)}
        onBlur={() => void commit()}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            void commit();
          } else if (event.key === "Escape") {
            setDraft(null);
          }
        }}
      />
      <span className="infobox-unit">m</span>
    </label>
  );
}

/** A value with a button that switches it to the next one. */
function CycleField({ field }: { field: InfoboxCycleField }) {
  const labelId = useId();
  return (
    <div className="infobox-field" role="group" aria-labelledby={labelId}>
      <span className="infobox-label" id={labelId}>
        {field.label}
      </span>
      <output className="infobox-value">{field.value}</output>
      <button
        type="button"
        className="infobox-next"
        aria-label={`${field.label} weiterschalten`}
        title={`${field.label} weiterschalten`}
        onClick={field.onNext}
      >
        ↻
      </button>
    </div>
  );
}

/** The metres in `text`, rounded to millimetres; `null` if it is no number. */
function metresOf(text: string): number | null {
  const trimmed = text.trim();
  return /^[+-]?(\d+([.,]\d*)?|[.,]\d+)$/.test(trimmed)
    ? Math.round(Number(trimmed.replace(",", ".")) * 1000) / 1000 + 0
    : null;
}

/** `metres` with three decimals, rounded to millimetres. */
function formatMetres(metres: number): string {
  return (Math.round(metres * 1000) / 1000 + 0).toFixed(3);
}
