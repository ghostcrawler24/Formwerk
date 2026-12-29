import { useCallback, useState } from "react";

import { useBackend } from "../backend/BackendContext";
import { useAction, useDialogFor, useLayoutContract, useOpenDialog } from "../layout/contract";
import { LockableButton } from "./LockableButton";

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

/** The fields of a Model Commit and what came of the last try, see {@link useModelCommit}. */
export interface ModelCommitForm {
  readonly title: string;
  readonly setTitle: (title: string) => void;
  readonly description: string;
  readonly setDescription: (description: string) => void;
  /** Why the core made no commit, until the next try. */
  readonly refusal: string | null;
  /** While the core commits. */
  readonly busy: boolean;
  /** Makes the Model Commit of the fields, unless one is under way. */
  readonly commit: () => Promise<void>;
}

/**
 * A Model Commit (#359) with a title and a description, for the dialog and the panel Git
 * (#374): `commit` hands both to the core as typed. Once the core made the commit, the fields
 * are empty, the {@link onModelCommitted} listeners hear of it and `onCommitted` gets the
 * confirmation; when it makes none (no title, Validation Errors, „Keine Änderungen“, no
 * author), its message is the `refusal` and the fields keep what was typed.
 */
export function useModelCommit(onCommitted: (confirmation: string) => void): ModelCommitForm {
  const backend = useBackend();
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [refusal, setRefusal] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function commit() {
    if (busy) {
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      const result = await backend.modelCommit(title, description);
      if (result.status === "ok") {
        setTitle("");
        setDescription("");
        announceModelCommit();
        onCommitted(`Model Commit „${title.trim()}“ erstellt.`);
      } else {
        setRefusal(result.error.message);
      }
    } finally {
      setBusy(false);
    }
  }

  return { title, setTitle, description, setDescription, refusal, busy, commit };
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
    changesProject: true,
    icon: "commit",
    label: "Model Commit",
    title: "Den Stand des Projekts mit einer Nachricht festhalten",
    run: () => open({}),
  });
}

/**
 * The dialog „Model Commit“, registered as {@link MODEL_COMMIT_DIALOG}: a field for the
 * title, one for the description (several lines, may stay empty), „Commit“ and „Abbrechen“.
 * „Commit“ makes the Model Commit through the backend ({@link useModelCommit}); once it is
 * made, the dialog closes and hands its confirmation to `notify`, which shows it after the
 * dialog is gone. When the core makes none (no title, „Keine Änderungen“, Validation Errors,
 * no author in the Git configuration), the dialog stays open and shows the core's message.
 * „Abbrechen“ closes it without a commit. After a commit, `target.afterCommit` is called
 * (#361).
 */
export function ModelCommitDialog({
  notify,
  target,
}: {
  notify: (message: string) => void;
  target?: ModelCommitTarget;
}) {
  const contract = useLayoutContract();
  const { title, setTitle, description, setDescription, refusal, busy, commit } =
    useModelCommit((confirmation) => {
      notify(confirmation);
      contract.closeDialog(MODEL_COMMIT_DIALOG);
      target?.afterCommit?.();
    });

  return (
    <form
      className="dialog-form"
      onSubmit={(event) => {
        event.preventDefault();
        void commit();
      }}
    >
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
        <LockableButton type="submit" className="btn primary" disabled={busy}>
          Commit
        </LockableButton>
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
