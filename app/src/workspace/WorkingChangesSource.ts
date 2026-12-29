import { useEffect, useMemo, useState } from "react";

import type {
  BackendClient,
  ErrorMessage,
  ProjectState,
  Result,
  WorkingChanges,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { onModelCommitted } from "./ModelCommitDialog";

/**
 * Gives the Working Changes (`workingChanges`) of the open project. Who asks while the core
 * still answers another one gets the same answer; after it the core is asked anew, since the
 * project folder may have been edited by hand. After every change, „Aktualisieren“ and Model
 * Commit there is a loader of its own, so an effect with the loader as its dependency runs
 * anew then and never gets the Working Changes of before.
 */
export type WorkingChangesLoader = () => Promise<Result<WorkingChanges, ErrorMessage>>;

/**
 * The loader of the Working Changes for the state `project` and the last Model Commit, which
 * changes no project state. The list „Changes“ and the history share one (#500): both need the
 * Working Changes after every step, and the core is asked once.
 */
export function useWorkingChangesLoader(project: ProjectState): WorkingChangesLoader {
  const backend = useBackend();
  // Counts the Model Commits made.
  const [commits, setCommits] = useState(0);
  useEffect(() => onModelCommitted(() => setCommits((count) => count + 1)), []);
  return useMemo(() => loaderFor(backend, project, commits), [backend, project, commits]);
}

/** The loader for `_project` and `_commits`, which only tell it from that of another state. */
function loaderFor(
  backend: BackendClient,
  _project: ProjectState,
  _commits: number,
): WorkingChangesLoader {
  let running: ReturnType<WorkingChangesLoader> | null = null;
  return () => {
    running ??= backend.workingChanges().finally(() => {
      running = null;
    });
    return running;
  };
}
