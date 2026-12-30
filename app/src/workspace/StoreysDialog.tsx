import { useEffect, useRef, useState, type FormEvent } from "react";

import type { ProjectState, ProjectStorey } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction, useDialog, useLayoutContract } from "../layout/contract";
import { changeHandler } from "./Changes";
import {
  canDelete,
  changesStoreys,
  deleteRow,
  elevationOf,
  heightOf,
  insertAbove,
  insertBelow,
  markRow,
  renameRow,
  settleElevation,
  settleHeight,
  storeyEntries,
  storeyList,
  typeElevation,
  typeHeight,
  type StoreyRow,
} from "./StoreyList";
import { lengthSymbol, useUnits } from "./Units";
import "./StoreysDialog.css";

/** The id of the popup „Geschosse“ with the layout contract, and of its action. */
export const STOREYS_DIALOG = "storeys";

/**
 * Offers „Geschosse“ as an action of the menu „Projekt“ while the calling component is
 * mounted, and registers its popup as {@link STOREYS_DIALOG} for `storeys` and `onChanged`:
 * the action opens it. It belongs to the project, not to a tab.
 */
export function useStoreysAction(
  storeys: readonly ProjectStorey[],
  onChanged: (state: ProjectState) => void,
): void {
  const contract = useLayoutContract();
  useDialog({
    id: STOREYS_DIALOG,
    title: "Geschosse",
    component: <StoreysDialog storeys={storeys} onChanged={onChanged} />,
  });
  useAction({
    id: STOREYS_DIALOG,
    changesProject: true,
    label: "Geschosse",
    menu: "project",
    title: "Die Geschosse des Projekts verwalten",
    run: () => contract.openDialog(STOREYS_DIALOG),
  });
}

/**
 * The popup „Geschosse“, registered as {@link STOREYS_DIALOG}, like the storey settings in
 * ArchiCAD: a row per Storey of `storeys` (the project's, in ascending order), the highest
 * on top, with fields for name, elevation and Storey height; one row is marked, at first the
 * top one, and a click marks another. A new height moves the Storeys above, a new elevation
 * changes the height of the Storey below (see {@link typeHeight}, {@link typeElevation}).
 * „Darüber einfügen“ and „Darunter einfügen“ insert a new Storey next to the marked one and
 * move the Storeys on that side (see {@link insertAbove}); the new row is marked with its
 * name ready to be typed over. „Löschen“ removes the marked row, not the last one.
 * Everything stays in the popup until OK. While an elevation is no number, or a height no
 * number greater than 0, its field is marked and OK and inserting are greyed out; the core
 * checks the rest, e.g. a blank name or two Storeys at the same elevation. Keys typed into
 * a field stay there: no shortcut of the floor plan acts in the popup, Strg+Z included.
 *
 * OK without a difference to the Storeys at opening only closes the popup. Otherwise it
 * hands the list from the bottom to the top to `changeStoreys`: accepted, the popup closes
 * and the new project state goes to `onChanged`, so the tabs follow the Storeys; blocked or
 * an error, the popup stays open and shows the core's message. „Abbrechen“ and Escape
 * close it without a change. The popup is mounted only while it is open, so it starts
 * from the project's Storeys every time.
 */
export function StoreysDialog({
  storeys,
  onChanged,
}: {
  storeys: readonly ProjectStorey[];
  onChanged: (state: ProjectState) => void;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  // The Storeys as the popup opened, to tell whether OK changes anything.
  const [opened] = useState(storeys);
  const units = useUnits();
  const [list, setList] = useState(() => storeyList(storeys, units));
  // Why the core did not change the Storeys, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  // While the core changes the Storeys.
  const [busy, setBusy] = useState(false);
  // What OK hands to the core; `null` while an elevation is no number.
  const entries = storeyEntries(list);
  const close = () => contract.closeDialog(STOREYS_DIALOG);

  async function confirm(event: FormEvent) {
    event.preventDefault();
    if (busy || entries === null) {
      return;
    }
    if (!changesStoreys(entries, opened)) {
      close();
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      // The core's message stays in the popup, not in a toast.
      const handleChange = changeHandler(onChanged, setRefusal);
      if (handleChange(await backend.changeStoreys(entries)) === "accepted") {
        close();
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="dialog-form storeys-form" onSubmit={(event) => void confirm(event)}>
      <div className="storeys-tools">
        <button
          type="button"
          className="btn"
          disabled={entries === null}
          onClick={() => setList(insertAbove)}
        >
          Darüber einfügen
        </button>
        <button
          type="button"
          className="btn"
          disabled={entries === null}
          onClick={() => setList(insertBelow)}
        >
          Darunter einfügen
        </button>
        <button
          type="button"
          className="btn"
          disabled={!canDelete(list)}
          onClick={() => setList(deleteRow)}
        >
          Löschen
        </button>
      </div>
      <table className="storeys-table">
        <thead>
          <tr>
            <th scope="col">Name</th>
            <th scope="col">Höhenlage ({lengthSymbol(units)})</th>
            <th scope="col">Geschosshöhe ({lengthSymbol(units)})</th>
          </tr>
        </thead>
        <tbody>
          {[...list.rows].reverse().map((row) => (
            <StoreyRowView
              key={row.key}
              row={row}
              marked={row.key === list.marked}
              onMark={() => setList((current) => markRow(current, row.key))}
              onName={(name) => setList((current) => renameRow(current, row.key, name))}
              onElevation={(text) => setList((current) => typeElevation(current, row.key, text))}
              onElevationLeft={() => setList((current) => settleElevation(current, row.key))}
              onHeight={(text) => setList((current) => typeHeight(current, row.key, text))}
              onHeightLeft={() => setList((current) => settleHeight(current, row.key))}
            />
          ))}
        </tbody>
      </table>
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <button type="submit" className="btn primary" disabled={busy || entries === null}>
          OK
        </button>
        <button type="button" className="btn" onClick={close}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}

/**
 * A row of the popup: fields for name, elevation and Storey height (both in m with three
 * decimals). A field in metres is marked while it holds no valid value. A click or the
 * focus inside the row marks it. A new row comes with its name focused and selected, ready
 * to be typed over.
 */
function StoreyRowView({
  row,
  marked,
  onMark,
  onName,
  onElevation,
  onElevationLeft,
  onHeight,
  onHeightLeft,
}: {
  row: StoreyRow;
  marked: boolean;
  onMark: () => void;
  onName: (name: string) => void;
  onElevation: (text: string) => void;
  onElevationLeft: () => void;
  onHeight: (text: string) => void;
  onHeightLeft: () => void;
}) {
  const nameField = useRef<HTMLInputElement>(null);
  // A row without ID is mounted only when it is inserted.
  const isNew = row.id === null;
  useEffect(() => {
    if (isNew) {
      nameField.current?.focus();
      nameField.current?.select();
    }
  }, [isNew]);
  return (
    <tr
      className="storeys-row"
      aria-selected={marked}
      tabIndex={0}
      onClick={onMark}
      onFocus={onMark}
    >
      <td>
        <input
          className="field-input"
          type="text"
          aria-label="Name"
          ref={nameField}
          value={row.name}
          onChange={(event) => onName(event.target.value)}
        />
      </td>
      <td>
        <input
          className="field-input storeys-metres"
          type="text"
          inputMode="decimal"
          aria-label="Höhenlage"
          aria-invalid={elevationOf(row) === null}
          value={row.elevationText}
          onChange={(event) => onElevation(event.target.value)}
          onBlur={onElevationLeft}
        />
      </td>
      <td>
        <input
          className="field-input storeys-metres"
          type="text"
          inputMode="decimal"
          aria-label="Geschosshöhe"
          aria-invalid={heightOf(row) === null}
          value={row.heightText}
          onChange={(event) => onHeight(event.target.value)}
          onBlur={onHeightLeft}
        />
      </td>
    </tr>
  );
}
