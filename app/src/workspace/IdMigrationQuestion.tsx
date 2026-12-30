import { useEffect } from "react";

import type { ProjectState, SwitchChoice } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useDialogFor } from "../layout/contract";
import { SwitchChangesDialog } from "./GitBranches";
import { useOpenModelCommit } from "./ModelCommitDialog";

/** The dialog that asks before the current branch in an old format is migrated. */
export const ID_MIGRATION_DIALOG = "id-migration-with-changes";

/**
 * The question of the migration on opening (#465): the core migrates every branch from before
 * the ID system of ADR 0019, with a Freeform from before it was a kind of its own (#553) or
 * without Views (#579), but the current one if it has Working Changes, and names it in the state
 * (`pending`). It does not say which of them is old, so the text names just „das neue Format“.
 * Then {@link ID_MIGRATION_DIALOG} asks as before a switch of branch:
 * „Erst committen…“ (the Model Commit, then the migration), „Verwerfen und umstellen“ and
 * „Abbrechen“, which leaves the branch in the old format until the project is opened or the
 * branch switched to again.
 * The state after the migration goes to `onChanged`. It asks once for each opening.
 */
export function useIdMigrationQuestion(
  pending: string | null | undefined,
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

  const ask = useDialogFor<string | undefined>({
    id: ID_MIGRATION_DIALOG,
    title: "Du hast Änderungen, die nicht committet sind",
    component: (branch) =>
      branch === undefined ? (
        <></>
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
      ),
  });

  useEffect(() => {
    if (pending !== undefined && pending !== null) {
      ask(pending);
    }
  }, [pending, ask]);
}
