import { useState, type FormEvent } from "react";

import type { ProjectState, ProjectStorey } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction, useDialogFor, useLayoutContract } from "../layout/contract";
import { doneAtOnce } from "./ChangeAction";
import { changeHandler } from "./Changes";
import type { EditActionContext, EditActionDescription, EditActionInstance } from "./EditActions";

/** The id of the popup „Auf Geschoss“ with the layout contract. */
export const STOREY_MOVE_DIALOG = "storey-move";

/** What the popup „Auf Geschoss“ moves or copies: the IDs of the selection. */
export interface StoreyMoveTarget {
  readonly entityIds: readonly string[];
}

/**
 * The Edit Action „Auf Geschoss“, done at once: it opens its popup (see
 * {@link useStoreyMoveAction}).
 */
export const STOREY_MOVE_ACTION: EditActionDescription = {
  id: "storey-move",
  name: "Auf Geschoss",
  icon: "move-storey",
  shortcut: null,
  kinds: ["wall", "slab", "stair"],
  withoutTool: true,
  hotspots: [],
  refusal: (selection) => (selection.size === 0 ? "Nichts ausgewählt." : null),
  topbarOrder: 5,
  use: useStoreyMoveAction,
};

/**
 * Offers „Auf Geschoss“ as an action of the group Befehl while the calling component is
 * mounted, greyed out without a selection, and registers its popup as
 * {@link STOREY_MOVE_DIALOG} for `storeys` and `onChanged`: the action first calls `before`,
 * so an input begun on the selection stops, and opens the popup for the selected IDs; so does
 * its start.
 */
function useStoreyMoveAction({
  selection,
  before,
  storeys,
  onChanged,
}: EditActionContext): EditActionInstance {
  const openDialog = useDialogFor<StoreyMoveTarget>({
    id: STOREY_MOVE_DIALOG,
    title: "Auf Geschoss",
    component: (target) => (
      <StoreyMoveDialog target={target} storeys={storeys} onChanged={onChanged} />
    ),
  });
  const open = () => {
    before();
    openDialog({ entityIds: [...selection.ids] });
  };
  useAction({
    id: STOREY_MOVE_DIALOG,
    changesProject: true,
    icon: STOREY_MOVE_ACTION.icon,
    label: "Auf Geschoss",
    title: "Die Auswahl auf ein Geschoss verschieben oder auf Geschosse kopieren",
    disabled: selection.ids.size === 0,
    run: open,
  });
  return doneAtOnce(() => {
    if (selection.ids.size > 0) {
      open();
    }
  });
}

/**
 * The popup „Auf Geschoss“, registered as {@link STOREY_MOVE_DIALOG}, like „Auf Geschoss
 * verschieben/kopieren“ in Archicad: the action *Verschieben* or *Kopieren* and the
 * `storeys` of the project, the highest on top. *Verschieben* takes one Storey (radio
 * buttons), *Kopieren* one or more (check boxes); the button that does it is named after
 * the action and greyed out until a Storey is chosen. It hands `target.entityIds` and the
 * chosen Storeys, from the bottom to the top, to `moveToStoreys`: accepted, the popup
 * closes and the new project state goes to `onChanged`; blocked or an error, the popup
 * stays open and shows the core's message. „Abbrechen“ and Escape close it without a
 * change. The popup is mounted only while it is open, so it starts empty every time.
 */
export function StoreyMoveDialog({
  target,
  storeys,
  onChanged,
}: {
  target: StoreyMoveTarget;
  storeys: readonly ProjectStorey[];
  onChanged: (state: ProjectState) => void;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const [copy, setCopy] = useState(false);
  // The Storeys chosen, by ID; for Verschieben at most one.
  const [chosen, setChosen] = useState<ReadonlySet<string>>(() => new Set());
  // Why the core did not move or copy, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  // While the core works on it.
  const [busy, setBusy] = useState(false);
  const close = () => contract.closeDialog(STOREY_MOVE_DIALOG);
  const action = copy ? "Kopieren" : "Verschieben";

  const choose = (storeyId: string, on: boolean) =>
    setChosen((current) => {
      if (!copy) {
        return new Set([storeyId]);
      }
      const next = new Set(current);
      if (on) {
        next.add(storeyId);
      } else {
        next.delete(storeyId);
      }
      return next;
    });
  const switchTo = (toCopy: boolean) => {
    setCopy(toCopy);
    // A Storey chosen for Verschieben stays chosen for Kopieren, not the other way round.
    setChosen((current) => (toCopy || current.size <= 1 ? current : new Set()));
  };

  async function confirm(event: FormEvent) {
    event.preventDefault();
    if (busy || chosen.size === 0) {
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      // The core's message stays in the popup, not in a toast.
      const handleChange = changeHandler(onChanged, setRefusal);
      const ids = storeys.filter((storey) => chosen.has(storey.id)).map((storey) => storey.id);
      if (
        handleChange(await backend.moveToStoreys([...target.entityIds], ids, copy)) === "accepted"
      ) {
        close();
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="dialog-form" onSubmit={(event) => void confirm(event)}>
      <fieldset className="parameter-group">
        <legend>Aktion</legend>
        <label className="parameter-field">
          <input
            type="radio"
            name="storey-move-action"
            checked={!copy}
            onChange={() => switchTo(false)}
          />
          Verschieben
        </label>
        <label className="parameter-field">
          <input
            type="radio"
            name="storey-move-action"
            checked={copy}
            onChange={() => switchTo(true)}
          />
          Kopieren
        </label>
      </fieldset>
      <fieldset className="parameter-group">
        <legend>{copy ? "Auf die Geschosse" : "Auf das Geschoss"}</legend>
        {[...storeys].reverse().map((storey) => (
          <label key={storey.id} className="parameter-field">
            <input
              type={copy ? "checkbox" : "radio"}
              name="storey-move-storey"
              checked={chosen.has(storey.id)}
              onChange={(event) => choose(storey.id, event.target.checked)}
            />
            {storey.name}
          </label>
        ))}
      </fieldset>
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <button type="submit" className="btn primary" disabled={busy || chosen.size === 0}>
          {action}
        </button>
        <button type="button" className="btn" onClick={close}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}
