import { useLayoutEffect, useRef, useState, type FormEvent } from "react";

import { useBackend } from "../backend/BackendContext";
import { useDialogFor, useLayoutContract } from "../layout/contract";
import { doneAtOnce } from "./ChangeAction";
import type { ChangeHandler } from "./Changes";
import type { EditActionContext, EditActionDescription, EditActionInstance } from "./EditActions";

/**
 * The Edit Action „Als Typ speichern“ (#345), on the body of a selected window or door: it
 * opens the dialog of the same name for the name of the new type, and OK makes a Window or
 * Door Type of the values of the opening, which then names it (see
 * {@link useSaveAsTypeAction}). Windows and doors only, one at a time.
 */
export const SAVE_AS_TYPE_ACTION: EditActionDescription = {
  id: "save-as-type",
  name: "Als Typ speichern",
  icon: "save-as-type",
  shortcut: null,
  kinds: ["window", "door"],
  hotspots: ["body"],
  refusal: (selection) =>
    selection.size === 1 ? null : "Nur eine Öffnung auf einmal lässt sich als Typ speichern.",
  use: useSaveAsTypeAction,
};

/** The id of the dialog „Als Typ speichern“ with the layout contract. */
export const SAVE_AS_TYPE_DIALOG = "save-as-type";

/** What the dialog is opened for: the opening, its name to start with and the answer's way. */
interface SaveAsTypeTarget {
  readonly entityId: string;
  /** „Neuer Fenstertyp“ for a window, „Neuer Türtyp“ for a door, like a new type of the editor. */
  readonly name: string;
  readonly onChange: ChangeHandler;
}

/**
 * „Als Typ speichern“ on the opening selected in a view: its start, from the Pet Palette with
 * the click on the body, first calls `before`, so an input begun stops, then opens the dialog,
 * which it registers. It is done at once.
 */
function useSaveAsTypeAction({
  selection,
  openings = [],
  before,
  handleChange,
}: EditActionContext): EditActionInstance {
  const backend = useBackend();
  const openDialog = useDialogFor<SaveAsTypeTarget>({
    id: SAVE_AS_TYPE_DIALOG,
    title: "Als Typ speichern",
    component: (target) => (
      <SaveAsTypeDialog
        target={target}
        save={(name) => backend.saveAsType({ entityId: target.entityId, name }).then(target.onChange)}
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
    const door = openings.some((opening) => opening.entityId === entityId && opening.kind === "door");
    openDialog({
      entityId,
      name: door ? "Neuer Türtyp" : "Neuer Fenstertyp",
      onChange: (result) => latestHandleChange.current(result),
    });
  });
}

/**
 * The dialog „Als Typ speichern“: the name of the new type, which may not be empty (OK is
 * greyed out until it is not); its code is the next free one, which the core gives. OK closes
 * the dialog and sends the change, whose answer goes to `target.onChange`.
 */
function SaveAsTypeDialog({
  target,
  save,
}: {
  target: SaveAsTypeTarget;
  save: (name: string) => Promise<unknown>;
}) {
  const contract = useLayoutContract();
  const [name, setName] = useState(target.name);
  const empty = name.trim() === "";

  const confirm = (event: FormEvent) => {
    event.preventDefault();
    if (empty) {
      return;
    }
    contract.closeDialog(SAVE_AS_TYPE_DIALOG);
    void save(name.trim());
  };

  return (
    <form className="dialog-form" onSubmit={confirm}>
      <label className="parameter-field">
        <span>Name</span>
        <input
          className="field-input"
          type="text"
          aria-label="Name"
          aria-invalid={empty}
          value={name}
          onChange={(event) => setName(event.target.value)}
        />
      </label>
      <div className="dialog-buttons">
        <button type="submit" className="btn primary" disabled={empty}>
          OK
        </button>
        <button type="button" className="btn" onClick={() => contract.closeDialog(SAVE_AS_TYPE_DIALOG)}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}
