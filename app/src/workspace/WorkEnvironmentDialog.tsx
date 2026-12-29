import { useState, type FormEvent } from "react";

import type { ProjectUnits } from "../backend/BackendClient";
import { useAction, useDialog, useLayoutContract } from "../layout/contract";
import { lengthSymbol, lengthText, parseLength, parseNumber, useUnits } from "./Units";
import type {
  CompareColors,
  ConstructionGrid,
  HintEnvironment,
  LayerEnvironment,
  PointerEnvironment,
  PointerStyle,
  WorkEnvironment,
} from "./WorkEnvironment";
import "./WorkEnvironmentDialog.css";

/** The id of the dialog „Arbeitsumgebung“ with the layout contract, and of its action. */
export const WORK_ENVIRONMENT_DIALOG = "work-environment";

/**
 * Offers „Arbeitsumgebung“ as an action of the menu „Einstellungen“ while the calling
 * component is mounted, and registers its dialog as {@link WORK_ENVIRONMENT_DIALOG} for
 * `environment`, which hands the new one to `onChange`: the action opens it.
 */
export function useWorkEnvironmentAction(
  environment: WorkEnvironment,
  onChange: (environment: WorkEnvironment) => void,
): void {
  const contract = useLayoutContract();
  useDialog({
    id: WORK_ENVIRONMENT_DIALOG,
    title: "Arbeitsumgebung",
    component: <WorkEnvironmentDialog environment={environment} onChange={onChange} />,
  });
  useAction({
    id: WORK_ENVIRONMENT_DIALOG,
    label: "Arbeitsumgebung",
    menu: "settings",
    title: "Fangradius, Konstruktionsraster und Winkel-Liste der Eingabehilfen für die Sitzung",
    run: () => contract.openDialog(WORK_ENVIRONMENT_DIALOG),
  });
}

/**
 * The text of each field of the dialog, as typed: the snap radius in px, the spacings of
 * the grid in the length unit of the project and its angle in degrees. A new setting of the
 * working environment gets a field here, in {@link initialForm}, {@link valuesOf} and
 * {@link environmentOf}.
 */
interface WorkEnvironmentForm {
  readonly snapPixels: string;
  readonly gridMajor: string;
  readonly gridMinor: string;
  readonly gridAngle: string;
}

/** The fields of the dialog for `environment`, lengths in `units`. */
function initialForm(environment: WorkEnvironment, units: ProjectUnits): WorkEnvironmentForm {
  return {
    snapPixels: String(environment.snapPixels),
    gridMajor: lengthText(environment.grid.major, units),
    gridMinor: lengthText(environment.grid.minor, units),
    gridAngle: String(environment.grid.angle),
  };
}

/** The snap radius typed as `text` (a number or a sum), `null` unless it is above 0. */
function snapPixelsOf(text: string): number | null {
  const pixels = parseNumber(text);
  return pixels === null || pixels <= 0 ? null : pixels;
}

/** A spacing of the grid typed as `text` in `units`, in metres; `null` unless above 0. */
function spacingOf(text: string, units: ProjectUnits): number | null {
  const metres = parseLength(text, units);
  return metres === null || metres <= 0 ? null : metres;
}

/**
 * The value of each field of `form` (lengths in `units`, in metres), `null` for a field
 * without a valid value. A spacing whose text is still that of `initial` keeps its value in
 * `environment`, so that rounding to the decimals of the unit changes nothing.
 */
function valuesOf(
  environment: WorkEnvironment,
  form: WorkEnvironmentForm,
  initial: WorkEnvironmentForm,
  units: ProjectUnits,
): Record<keyof WorkEnvironmentForm, number | null> {
  const spacing = (key: "gridMajor" | "gridMinor", metres: number) =>
    form[key] === initial[key] ? metres : spacingOf(form[key], units);
  return {
    snapPixels: snapPixelsOf(form.snapPixels),
    gridMajor: spacing("gridMajor", environment.grid.major),
    gridMinor: spacing("gridMinor", environment.grid.minor),
    gridAngle: parseNumber(form.gridAngle),
  };
}

/** `environment` with `values` of the fields, `null` while a field holds no valid value. */
function environmentOf(
  environment: WorkEnvironment,
  values: Record<keyof WorkEnvironmentForm, number | null>,
): WorkEnvironment | null {
  const { snapPixels, gridMajor, gridMinor, gridAngle } = values;
  if (snapPixels === null || gridMajor === null || gridMinor === null || gridAngle === null) {
    return null;
  }
  const grid: ConstructionGrid = {
    ...environment.grid,
    major: gridMajor,
    minor: gridMinor,
    angle: gridAngle,
  };
  return { ...environment, snapPixels, grid };
}

/**
 * The dialog „Arbeitsumgebung“, registered as {@link WORK_ENVIRONMENT_DIALOG}: the settings of
 * the user for the session and every tab, not of the project. It sets the snap radius
 * (Fangradius, in pixels on the screen), the construction grid (Konstruktionsraster:
 * Hauptabstand and Nebenabstand in the length unit of the project, Drehwinkel in degrees),
 * shows the angle list (Winkel-Liste) the direction snaps to with Shift and, in the group
 * „Ebenen“, has the switch „Neue Bauteile auf die aktive Ebene“ (#177) and, in the group
 * „Hinweise“, the switch „Hinweis bei kleinem Gefälle“ (#314) and, in the group
 * „Diff-Farben (Vergleich und Merge)“, the Diff-Farbpalette of Compare Mode and merge (#474)
 * and „Geändert als Überlagerung“ (#391); arithmetic in the fields counts. Everything stays
 * in the dialog until OK; while a field holds no valid value (a radius or spacing of 0 or
 * less, text), it is marked and OK is greyed out. OK hands the new working environment to
 * `onChange` and closes the dialog; „Abbrechen“ and Escape close it without a change.
 * Nothing goes through the backend. It is mounted only while it is open, so it starts from
 * `environment` every time.
 */
export function WorkEnvironmentDialog({
  environment,
  onChange,
}: {
  environment: WorkEnvironment;
  onChange: (environment: WorkEnvironment) => void;
}) {
  const contract = useLayoutContract();
  const units = useUnits();
  const [initial] = useState<WorkEnvironmentForm>(() => initialForm(environment, units));
  const [form, setForm] = useState<WorkEnvironmentForm>(initial);
  // The group „Ebenen“ (#177): a switch, apart from the fields typed.
  const [layers, setLayers] = useState<LayerEnvironment>(environment.layers);
  // The group „Zeiger“ (#198): a choice, apart from the fields typed.
  const [pointer, setPointer] = useState<PointerEnvironment>(environment.pointer);
  // The group „Hinweise“ (#314): a switch, apart from the fields typed.
  const [hints, setHints] = useState<HintEnvironment>(environment.hints);
  // The group „Diff-Farben“ (#391, #474): colours and a switch, apart from the fields typed.
  const [compareColors, setCompareColors] = useState<CompareColors>(environment.compareColors);
  const [compareChangedAsOverlay, setCompareChangedAsOverlay] = useState(
    environment.compareChangedAsOverlay,
  );
  const close = () => contract.closeDialog(WORK_ENVIRONMENT_DIALOG);
  const values = valuesOf(environment, form, initial, units);
  const typed = environmentOf(environment, values);
  const changed = typed === null ? null : {
          ...typed,
          layers,
          pointer,
          hints,
          compareColors,
          compareChangedAsOverlay,
        };
  const symbol = lengthSymbol(units);
  const field = (key: keyof WorkEnvironmentForm, label: string) => (
    <label className="parameter-field">
      <span>{label}</span>
      <input
        className="field-input"
        type="text"
        inputMode="decimal"
        aria-label={label}
        aria-invalid={values[key] === null}
        value={form[key]}
        onChange={(event) => setForm({ ...form, [key]: event.target.value })}
      />
    </label>
  );

  const colour = (key: keyof CompareColors, label: string) => (
    <label className="parameter-field">
      <span>{label}</span>
      <input
        type="color"
        aria-label={label}
        value={compareColors[key]}
        onChange={(event) => setCompareColors({ ...compareColors, [key]: event.target.value })}
      />
    </label>
  );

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
          {field("snapPixels", "Fangradius (px)")}
        </fieldset>
        <fieldset className="parameter-group">
          <legend>Raster</legend>
          {field("gridMajor", `Hauptabstand (${symbol})`)}
          {field("gridMinor", `Nebenabstand (${symbol})`)}
          {field("gridAngle", "Drehwinkel (°)")}
        </fieldset>
        <fieldset className="parameter-group">
          <legend>Winkel-Liste</legend>
          <ul className="work-environment-angles" aria-label="Winkel-Liste">
            {environment.angles.map((angle) => (
              <li key={angle}>{angle}°</li>
            ))}
          </ul>
        </fieldset>
        <fieldset className="parameter-group">
          <legend>Ebenen</legend>
          <label className="parameter-field">
            <span>Neue Bauteile auf die aktive Ebene</span>
            <input
              type="checkbox"
              aria-label="Neue Bauteile auf die aktive Ebene"
              title="Jede neue Wand kommt auf den Layer, den das Panel „Ebenen“ als aktive Ebene markiert, statt auf den ihrer Werkzeug-Voreinstellung"
              checked={layers.newOnActiveLayer}
              onChange={(event) => setLayers({ ...layers, newOnActiveLayer: event.target.checked })}
            />
          </label>
        </fieldset>
        <fieldset className="parameter-group">
          <legend>Zeiger</legend>
          <label className="parameter-field">
            <span>Zeiger</span>
            <select
              className="field-input"
              aria-label="Zeiger"
              title="Der Zeiger im Grundriss, immer schwarz: Fadenkreuz durch den gefangenen Punkt oder Mauszeiger"
              value={pointer.style}
              onChange={(event) => setPointer({ style: event.target.value as PointerStyle })}
            >
              <option value="crosshair">Fadenkreuz</option>
              <option value="arrow">Mauszeiger</option>
            </select>
          </label>
        </fieldset>
        <fieldset className="parameter-group">
          <legend>Hinweise</legend>
          <label className="parameter-field">
            <span>Hinweise anzeigen</span>
            <input
              type="checkbox"
              aria-label="Hinweise anzeigen"
              title="Die Prüfung zeigt Hinweise; aus blendet alle aus, Warnungen und Fehler bleiben"
              checked={hints.shown}
              onChange={(event) => setHints({ ...hints, shown: event.target.checked })}
            />
          </label>
          <label className="parameter-field">
            <span>Hinweis bei kleinem Gefälle</span>
            <input
              type="checkbox"
              aria-label="Hinweis bei kleinem Gefälle"
              title="Die Prüfung meldet ein Flachdach, dessen Gefälle unter dem Mindestgefälle der Projekt-Einstellungen liegt"
              disabled={!hints.shown}
              checked={hints.smallSlope}
              onChange={(event) => setHints({ ...hints, smallSlope: event.target.checked })}
            />
          </label>
          <label className="parameter-field">
            <span>Hinweis bei schmaler Tür</span>
            <input
              type="checkbox"
              aria-label="Hinweis bei schmaler Tür"
              title="Die Prüfung meldet eine Tür, deren lichte Breite unter der Mindestbreite der Projekt-Einstellungen liegt"
              disabled={!hints.shown}
              checked={hints.narrowDoor}
              onChange={(event) => setHints({ ...hints, narrowDoor: event.target.checked })}
            />
          </label>
        </fieldset>
        <fieldset className="parameter-group">
          <legend>Diff-Farben (Vergleich und Merge)</legend>
          {colour("unchanged", "Unverändert")}
          {colour("deleted", "Gelöscht")}
          {colour("added", "Hinzugefügt")}
          {colour("changed", "Geändert")}
          <label className="parameter-field">
            <span>Geändert als Überlagerung</span>
            <input
              type="checkbox"
              aria-label="Geändert als Überlagerung"
              title="Ein geändertes Bauteil im Compare Mode alt und neu überlagert zeigen statt in der Farbe „Geändert“"
              checked={compareChangedAsOverlay}
              onChange={(event) => setCompareChangedAsOverlay(event.target.checked)}
            />
          </label>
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
