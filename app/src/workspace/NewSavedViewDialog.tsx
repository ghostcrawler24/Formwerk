import { useState, type FormEvent } from "react";

import { useBackend } from "../backend/BackendContext";
import type { ProjectStorey, ViewRegion } from "../backend/BackendClient";
import { useDialogFor, useLayoutContract } from "../layout/contract";
import { createdIds, type ChangeHandler } from "./Changes";
import { floorPlanTitle } from "./FloorPlan";
import { LockableButton } from "./LockableButton";
import { paperScaleOptions, paperScaleText } from "./PaperScales";
import type { CapturedSettings } from "./SavedViews";

/** The id of the dialog „Saved View anlegen“ (#580) with the layout contract. */
export const NEW_SAVED_VIEW_DIALOG = "new-saved-view";

/**
 * What a new Saved View keeps: the floor plan shown, the View `viewId` of `storey`, 1:`scale`, the
 * part of it shown (#584, `null` for the whole plan) and the other settings it is shown with, e.g.
 * its Pen Set (#583) and its Override-Regeln (#593).
 */
export interface CapturedView {
  readonly viewId: string;
  readonly storey: ProjectStorey;
  readonly scale: number;
  /** Asked when the Saved View is made: zooming the plan makes no new {@link CapturedView}. */
  readonly region: () => ViewRegion | null;
  readonly settings: CapturedSettings;
}

/**
 * Registers the dialog „Saved View anlegen“ as {@link NEW_SAVED_VIEW_DIALOG} while the calling
 * component is mounted; the function returned opens it for the floor plan it keeps. The answer
 * of the core goes to `handleChange`, the ID of the new Saved View to `onCreated`.
 */
export function useNewSavedViewDialog(
  handleChange: ChangeHandler,
  onCreated: (id: string) => void,
): (captured: CapturedView) => void {
  return useDialogFor<CapturedView | undefined>({
    id: NEW_SAVED_VIEW_DIALOG,
    title: "Saved View anlegen",
    component: (captured) =>
      captured === undefined ? (
        <></>
      ) : (
        <NewSavedViewDialog captured={captured} handleChange={handleChange} onCreated={onCreated} />
      ),
  });
}

/**
 * The dialog „Saved View anlegen“: the floor plan it keeps, a field for the name, the choice of
 * the scale, „Anlegen“ (greyed out without a name) and „Abbrechen“. It starts with the scale of
 * the plan shown and a name of the Storey and the scale, which follows the scale until the name
 * is typed. Once the core made the Saved View, the dialog closes; when it refuses, the dialog
 * stays open and shows its message.
 */
function NewSavedViewDialog({
  captured,
  handleChange,
  onCreated,
}: {
  captured: CapturedView;
  handleChange: ChangeHandler;
  onCreated: (id: string) => void;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const { viewId, storey, region, settings } = captured;
  const [scale, setScale] = useState(captured.scale);
  // `null` until it is typed.
  const [typedName, setTypedName] = useState<string | null>(null);
  const name = typedName ?? `${storey.name} ${paperScaleText(scale)}`;
  // Why the core made no Saved View, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  // While the core writes it.
  const [busy, setBusy] = useState(false);
  const canCreate = name.trim() !== "" && !busy;

  async function create(event: FormEvent) {
    event.preventDefault();
    if (!canCreate) {
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      const result = await backend.createSavedView({
        viewId,
        name: name.trim(),
        scale,
        region: region(),
        ...settings,
      });
      if (result.status === "error") {
        setRefusal(result.error.message);
        return;
      }
      if (result.data.status === "blocked") {
        setRefusal(result.data.message);
        return;
      }
      contract.closeDialog(NEW_SAVED_VIEW_DIALOG);
      handleChange(result);
      createdIds(result).forEach(onCreated);
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="dialog-form" onSubmit={(event) => void create(event)}>
      <p className="dialog-note">
        {`Hält den ${floorPlanTitle(storey)} mit Name, gezeigtem Ausschnitt, Maßstab und allen Einstellungen fest.`}
      </p>
      <label className="field">
        <span className="field-label">Name</span>
        <input
          className="field-input"
          type="text"
          value={name}
          aria-invalid={refusal === null ? undefined : "true"}
          onChange={(event) => setTypedName(event.target.value)}
          onFocus={(event) => event.target.select()}
        />
      </label>
      <label className="field">
        <span className="field-label">Maßstab</span>
        <select
          className="field-input"
          value={String(scale)}
          onChange={(event) => setScale(Number(event.target.value))}
        >
          {paperScaleOptions(captured.scale).map(({ value, label }) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
      </label>
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <LockableButton type="submit" className="btn primary" disabled={!canCreate}>
          Anlegen
        </LockableButton>
        <button
          type="button"
          className="btn"
          onClick={() => contract.closeDialog(NEW_SAVED_VIEW_DIALOG)}
        >
          Abbrechen
        </button>
      </div>
    </form>
  );
}
