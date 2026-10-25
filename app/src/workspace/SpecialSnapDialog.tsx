import { useState, type FormEvent } from "react";

import { useAction, useDialog, useLayoutContract } from "../layout/contract";
import { distanceOf, divisionOf, specialSnapText, type SpecialSnap } from "./SpecialSnap";
import { lengthSymbol, lengthText, useUnits } from "./Units";

/** The id of the dialog „Sonderfang“ with the layout contract, and of its action. */
export const SPECIAL_SNAP_DIALOG = "special-snap";

/**
 * Offers „Sonderfang“ as an input aid (group `snap`) while the calling component is mounted,
 * pressed while `specialSnap` is chosen, its title naming it, and registers its dialog as
 * {@link SPECIAL_SNAP_DIALOG}, which hands the new choice to `onChange`: the action opens it.
 */
export function useSpecialSnapAction(
  specialSnap: SpecialSnap | null,
  onChange: (specialSnap: SpecialSnap | null) => void,
): void {
  const contract = useLayoutContract();
  const units = useUnits();
  useDialog({
    id: SPECIAL_SNAP_DIALOG,
    title: "Sonderfang",
    component: <SpecialSnapDialog specialSnap={specialSnap} onChange={onChange} />,
  });
  useAction({
    id: SPECIAL_SNAP_DIALOG,
    label: "Sonderfang",
    title:
      specialSnap === null
        ? "Sonderfang: Teilung oder Abstand auf der Bezugslinie wählen"
        : `Sonderfang: ${specialSnapText(specialSnap, units)}`,
    group: "snap",
    icon: "special-snap",
    pressed: specialSnap !== null,
    run: () => contract.openDialog(SPECIAL_SNAP_DIALOG),
  });
}

/** What the dialog has chosen and the text of each field, as typed. */
interface SpecialSnapForm {
  readonly choice: "none" | SpecialSnap["kind"];
  readonly parts: string;
  readonly distance: string;
}

/**
 * The dialog „Sonderfang“, registered as {@link SPECIAL_SNAP_DIALOG}: it chooses „Kein
 * Sonderfang“, „Teilung“ with the number of parts (a whole number of at least 2) or „Abstand“
 * with a length above 0 in the length unit of the project; arithmetic in the fields counts,
 * and typing into a field chooses it. While the chosen field holds no valid value, it is
 * marked and OK is greyed out. OK hands the special snap to `onChange` (`null` for none) and
 * closes the dialog; „Abbrechen“ and Escape close it without a change. Nothing goes through
 * the backend. It is mounted only while it is open, so it starts from `specialSnap`.
 */
export function SpecialSnapDialog({
  specialSnap,
  onChange,
}: {
  specialSnap: SpecialSnap | null;
  onChange: (specialSnap: SpecialSnap | null) => void;
}) {
  const contract = useLayoutContract();
  const units = useUnits();
  const [form, setForm] = useState<SpecialSnapForm>(() => ({
    choice: specialSnap?.kind ?? "none",
    parts: specialSnap?.kind === "division" ? String(specialSnap.parts) : "",
    distance: specialSnap?.kind === "distance" ? lengthText(specialSnap.metres, units) : "",
  }));
  const close = () => contract.closeDialog(SPECIAL_SNAP_DIALOG);
  const division = divisionOf(form.parts);
  const distance = distanceOf(form.distance, units);
  const chosen =
    form.choice === "division" ? division : form.choice === "distance" ? distance : null;
  const valid = form.choice === "none" || chosen !== null;
  const distanceLabel = `Abstand (${lengthSymbol(units)})`;

  function confirm(event: FormEvent) {
    event.preventDefault();
    if (!valid) {
      return;
    }
    onChange(chosen);
    close();
  }

  const option = (choice: SpecialSnapForm["choice"], label: string) => (
    <label className="parameter-field">
      <input
        type="radio"
        name="special-snap"
        checked={form.choice === choice}
        onChange={() => setForm({ ...form, choice })}
      />
      <span>{label}</span>
    </label>
  );

  return (
    <form className="dialog-form settings-form" onSubmit={confirm}>
      <div className="parameter-list">
        <fieldset className="parameter-group">
          <legend>Sonderfang</legend>
          {option("none", "Kein Sonderfang")}
          {option("division", "Teilung")}
          <label className="parameter-field">
            <span>Anzahl der Teile</span>
            <input
              className="field-input"
              type="text"
              inputMode="decimal"
              aria-label="Anzahl der Teile"
              aria-invalid={form.choice === "division" && division === null}
              value={form.parts}
              onChange={(event) =>
                setForm({ ...form, choice: "division", parts: event.target.value })
              }
            />
          </label>
          {option("distance", "Abstand")}
          <label className="parameter-field">
            <span>{distanceLabel}</span>
            <input
              className="field-input"
              type="text"
              inputMode="decimal"
              aria-label={distanceLabel}
              aria-invalid={form.choice === "distance" && distance === null}
              value={form.distance}
              onChange={(event) =>
                setForm({ ...form, choice: "distance", distance: event.target.value })
              }
            />
          </label>
        </fieldset>
      </div>
      <div className="dialog-buttons">
        <button type="submit" className="btn primary" disabled={!valid}>
          OK
        </button>
        <button type="button" className="btn" onClick={close}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}
