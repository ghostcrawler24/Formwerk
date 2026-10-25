import { useLayoutEffect, useRef, useState, type FormEvent } from "react";

import { useLayoutContract } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { ViewportPointer } from "../viewport";
import {
  MULTIPLY_ACTIONS,
  MULTIPLY_METHODS,
  checkedMultiplication,
  usesCount,
  usesSpacing,
  type Multiplication,
  type MultiplyAction,
  type MultiplyMethod,
  type MultiplySettings,
  type StartRow,
} from "./Multiplying";
import type { Selection } from "./Selection";
import { lengthSymbol, useUnits } from "./Units";
import "./MultiplyDialog.css";

/** The id of the dialog „Multiplizieren“ with the layout contract. */
export const MULTIPLY_DIALOG = "multiply";

/** What OK in the dialog „Multiplizieren“ starts: the row in the floor plan that opened it. */
export interface MultiplyTarget {
  readonly start: (multiplication: Multiplication) => void;
}

/** What opens the dialog before a floor plan asks for it: nothing to start. */
export const NO_MULTIPLY_TARGET: MultiplyTarget = { start: () => {} };

/**
 * „Multiplizieren“ (Strg+U) on the selection of a floor plan, while the calling component is
 * mounted: Strg+U, while `startable` and with a selection, and {@link MultiplyCommand.open}
 * (from the Pet Palette) first call `before`, so an input begun stops, then hand `onOpen`
 * what OK starts and open the dialog registered as {@link MULTIPLY_DIALOG}. OK starts the
 * row through `startRow` with the components selected now and the click `from` of the Pet
 * Palette (`null` for Strg+U), with the `startRow` of the latest render.
 */
export function useMultiplyCommand({
  startable,
  selection,
  before,
  onOpen,
  startRow,
}: {
  startable: boolean;
  selection: Selection;
  before: () => void;
  onOpen: (target: MultiplyTarget) => void;
  startRow: StartRow;
}): MultiplyCommand {
  const contract = useLayoutContract();
  const latestStartRow = useRef(startRow);
  useLayoutEffect(() => {
    latestStartRow.current = startRow;
  });
  const open = (from: ViewportPointer | null) => {
    const entityIds = [...selection.ids];
    before();
    onOpen({ start: (multiplication) => latestStartRow.current(multiplication, entityIds, from) });
    contract.openDialog(MULTIPLY_DIALOG);
  };
  useShortcuts({
    "Ctrl+U": () => {
      if (startable && selection.ids.size > 0) {
        open(null);
      }
    },
  });
  return { open };
}

/** What {@link useMultiplyCommand} gives the tools of the floor plan. */
export interface MultiplyCommand {
  /** Opens the dialog for the selection, with the click `from` of the Pet Palette. */
  readonly open: (from: ViewportPointer | null) => void;
}

/**
 * The dialog „Multiplizieren“, registered as {@link MULTIPLY_DIALOG}, like in ArchiCAD: the
 * action (Verschieben, Drehen, Spiegeln, Erhöhen), the method (Abstand, Verteilen, Füllen),
 * „Anzahl“ for Abstand and Verteilen, and for Füllen „Abstand je Kopie“ in the length unit
 * of the project („Winkel je Kopie“ in degrees for Drehen); with Spiegeln, which makes one
 * copy, neither method nor number. A value that is not valid (see
 * {@link checkedMultiplication}) is marked with its reason, and OK is greyed out until all
 * are. OK hands the values to `onSettingsChange`, which keeps them for the session, closes
 * the dialog and starts the row in the floor plan (`target.start`), whose clicks then set
 * the vector, the angle or the axis like the single command; „Abbrechen“ and Escape close
 * it without. The dialog is mounted only while open and starts with `settings`.
 */
export function MultiplyDialog({
  target,
  settings,
  onSettingsChange,
}: {
  target: MultiplyTarget;
  settings: MultiplySettings;
  onSettingsChange: (settings: MultiplySettings) => void;
}) {
  const contract = useLayoutContract();
  const units = useUnits();
  const [values, setValues] = useState<MultiplySettings>(settings);
  const { multiplication, countRefusal, spacingRefusal } = checkedMultiplication(values, units);
  const close = () => contract.closeDialog(MULTIPLY_DIALOG);
  const mirroring = values.action === "mirror";
  const spacingLabel = values.action === "rotate" ? "Winkel je Kopie" : "Abstand je Kopie";
  const spacingUnit = values.action === "rotate" ? "°" : lengthSymbol(units);

  const confirm = (event: FormEvent) => {
    event.preventDefault();
    if (multiplication === null) {
      return;
    }
    onSettingsChange(values);
    close();
    target.start(multiplication);
  };

  return (
    <form className="dialog-form multiply-form" onSubmit={confirm}>
      <fieldset className="parameter-group">
        <legend>Aktion</legend>
        {MULTIPLY_ACTIONS.map(({ value, label }) => (
          <label key={value} className="parameter-choice">
            <input
              type="radio"
              name="multiply-action"
              checked={values.action === value}
              onChange={() => setValues({ ...values, action: value as MultiplyAction })}
            />
            {label}
          </label>
        ))}
      </fieldset>
      <fieldset className="parameter-group" disabled={mirroring}>
        <legend>Methode</legend>
        {MULTIPLY_METHODS.map(({ value, label }) => (
          <label key={value} className="parameter-choice">
            <input
              type="radio"
              name="multiply-method"
              checked={values.method === value}
              onChange={() => setValues({ ...values, method: value as MultiplyMethod })}
            />
            {label}
          </label>
        ))}
      </fieldset>
      <label className="parameter-field">
        <span>Anzahl</span>
        <input
          className="field-input"
          type="text"
          inputMode="numeric"
          aria-label="Anzahl"
          aria-invalid={countRefusal !== null}
          disabled={!usesCount(values)}
          value={values.count}
          onChange={(event) => setValues({ ...values, count: event.target.value })}
        />
      </label>
      <label className="parameter-field">
        <span>
          {spacingLabel} ({spacingUnit})
        </span>
        <input
          className="field-input"
          type="text"
          inputMode="decimal"
          aria-label={spacingLabel}
          aria-invalid={spacingRefusal !== null}
          disabled={!usesSpacing(values)}
          value={values.spacing}
          onChange={(event) => setValues({ ...values, spacing: event.target.value })}
        />
      </label>
      {mirroring ? <p className="dialog-note">Spiegeln macht genau eine Kopie.</p> : null}
      {[countRefusal, spacingRefusal].map((refusal) =>
        refusal === null ? null : (
          <p key={refusal} className="dialog-refusal">
            {refusal}
          </p>
        ),
      )}
      <div className="dialog-buttons">
        <button type="submit" className="btn primary" disabled={multiplication === null}>
          OK
        </button>
        <button type="button" className="btn" onClick={close}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}
