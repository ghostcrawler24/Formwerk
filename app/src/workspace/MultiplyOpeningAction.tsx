import { useLayoutEffect, useRef, useState, type FormEvent } from "react";

import type { ChangeResult, ErrorMessage, Result } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useDialogFor, useLayoutContract } from "../layout/contract";
import { doneAtOnce } from "./ChangeAction";
import type { ChangeHandler } from "./Changes";
import type { EditActionContext, EditActionDescription, EditActionInstance } from "./EditActions";
import { sessionSetting, useSessionSetting } from "./SessionSettings";
import { lengthSymbol, parseLength, parseNumber, useUnits } from "./Units";
import "./MultiplyDialog.css";

/**
 * The Edit Action „Öffnung multiplizieren“ (#339), on the body of a selected window or door:
 * it opens the dialog of the same name for the number of copies and their spacing along the
 * wall, and OK makes them in one change (see {@link useMultiplyOpeningAction}). Windows and
 * doors only, one at a time.
 */
export const MULTIPLY_OPENING_ACTION: EditActionDescription = {
  id: "multiply-opening",
  name: "Öffnung multiplizieren",
  icon: "multiply",
  shortcut: null,
  kinds: ["window", "door"],
  hotspots: ["body"],
  refusal: (selection) =>
    selection.size === 1 ? null : "Nur eine Öffnung auf einmal lässt sich multiplizieren.",
  use: useMultiplyOpeningAction,
};

/** The id of the dialog „Öffnung multiplizieren“ with the layout contract. */
export const MULTIPLY_OPENING_DIALOG = "multiply-opening";

/** What the dialog is opened for: the opening and what to do with the answer of the backend. */
interface MultiplyOpeningTarget {
  readonly entityId: string;
  readonly onChange: ChangeHandler;
}

/** The values of the dialog as typed, for the session. */
interface MultiplyOpeningSettings {
  readonly count: string;
  /** In the length unit of the project. */
  readonly spacing: string;
}

const MULTIPLY_OPENING_SETTINGS = sessionSetting<MultiplyOpeningSettings>({
  count: "2",
  spacing: "1",
});

/**
 * „Öffnung multiplizieren“ on the opening selected in a view: its start, from the Pet Palette
 * with the click on the body, first calls `before`, so an input begun stops, then opens the
 * dialog, which it registers. It is done at once and never on itself.
 */
function useMultiplyOpeningAction({
  selection,
  before,
  handleChange,
}: EditActionContext): EditActionInstance {
  const backend = useBackend();
  const [settings, setSettings] = useSessionSetting(MULTIPLY_OPENING_SETTINGS);
  const openDialog = useDialogFor<MultiplyOpeningTarget>({
    id: MULTIPLY_OPENING_DIALOG,
    title: "Öffnung multiplizieren",
    component: (target) => (
      <MultiplyOpeningDialog
        target={target}
        settings={settings}
        onSettingsChange={setSettings}
        multiply={(entityId, count, distance) =>
          backend.multiplyOpening({ entityId, count, distance })
        }
      />
    ),
  });
  const latestHandleChange = useRef(handleChange);
  useLayoutEffect(() => {
    latestHandleChange.current = handleChange;
  });
  return doneAtOnce(() => {
    const [entityId] = [...selection.ids];
    if (selection.ids.size !== 1) {
      return;
    }
    before();
    openDialog({ entityId, onChange: (result) => latestHandleChange.current(result) });
  });
}

/**
 * The dialog „Öffnung multiplizieren“: „Anzahl“ of the copies (a whole number from 1) and
 * „Abstand je Kopie“ in the length unit of the project (not 0; negative towards the start of
 * the wall). A value that is not valid is marked with its reason, and OK is greyed out until
 * both are. OK closes the dialog, keeps the values for the session and sends the change; the
 * answer goes to `target.onChange`, which shows the message of a blocked copy.
 */
function MultiplyOpeningDialog({
  target,
  settings,
  onSettingsChange,
  multiply,
}: {
  target: MultiplyOpeningTarget;
  settings: MultiplyOpeningSettings;
  onSettingsChange: (settings: MultiplyOpeningSettings) => void;
  multiply: (
    entityId: string,
    count: number,
    distance: number,
  ) => Promise<Result<ChangeResult, ErrorMessage>>;
}) {
  const contract = useLayoutContract();
  const units = useUnits();
  const [values, setValues] = useState<MultiplyOpeningSettings>(settings);
  const count = parseNumber(values.count);
  const countRefusal =
    count === null || !Number.isInteger(count) || count < 1
      ? "Die Anzahl muss eine ganze Zahl ab 1 sein."
      : null;
  const distance = parseLength(values.spacing, units);
  const spacingRefusal =
    distance === null
      ? "Der Abstand muss eine Länge sein."
      : distance === 0
        ? "Der Abstand darf nicht 0 sein."
        : null;

  const confirm = (event: FormEvent) => {
    event.preventDefault();
    if (count === null || distance === null || countRefusal !== null || spacingRefusal !== null) {
      return;
    }
    onSettingsChange(values);
    contract.closeDialog(MULTIPLY_OPENING_DIALOG);
    void multiply(target.entityId, count, distance).then(target.onChange);
  };

  return (
    <form className="dialog-form multiply-form" onSubmit={confirm}>
      <label className="parameter-field">
        <span>Anzahl</span>
        <input
          className="field-input"
          type="text"
          inputMode="numeric"
          aria-label="Anzahl"
          aria-invalid={countRefusal !== null}
          value={values.count}
          onChange={(event) => setValues({ ...values, count: event.target.value })}
        />
      </label>
      <label className="parameter-field">
        <span>Abstand je Kopie ({lengthSymbol(units)})</span>
        <input
          className="field-input"
          type="text"
          inputMode="decimal"
          aria-label="Abstand je Kopie"
          aria-invalid={spacingRefusal !== null}
          value={values.spacing}
          onChange={(event) => setValues({ ...values, spacing: event.target.value })}
        />
      </label>
      {[countRefusal, spacingRefusal].map((refusal) =>
        refusal === null ? null : (
          <p key={refusal} className="dialog-refusal">
            {refusal}
          </p>
        ),
      )}
      <div className="dialog-buttons">
        <button
          type="submit"
          className="btn primary"
          disabled={countRefusal !== null || spacingRefusal !== null}
        >
          OK
        </button>
        <button
          type="button"
          className="btn"
          onClick={() => contract.closeDialog(MULTIPLY_OPENING_DIALOG)}
        >
          Abbrechen
        </button>
      </div>
    </form>
  );
}
