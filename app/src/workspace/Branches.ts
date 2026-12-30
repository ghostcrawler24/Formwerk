import { useCallback, useMemo, useState } from "react";

import type { ModelBranch, ProjectState } from "../backend/BackendClient";
import { useBackend, useBackendActivity } from "../backend/BackendContext";
import { keepEqual } from "../project/keepEqual";
import { useProject, useProjectEffect } from "../project/ProjectContext";

/** What a list of branches shows: nothing yet, the core's message, or the branches. */
export type LoadedBranches =
  | { readonly kind: "loading" }
  | { readonly kind: "failed"; readonly message: string }
  | { readonly kind: "loaded"; readonly branches: readonly ModelBranch[] };

/**
 * The Model Branches of the open project, loaded anew with every new state (so after
 * every change and every switch) and `reload`, and `set` to put the answer of a call in their
 * place. Until the core answers, those of before stay, but after a switch the new ones came with
 * the state ({@link BackendActivity.branchesOf}): every place names the new branch in the very
 * moment the model of it shows, however long the other questions to the core take (#503).
 * The caller renders only when they changed (#627).
 */
export function useBranches(reload: unknown = null) {
  const backend = useBackend();
  const activity = useBackendActivity();
  // Those that came last with a state: the next states, which bring none, are no news.
  const known = useProject(
    useMemo(() => {
      let last: readonly ModelBranch[] | undefined;
      return (project: ProjectState) => (last = activity.branchesOf(project) ?? last);
    }, [activity]),
  );
  const [taken, setTaken] = useState(known);
  const [loaded, setLoaded] = useState<LoadedBranches>(() =>
    known === undefined ? { kind: "loading" } : { kind: "loaded", branches: known },
  );
  if (known !== undefined && known !== taken) {
    // While rendering, so the state never shows with the branches of before.
    setTaken(known);
    setLoaded({ kind: "loaded", branches: known });
  }
  useProjectEffect(() => {
    // Only the answer for the newest state counts.
    let current = true;
    void backend.branches().then((result) => {
      if (current) {
        const answer: LoadedBranches =
          result.status === "ok"
            ? { kind: "loaded", branches: result.data }
            : { kind: "failed", message: result.error.message };
        setLoaded((before) => keepEqual(before, answer));
      }
    });
    return () => {
      current = false;
    };
  }, [backend, reload]);
  const set = useCallback(
    (branches: readonly ModelBranch[]) => setLoaded({ kind: "loaded", branches }),
    [],
  );
  return { loaded, set };
}
