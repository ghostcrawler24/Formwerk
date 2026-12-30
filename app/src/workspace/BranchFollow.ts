import { useEffect, useState } from "react";

import type { ModelBranch } from "../backend/BackendClient";
import { useLayoutContract } from "../layout/contract";
import { useProjectStore, useRevision } from "../project/ProjectContext";
import { useBranches } from "./Branches";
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
 * While the calling component is mounted, all that shows the branches or their last commits asks
 * for them anew after every Model Commit, which brings no new state. For the workspace, once.
 */
export function useFollowModelCommits(): void {
  const { outdate } = useProjectStore();
  useEffect(() => onModelCommitted(() => outdate(["repository"])), [outdate]);
}

/**
 * What a view only to look at on a Model Branch loads anew with (#393): a token that changes
 * whenever a branch may have another last commit, with every switch, Pull, merge and
 * „Aktualisieren“ and with every Model Commit (see {@link useFollowModelCommits}).
 */
export function useBranchReload(): unknown {
  return useRevision("repository");
}

/**
 * The Model Branches of the open project (see {@link useBranches}); empty until the core answered.
 * The one query of the workspace for its views: which branch is the current one (see
 * {@link currentBranch}), which a view can overlay and which a comparison can take as its base.
 */
export function useModelBranches(): readonly ModelBranch[] {
  const { loaded } = useBranches();
  return loaded.kind === "loaded" ? loaded.branches : NO_BRANCHES;
}

/** The same empty list every render, until the core answered. */
const NO_BRANCHES: readonly ModelBranch[] = [];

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
