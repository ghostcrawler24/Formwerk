import { useState, type FormEvent } from "react";

import { useAction, useLayoutContract } from "../layout/contract";
import { parseNumber } from "./Units";
import type { WorkEnvironment } from "./WorkEnvironment";

/** The id of the dialog „Arbeitsumgebung“ with the layout contract, and of its action. */
export const WORK_ENVIRONMENT_DIALOG = "work-environment";

/**
 * Offers „Arbeitsumgebung“ as an action of the menu „Einstellungen“ while the calling
 * component is mounted: it opens the dialog registered as {@link WORK_ENVIRONMENT_DIALOG}.
 */
export function useWorkEnvironmentAction(): void {
  const contract = useLayoutContract();
  useAction({
    id: WORK_ENVIRONMENT_DIALOG,
    label: "Arbeitsumgebung",
    menu: "settings",
    title: "Fangradius und Winkel-Liste der Eingabehilfen für die Sitzung",
    run: () => contract.openDialog(WORK_ENVIRONMENT_DIALOG),
  });
}

/**
 * The text of each field of the dialog, as typed. A new setting of the working environment
 * (e.g. the grid) gets a field here, in {@link initialForm} and in {@link environmentOf}.
 */
interface WorkEnvironmentForm {
  readonly snapPixels: string;
}

/** The fields of the dialog for `environment`. */
function initialForm(environment: WorkEnvironment): WorkEnvironmentForm {
  return { snapPixels: String(environment.snapPixels) };
}

/** The snap radius typed as `text` (a number or a sum), `null` unless it is above 0. */
function snapPixelsOf(text: string): number | null {
  const pixels = parseNumber(text);
  return pixels === null || pixels <= 0 ? null : pixels;
}

/** `environment` with the fields of `form`, `null` while a field holds no valid value. */
function environmentOf(
  environment: WorkEnvironment,
  form: WorkEnvironmentForm,
): WorkEnvironment | null {
  const snapPixels = snapPixelsOf(form.snapPixels);
  return snapPixels === null ? null : { ...environment, snapPixels };
}

/**
 * The dialog „Arbeitsumgebung“, registered as {@link WORK_ENVIRONMENT_DIALOG}: the settings of
 * the user for the session and every tab, not of the project. It sets the snap radius
 * (Fangradius, in pixels on the screen; arithmetic in the field counts) and shows the angle
 * list (Winkel-Liste) the direction snaps to with Shift. Everything stays in the dialog
 * until OK; while a field holds no valid value (0 or less, text), it is marked and OK is
 * greyed out. OK hands the new working environment to `onChange` and closes the dialog;
 * „Abbrechen“ and Escape close it without a change. Nothing goes through the backend. It is
 * mounted only while it is open, so it starts from `environment` every time.
 */
export function WorkEnvironmentDialog({
  environment,
  onChange,
}: {
  environment: WorkEnvironment;
  onChange: (environment: WorkEnvironment) => void;
}) {
  const contract = useLayoutContract();
  const [form, setForm] = useState<WorkEnvironmentForm>(() => initialForm(environment));
  const close = () => contract.closeDialog(WORK_ENVIRONMENT_DIALOG);
  const changed = environmentOf(environment, form);

  function confirm(event: FormEvent) {
    event.preventDefault();
    if (changed === null) {
      return;
    }
    onChange(changed);
    close();
  }

  return (
    <form className="dialog-form settings-form" onSubmit={confirm}>
      <div className="parameter-list">
        <fieldset className="parameter-group">
          <legend>Fang</legend>
          <label className="parameter-field">
            <span>Fangradius (px)</span>
            <input
              className="field-input"
              type="text"
              inputMode="decimal"
              aria-label="Fangradius (px)"
              aria-invalid={snapPixelsOf(form.snapPixels) === null}
              value={form.snapPixels}
              onChange={(event) => setForm({ ...form, snapPixels: event.target.value })}
            />
          </label>
        </fieldset>
        <fieldset className="parameter-group">
          <legend>Winkel-Liste</legend>
          <ul className="work-environment-angles" aria-label="Winkel-Liste">
            {environment.angles.map((angle) => (
              <li key={angle}>{angle}°</li>
            ))}
          </ul>
        </fieldset>
      </div>
      <div className="dialog-buttons">
        <button type="submit" className="btn primary" disabled={changed === null}>
          OK
        </button>
        <button type="button" className="btn" onClick={close}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}
