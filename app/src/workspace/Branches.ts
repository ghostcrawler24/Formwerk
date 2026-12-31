import { useCallback, useMemo, useState } from "react";

import type { ModelBranch, ProjectState } from "../backend/BackendClient";
import { useBackendActivity } from "../backend/BackendContext";
import { keepEqual } from "../project/keepEqual";
import { useAnswerEffect, useLoad, useProject } from "../project/ProjectContext";
import { BRANCHES } from "../project/questions";

/** What a list of branches shows: nothing yet, the core's message, or the branches. */
export type LoadedBranches =
  | { readonly kind: "loading" }
  | { readonly kind: "failed"; readonly message: string }
  | { readonly kind: "loaded"; readonly branches: readonly ModelBranch[] };

/**
 * The Model Branches of the open project, loaded anew whenever the repository may have changed
 * (after a switch, a Pull, „Aktualisieren“ or a Model Commit, not after a change of a component),
 * once for all places that show them, and `set` to put the answer of a call in their place. Until
 * the core answers, those of before stay, but after a switch the new ones came with the state
 * ({@link BackendActivity.branchesOf}): every place names the new branch in the very moment the
 * model of it shows, however long the other questions to the core take (#503).
 * The caller renders only when they changed (#627).
 */
export function useBranches() {
  const load = useLoad();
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
  useAnswerEffect(["repository"], (failed) => {
    // Only the answer for the newest state counts.
    let current = true;
    void load(BRANCHES).then((result) => {
      if (current) {
        const answer: LoadedBranches =
          result.status === "ok"
            ? { kind: "loaded", branches: result.data }
            : { kind: "failed", message: result.error.message };
        setLoaded((before) => keepEqual(before, answer));
        if (result.status === "error") {
          failed();
        }
      }
    });
    return () => {
      current = false;
    };
  }, [load]);
  const set = useCallback(
    (branches: readonly ModelBranch[]) => setLoaded({ kind: "loaded", branches }),
    [],
  );
  return { loaded, set };
}
