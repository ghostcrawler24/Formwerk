import { useEffect, useState } from "react";

import type {
  ChangeOperation,
  ChangeValidation,
  ParameterState,
  ProjectState,
  WorkingChange,
  WorkingChanges,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useLayoutContract } from "../layout/contract";
import { MODEL_COMMIT_DIALOG, onModelCommitted } from "./ModelCommitDialog";
import { useCurrentSelectionTarget, type SelectionTargets } from "./SelectionTarget";

/** How an entry names what happened to its component. */
const OPERATION_WORDS: Record<ChangeOperation, string> = {
  created: "erstellt",
  updated: "geändert",
  deleted: "gelöscht",
};

/** How an entry names the core's check. */
const VALIDATION_WORDS: Record<ChangeValidation, string> = {
  valid: "Gültig",
  warning: "Warnung",
  error: "Fehler",
};

/** What the part shows: nothing yet, the core's message, or the Working Changes. */
type Loaded =
  | { readonly kind: "loading" }
  | { readonly kind: "failed"; readonly message: string }
  | { readonly kind: "loaded"; readonly changes: WorkingChanges };

/**
 * The part „Working Changes“ of the panel „Git“ (#357): what changed since the last commit of
 * the current branch, one entry per component as the core's Change Summary gives it, named
 * after the component („Wand wall-001 geändert“, „Fenster window-001 in wall-001 erstellt“,
 * „Wand wall-003 mit window-004 gelöscht“), with its check (Gültig, Warnung, Fehler) and its
 * changed parameters „vorher → nachher“, where a missing field is „fehlt“, not `null`.
 *
 * A click on a component that is there selects it in the view shown and moves the view to
 * it; a deleted one, a Storey or a CAD Attribute selects nothing. The list loads anew with
 * every new `project`, so after every change, Rückgängig and Wiederholen.
 */
export function GitWorkingChanges({
  project,
  targets,
}: {
  project: ProjectState;
  targets: SelectionTargets;
}) {
  const backend = useBackend();
  const target = useCurrentSelectionTarget(targets);
  const contract = useLayoutContract();
  const [loaded, setLoaded] = useState<Loaded>({ kind: "loading" });
  // Counts the Model Commits made, which load the list anew: a commit changes no project state.
  const [commits, setCommits] = useState(0);
  useEffect(() => onModelCommitted(() => setCommits((count) => count + 1)), []);
  useEffect(() => {
    // Only the answer for the newest state counts.
    let current = true;
    void backend.workingChanges().then((result) => {
      if (current) {
        setLoaded(
          result.status === "ok"
            ? { kind: "loaded", changes: result.data }
            : { kind: "failed", message: result.error.message },
        );
      }
    });
    return () => {
      current = false;
    };
  }, [backend, project, commits]);
  const show = (entityId: string) => {
    target?.select([entityId], "replace");
    target?.reveal?.(entityId);
  };

  const commitButton = (
    <button
      type="button"
      className="btn"
      onClick={() => contract.openDialog(MODEL_COMMIT_DIALOG)}
    >
      Commit…
    </button>
  );
  if (loaded.kind === "loading") {
    return commitButton;
  }
  if (loaded.kind === "failed") {
    return (
      <>
        <p className="git-message">{loaded.message}</p>
        {commitButton}
      </>
    );
  }
  if (loaded.changes.entries.length === 0) {
    return (
      <>
        <p className="git-message">Keine Working Changes seit dem letzten Commit.</p>
        {commitButton}
      </>
    );
  }
  return (
    <>
      {commitButton}
      <ul className="git-changes" aria-label="Working Changes">
        {loaded.changes.entries.map((entry) => (
          <li key={entry.entityId} className={`git-change git-change-${entry.validation}`}>
            {isSelectable(entry) ? (
              <button
                type="button"
                className="git-change-title git-change-jump"
                onClick={() => show(entry.entityId)}
              >
                {entryTitle(entry)}
              </button>
            ) : (
              <span className="git-change-title">{entryTitle(entry)}</span>
            )}
            <span className="git-change-check">{VALIDATION_WORDS[entry.validation]}</span>
            {entry.parameters.length === 0 ? null : (
              <ul className="git-parameters" aria-label={`Parameter von ${entry.entityId}`}>
                {entry.parameters.map((parameter) => (
                  <li key={parameter.path}>
                    {`${parameter.path}: ${stateText(parameter.before)} → ${stateText(parameter.after)}`}
                  </li>
                ))}
              </ul>
            )}
          </li>
        ))}
      </ul>
    </>
  );
}

/**
 * E.g. „Fenster window-001 in wall-001 erstellt“, „Wand wall-003 mit window-004 gelöscht“; a
 * CAD Attribute by its own name, which the core gives with its kind: „Layer Wand geändert“.
 */
function entryTitle(entry: WorkingChange): string {
  if (entry.entityKind === "cadAttribute") {
    return `${entry.name} ${OPERATION_WORDS[entry.operation]}`;
  }
  const host = entry.hostId === null ? "" : ` in ${entry.hostId}`;
  const deleted =
    entry.deletedSubblocks.length === 0 ? "" : ` mit ${entry.deletedSubblocks.join(", ")}`;
  return `${entry.name} ${entry.entityId}${host}${deleted} ${OPERATION_WORDS[entry.operation]}`;
}

/** Whether a click on `entry` selects its component: a 3D Object that is still there. */
function isSelectable(entry: WorkingChange): boolean {
  return entry.entityKind === "object3d" && entry.operation !== "deleted";
}

/** A parameter's value as the entry shows it: „fehlt“ for a missing field, else its JSON. */
function stateText(state: ParameterState): string {
  if (state.state === "missing") {
    return "fehlt";
  }
  return typeof state.value === "string" ? state.value : JSON.stringify(state.value);
}
