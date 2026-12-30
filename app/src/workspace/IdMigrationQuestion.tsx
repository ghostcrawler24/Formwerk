import { useEffect, useState } from "react";

import type { ProjectState, SwitchChoice } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useDialogFor, useLayoutContract } from "../layout/contract";
import { SwitchChangesDialog } from "./GitBranches";
import { LockableButton } from "./LockableButton";
import { useOpenModelCommit } from "./ModelCommitDialog";

/** The dialog that asks before the current branch in an old format is migrated. */
export const ID_MIGRATION_DIALOG = "id-migration-with-changes";

/** The branch the question is about, with the core's reason if its migration failed. */
interface PendingMigration {
  readonly branch: string;
  readonly failure: string | null;
}

/**
 * The question of the migration on opening (#465): the core migrates every branch from before
 * the ID system of ADR 0019, with a Freeform from before it was a kind of its own (#553) or
 * without Views (#579), but the current one if it has Working Changes, and names it in the state
 * (`pending`). It does not say which of them is old, so the text names just „das neue Format“.
 * Then {@link ID_MIGRATION_DIALOG} asks as before a switch of branch:
 * „Erst committen…“ (the Model Commit, then the migration), „Verwerfen und umstellen“ and
 * „Abbrechen“, which leaves the branch in the old format until the project is opened or the
 * branch switched to again.
 * If the migration failed (#678, `failure`), e.g. without an author in the Git configuration,
 * {@link MigrationFailedDialog} says why instead: committing or discarding would not help.
 * The state after the migration goes to `onChanged`. It asks once for each opening, and again if
 * trying again leaves another question.
 */
export function useIdMigrationQuestion(
  pending: string | null | undefined,
  failure: string | null | undefined,
  onChanged: (state: ProjectState) => void,
): void {
  const backend = useBackend();
  const openModelCommit = useOpenModelCommit();

  /** The migration with `choice` for the Working Changes; the core's message if it failed. */
  async function migrate(choice: SwitchChoice | null): Promise<string | null> {
    const result = await backend.migrateCurrentBranch(choice);
    if (result.status === "ok") {
      onChanged(result.data);
      return null;
    }
    return result.error.message;
  }

  /** The migration once more; the core's reason if it failed again. */
  async function retry(): Promise<string | null> {
    const result = await backend.migrateCurrentBranch(null);
    if (result.status !== "ok") {
      return result.error.message;
    }
    onChanged(result.data);
    return result.data.idMigrationFailure ?? null;
  }

  const ask = useDialogFor<PendingMigration | undefined>({
    id: ID_MIGRATION_DIALOG,
    title:
      failure === undefined || failure === null
        ? "Du hast Änderungen, die nicht committet sind"
        : "Der Branch ist noch im alten Format",
    component: (target) => {
      if (target === undefined) {
        return <></>;
      }
      const { branch } = target;
      return target.failure !== null ? (
        <MigrationFailedDialog branch={branch} failure={target.failure} onRetry={retry} />
      ) : (
        <SwitchChangesDialog
          dialog={ID_MIGRATION_DIALOG}
          branch={branch}
          texts={{
            question: `Der Branch „${branch}“ wird auf das neue Format umgestellt. Die Änderungen im Projekt lassen sich vorher committen oder verwerfen.`,
            warning: `Alle Änderungen seit dem letzten Commit gehen verloren, auch neue Dateien. Wirklich verwerfen und „${branch}“ umstellen?`,
            discard: "Verwerfen und umstellen",
          }}
          onCommit={() => openModelCommit(() => void migrate(null))}
          onDiscard={() => migrate({ kind: "discard" })}
        />
      );
    },
  });

  useEffect(() => {
    if (pending !== undefined && pending !== null) {
      ask({ branch: pending, failure: failure ?? null });
    }
  }, [pending, failure, ask]);
}

/**
 * Says that `branch` could not be migrated and why (`failure`, the core's message), with
 * „Erneut versuchen“ (`onRetry`; its message, if it failed again, takes the place of `failure`) and
 * „Abbrechen“, which leaves the branch in the old format.
 */
function MigrationFailedDialog({
  branch,
  failure,
  onRetry,
}: PendingMigration & { failure: string; onRetry: () => Promise<string | null> }) {
  const contract = useLayoutContract();
  const [reason, setReason] = useState(failure);
  const [busy, setBusy] = useState(false);

  async function retry() {
    setBusy(true);
    try {
      const message = await onRetry();
      if (message === null) {
        contract.closeDialog(ID_MIGRATION_DIALOG);
      } else {
        setReason(message);
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="dialog-ask">
      <p>{`Der Branch „${branch}“ ließ sich nicht auf das neue Format umstellen.`}</p>
      <p className="dialog-refusal" role="alert">
        {reason}
      </p>
      <div className="dialog-buttons">
        <LockableButton
          type="button"
          className="btn primary"
          disabled={busy}
          onClick={() => void retry()}
        >
          Erneut versuchen
        </LockableButton>
        <button
          type="button"
          className="btn"
          onClick={() => contract.closeDialog(ID_MIGRATION_DIALOG)}
        >
          Abbrechen
        </button>
      </div>
    </div>
  );
}
