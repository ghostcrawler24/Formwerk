import { useState, type FormEvent } from "react";

import { useBackend } from "../backend/BackendContext";
import { useAction, useDialog, useLayoutContract } from "../layout/contract";

/** The id of the dialog „Model Commit“ with the layout contract, and of its action. */
export const MODEL_COMMIT_DIALOG = "model-commit";

/**
 * Offers „Model Commit“ as an action while the calling component is mounted, and registers
 * its dialog as {@link MODEL_COMMIT_DIALOG}, which hands its confirmation to `notify`: the
 * action opens it.
 */
export function useModelCommitAction(notify: (message: string) => void): void {
  const contract = useLayoutContract();
  useDialog({
    id: MODEL_COMMIT_DIALOG,
    title: "Model Commit",
    component: <ModelCommitDialog notify={notify} />,
  });
  useAction({
    id: MODEL_COMMIT_DIALOG,
    icon: "commit",
    label: "Model Commit",
    title: "Den Stand des Projekts mit einer Nachricht festhalten",
    run: () => contract.openDialog(MODEL_COMMIT_DIALOG),
  });
}

/**
 * The dialog „Model Commit“, registered as {@link MODEL_COMMIT_DIALOG}: a field for the
 * message, „Commit“ and „Abbrechen“. Without a message there is no commit. „Commit“ makes
 * the Model Commit through the backend; once it is made, the dialog closes and hands its
 * confirmation to `notify`, which shows it after the dialog is gone. When the core makes
 * none („Keine Änderungen“, Validation Errors, no author in the Git configuration), the
 * dialog stays open and shows the core's message. „Abbrechen“ closes it without a commit.
 */
export function ModelCommitDialog({ notify }: { notify: (message: string) => void }) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const [message, setMessage] = useState("");
  // Why the core made no commit, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  // While the core commits.
  const [busy, setBusy] = useState(false);
  const canCommit = message.trim() !== "" && !busy;

  async function commit(event: FormEvent) {
    event.preventDefault();
    if (!canCommit) {
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      const result = await backend.modelCommit(message);
      if (result.status === "ok") {
        notify(`Model Commit „${message.trim()}“ erstellt.`);
        contract.closeDialog(MODEL_COMMIT_DIALOG);
        return;
      }
      setRefusal(result.error.message);
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="dialog-form" onSubmit={(event) => void commit(event)}>
      <label className="field">
        <span className="field-label">Nachricht</span>
        <input
          className="field-input"
          type="text"
          value={message}
          onChange={(event) => setMessage(event.target.value)}
        />
      </label>
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <button type="submit" className="btn primary" disabled={!canCommit}>
          Commit
        </button>
        <button
          type="button"
          className="btn"
          onClick={() => contract.closeDialog(MODEL_COMMIT_DIALOG)}
        >
          Abbrechen
        </button>
      </div>
    </form>
  );
}
