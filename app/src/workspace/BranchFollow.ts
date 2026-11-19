import { useEffect, useMemo, useState } from "react";

import { useBackend } from "../backend/BackendContext";
import { useLayoutContract } from "../layout/contract";
import { onBranchDeleted } from "./GitBranches";
import { onModelCommitted } from "./ModelCommitDialog";

/**
 * What a view only to look at on a Model Branch loads anew with (#393): a token that changes
 * with every new `reload` (a new state of the project, which every switch, change and merge
 * brings) and with every Model Commit, which brings no new state of the project but a new
 * last commit of the branch.
 */
export function useBranchReload(reload: unknown): unknown {
  const [commits, setCommits] = useState(0);
  useEffect(() => onModelCommitted(() => setCommits((count) => count + 1)), []);
  return useMemo(() => ({ reload, commits }), [reload, commits]);
}

/**
 * The name of the current Model Branch, loaded anew with every `reload` (a new state of the
 * project, e.g. after a switch); `null` until the core answered or without one. A view on a
 * branch (#393) that is the current one shows its last commit, not the Working Changes the
 * floor plan of the current branch shows too, and has no switch to it.
 */
export function useCurrentBranch(reload: unknown): string | null {
  const backend = useBackend();
  const [current, setCurrent] = useState<string | null>(null);
  useEffect(() => {
    let mounted = true;
    void backend.branches().then((result) => {
      if (mounted) {
        setCurrent(
          result.status === "ok"
            ? (result.data.find((branch) => branch.current)?.name ?? null)
            : null,
        );
      }
    });
    return () => {
      mounted = false;
    };
  }, [backend, reload]);
  return current;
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
