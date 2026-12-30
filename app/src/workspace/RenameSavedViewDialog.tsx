import { useState, type FormEvent } from "react";

import { useBackend } from "../backend/BackendContext";
import type { ProjectSavedView } from "../backend/BackendClient";
import { useDialogFor, useLayoutContract } from "../layout/contract";
import type { ChangeHandler } from "./Changes";
import { LockableButton } from "./LockableButton";

/** The id of the dialog „Saved View umbenennen“ (#582) with the layout contract. */
export const RENAME_SAVED_VIEW_DIALOG = "rename-saved-view";

/**
 * Registers the dialog „Saved View umbenennen“ as {@link RENAME_SAVED_VIEW_DIALOG} while the
 * calling component is mounted; the function returned opens it for a Saved View. The answer of
 * the core goes to `handleChange`.
 */
export function useRenameSavedViewDialog(
  handleChange: ChangeHandler,
): (savedView: ProjectSavedView) => void {
  return useDialogFor<ProjectSavedView | undefined>({
    id: RENAME_SAVED_VIEW_DIALOG,
    title: "Saved View umbenennen",
    component: (savedView) =>
      savedView === undefined ? (
        <></>
      ) : (
        <RenameSavedViewDialog savedView={savedView} handleChange={handleChange} />
      ),
  });
}

/**
 * The dialog „Saved View umbenennen“: a field with the name, „Umbenennen“ (greyed out without a
 * name and with the one it has) and „Abbrechen“. Once the core renamed the Saved View, the dialog
 * closes; when it refuses, the dialog stays open and shows its message.
 */
function RenameSavedViewDialog({
  savedView,
  handleChange,
}: {
  savedView: ProjectSavedView;
  handleChange: ChangeHandler;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const [name, setName] = useState(savedView.name);
  // Why the core did not rename it, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  // While the core writes it.
  const [busy, setBusy] = useState(false);
  const canRename = name.trim() !== "" && name.trim() !== savedView.name && !busy;

  async function rename(event: FormEvent) {
    event.preventDefault();
    if (!canRename) {
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      const result = await backend.renameSavedView(savedView.id, name.trim());
      if (result.status === "error") {
        setRefusal(result.error.message);
        return;
      }
      if (result.data.status === "blocked") {
        setRefusal(result.data.message);
        return;
      }
      contract.closeDialog(RENAME_SAVED_VIEW_DIALOG);
      handleChange(result);
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="dialog-form" onSubmit={(event) => void rename(event)}>
      <label className="field">
        <span className="field-label">Name</span>
        <input
          className="field-input"
          type="text"
          value={name}
          aria-invalid={refusal === null ? undefined : "true"}
          onChange={(event) => setName(event.target.value)}
          onFocus={(event) => event.target.select()}
        />
      </label>
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <LockableButton type="submit" className="btn primary" disabled={!canRename}>
          Umbenennen
        </LockableButton>
        <button
          type="button"
          className="btn"
          onClick={() => contract.closeDialog(RENAME_SAVED_VIEW_DIALOG)}
        >
          Abbrechen
        </button>
      </div>
    </form>
  );
}
