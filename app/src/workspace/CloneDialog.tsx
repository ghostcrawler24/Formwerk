import { useId, useState, type FormEvent } from "react";

import type { ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction, useDialog, useLayoutContract } from "../layout/contract";
import "./CloneDialog.css";

/** The id of the dialog „Von GitHub öffnen“ with the layout contract, and of its action. */
export const CLONE_DIALOG = "clone-project";

/**
 * Offers „Von GitHub öffnen…“ as an action of the menu „Projekt“ while the calling component
 * is mounted, and registers its dialog as {@link CLONE_DIALOG}, which hands the project it
 * cloned and opened to `onOpened`: the action opens it.
 */
export function useCloneAction(onOpened: (project: ProjectState) => void): void {
  const contract = useLayoutContract();
  useDialog({
    id: CLONE_DIALOG,
    title: "Von GitHub öffnen",
    component: <CloneDialog onOpened={onOpened} />,
  });
  useAction({
    id: CLONE_DIALOG,
    label: "Von GitHub öffnen…",
    menu: "project",
    title: "Ein Projekt von GitHub in einen neuen Ordner klonen und öffnen",
    run: () => contract.openDialog(CLONE_DIALOG),
  });
}

/**
 * The dialog „Von GitHub öffnen“, registered as {@link CLONE_DIALOG}: the field „Adresse“ of
 * the repository (a GitHub address or the path of a bare repository), „Ordner wählen…“ for the
 * new or empty folder the project is cloned into, and „Öffnen“, which is greyed out until
 * both are given. The core clones outside its lock, so the dialog says „Klonen läuft…“ and
 * goes on to show the project; once it is open, the dialog closes and the project goes to
 * `onOpened`. When the core opens none (no connection, no Formwerk project in the repository,
 * a folder that is not empty), the dialog stays open and shows its message. „Abbrechen“ and
 * Escape close it. It is mounted only while it is open, so it starts empty every time.
 */
export function CloneDialog({ onOpened }: { onOpened: (project: ProjectState) => void }) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const [address, setAddress] = useState("");
  const [folder, setFolder] = useState<string | null>(null);
  // Why the core opened no project, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const addressId = useId();
  const folderId = useId();

  async function chooseFolder() {
    const chosen = await backend.pickFolder("Neuen oder leeren Ordner für das Projekt wählen");
    if (chosen !== null) {
      setFolder(chosen);
    }
  }

  async function confirm(event: FormEvent) {
    event.preventDefault();
    if (busy || folder === null || address.trim() === "") {
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      const result = await backend.cloneProject(address.trim(), folder);
      if (result.status === "ok") {
        contract.closeDialog(CLONE_DIALOG);
        onOpened(result.data);
      } else {
        setRefusal(result.error.message);
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="dialog-form clone-form" onSubmit={(event) => void confirm(event)}>
      <div className="field">
        <label className="field-label" htmlFor={addressId}>
          Adresse
        </label>
        <input
          id={addressId}
          className="field-input"
          type="text"
          placeholder="https://github.com/…"
          spellCheck={false}
          value={address}
          onChange={(event) => setAddress(event.target.value)}
        />
      </div>
      <div className="field">
        <label className="field-label" htmlFor={folderId}>
          Zielordner
        </label>
        <div className="clone-folder">
          <input
            id={folderId}
            className="field-input"
            type="text"
            readOnly
            placeholder="Neuer oder leerer Ordner"
            value={folder ?? ""}
          />
          <button type="button" className="btn" disabled={busy} onClick={() => void chooseFolder()}>
            Ordner wählen…
          </button>
        </div>
      </div>
      {busy ? <p role="status">Klonen läuft…</p> : null}
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <button
          type="submit"
          className="btn primary"
          disabled={busy || folder === null || address.trim() === ""}
        >
          Öffnen
        </button>
        <button type="button" className="btn" onClick={() => contract.closeDialog(CLONE_DIALOG)}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}
