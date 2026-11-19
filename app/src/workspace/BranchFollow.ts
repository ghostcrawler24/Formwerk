import { useEffect, useMemo, useState } from "react";

import type { ModelBranch } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useLayoutContract } from "../layout/contract";
import { onBranchDeleted } from "./GitBranches";
import { onModelCommitted } from "./ModelCommitDialog";

/**
 * Counts the Model Commits made while the calling component is mounted: they bring no new state
 * of the project, but a new last commit of the branch, so what shows a commit loads anew.
 */
export function useModelCommits(): number {
  const [commits, setCommits] = useState(0);
  useEffect(() => onModelCommitted(() => setCommits((count) => count + 1)), []);
  return commits;
}

/**
 * What a view only to look at on a Model Branch loads anew with (#393): a token that changes
 * with every new `reload` (a new state of the project, which every switch, change and merge
 * brings) and with every Model Commit (see {@link useModelCommits}).
 */
export function useBranchReload(reload: unknown): unknown {
  const commits = useModelCommits();
  return useMemo(() => ({ reload, commits }), [reload, commits]);
}

/**
 * The Model Branches of the open project, loaded anew with every `reload` (see
 * {@link useBranchReload}); empty until the core answered. The one query of the workspace for
 * its views: which branch is the current one (see {@link currentBranch}), which a view can
 * overlay and which a comparison can take as its base.
 */
export function useModelBranches(reload: unknown): readonly ModelBranch[] {
  const backend = useBackend();
  const [branches, setBranches] = useState<readonly ModelBranch[]>([]);
  useEffect(() => {
    let mounted = true;
    void backend.branches().then((result) => {
      if (mounted) {
        setBranches(result.status === "ok" ? result.data : []);
      }
    });
    return () => {
      mounted = false;
    };
  }, [backend, reload]);
  return branches;
}

/** The name of the current one of `branches`; `null` without one. */
export function currentBranch(branches: readonly ModelBranch[]): string | null {
  return branches.find((branch) => branch.current)?.name ?? null;
}

/**
 * While the calling view on `branch` is shown: once the branch is deleted, the tab `tabId` is
 * opened, the view of the same kind on the current branch (#393). The workspace drops the view.
 */
export function useReturnWhenDeleted(branch: string, tabId: string): void {
  const contract = useLayoutContract();
  useEffect(
    () =>
      onBranchDeleted((name) => {
        if (name === branch) {
          contract.openTab(tabId);
        }
      }),
    [contract, branch, tabId],
  );
}
