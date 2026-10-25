import { useState, type FormEvent } from "react";

import { useDialogFor, useLayoutContract } from "../layout/contract";
import {
  checkedMultiplication,
  DEFAULT_MULTIPLY_SETTINGS,
  MULTIPLY_METHODS,
  usesCount,
  usesSpacing,
  type Multiplication,
  type MultiplyAction,
  type MultiplyActionChoice,
  type MultiplyMethod,
  type MultiplySettings,
} from "./Multiplying";
import { sessionSetting, useSessionSetting } from "./SessionSettings";
import { lengthSymbol, useUnits } from "./Units";
import "./MultiplyDialog.css";

/** The id of the dialog „Multiplizieren“ with the layout contract. */
export const MULTIPLY_DIALOG = "multiply";

/**
 * What OK in the dialog „Multiplizieren“ starts: the row in the floor plan that opened it;
 * and the actions it offers (`MULTIPLY_ACTIONS` in `EditActions.ts`).
 */
export interface MultiplyTarget {
  readonly start: (multiplication: Multiplication) => void;
  readonly actions: readonly MultiplyActionChoice[];
}

/** The values of the dialog „Multiplizieren“ for the session, for every floor plan. */
export const MULTIPLY_SETTINGS = sessionSetting<MultiplySettings>(DEFAULT_MULTIPLY_SETTINGS);

/**
 * Registers the dialog „Multiplizieren“ as {@link MULTIPLY_DIALOG} while the calling
 * component is mounted, with its values of the session ({@link MULTIPLY_SETTINGS}); the
 * function returned opens it for what its OK starts.
 */
export function useMultiplyDialog(): (target: MultiplyTarget) => void {
  const [settings, setSettings] = useSessionSetting(MULTIPLY_SETTINGS);
  return useDialogFor<MultiplyTarget>({
    id: MULTIPLY_DIALOG,
    title: "Multiplizieren",
    component: (target) => (
      <MultiplyDialog target={target} settings={settings} onSettingsChange={setSettings} />
    ),
  });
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
        {target.actions.map(({ value, label }) => (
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
