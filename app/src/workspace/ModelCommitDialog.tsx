import { useCallback, useState, type FormEvent } from "react";

import { useBackend } from "../backend/BackendContext";
import { useAction, useDialogFor, useLayoutContract, useOpenDialog } from "../layout/contract";

/** The id of the dialog „Model Commit“ with the layout contract, and of its action. */
export const MODEL_COMMIT_DIALOG = "model-commit";

/** What wants to know about every Model Commit that is made (#359), e.g. the panel „Git“. */
const commitListeners = new Set<() => void>();

/**
 * Calls `listener` after every Model Commit made through the dialog, until the returned
 * function takes it back: the Working Changes are none after it.
 */
export function onModelCommitted(listener: () => void): () => void {
  commitListeners.add(listener);
  return () => void commitListeners.delete(listener);
}

/** Tells the {@link onModelCommitted} listeners of a Model Commit, also one made in the panel Git. */
export function announceModelCommit(): void {
  commitListeners.forEach((listener) => listener());
}

/** What the dialog „Model Commit“ is opened for. */
export interface ModelCommitTarget {
  /**
   * Called once the Model Commit is made, e.g. to switch the branch after „Erst committen…“
   * (#361). Only this opening counts: the dialog opened again does not call it.
   */
  readonly afterCommit?: () => void;
}

/**
 * Opens the dialog „Model Commit“, which {@link useModelCommitAction} registers, for the
 * calling component. `afterCommit` is called once the commit is made; without it, nothing
 * follows the commit.
 */
export function useOpenModelCommit(): (afterCommit?: () => void) => void {
  const open = useOpenDialog<ModelCommitTarget>(MODEL_COMMIT_DIALOG);
  return useCallback((afterCommit) => open({ afterCommit }), [open]);
}

/**
 * Offers „Model Commit“ as an action while the calling component is mounted, and registers
 * its dialog as {@link MODEL_COMMIT_DIALOG}, which hands its confirmation to `notify`: the
 * action opens it.
 */
export function useModelCommitAction(notify: (message: string) => void): void {
  const open = useDialogFor<ModelCommitTarget>({
    id: MODEL_COMMIT_DIALOG,
    title: "Model Commit",
    component: (target) => <ModelCommitDialog notify={notify} target={target} />,
  });
  useAction({
    id: MODEL_COMMIT_DIALOG,
    icon: "commit",
    label: "Model Commit",
    title: "Den Stand des Projekts mit einer Nachricht festhalten",
    run: () => open({}),
  });
}

/**
 * The dialog „Model Commit“, registered as {@link MODEL_COMMIT_DIALOG}: a field for the
 * title, one for the description (several lines, may stay empty), „Commit“ and „Abbrechen“.
 * Without a title there is no commit. „Commit“ makes
 * the Model Commit through the backend; once it is made, the dialog closes and hands its
 * confirmation to `notify`, which shows it after the dialog is gone. When the core makes
 * none („Keine Änderungen“, Validation Errors, no author in the Git configuration), the
 * dialog stays open and shows the core's message. „Abbrechen“ closes it without a commit. After
 * a commit, `target.afterCommit` is called (#361).
 */
export function ModelCommitDialog({
  notify,
  target,
}: {
  notify: (message: string) => void;
  target?: ModelCommitTarget;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  // Why the core made no commit, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  // While the core commits.
  const [busy, setBusy] = useState(false);
  const canCommit = title.trim() !== "" && !busy;

  async function commit(event: FormEvent) {
    event.preventDefault();
    if (!canCommit) {
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      const result = await backend.modelCommit(title, description);
      if (result.status === "ok") {
        notify(`Model Commit „${title.trim()}“ erstellt.`);
        announceModelCommit();
        contract.closeDialog(MODEL_COMMIT_DIALOG);
        target?.afterCommit?.();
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
        <span className="field-label">Titel</span>
        <input
          className="field-input"
          type="text"
          value={title}
          onChange={(event) => setTitle(event.target.value)}
        />
      </label>
      <label className="field">
        <span className="field-label">Beschreibung</span>
        <textarea
          className="field-input"
          rows={4}
          value={description}
          onChange={(event) => setDescription(event.target.value)}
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
