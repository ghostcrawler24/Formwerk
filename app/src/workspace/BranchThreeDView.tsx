import { useEffect, useState } from "react";

import type { AllStoreysScene } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useLayoutContract } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import { ModelViewportView, type ViewportPointerStyle } from "../viewport";
import { ReadOnlyBand } from "./BranchFloorPlan";
import { useBranchReload, useCurrentBranch, useReturnWhenDeleted } from "./BranchFollow";
import { branchThreeDTitle } from "./BranchViews";
import { requestBranchSwitch } from "./GitBranches";
import { useSelection } from "./Selection";
import { THREE_D_VIEW } from "./ThreeDView";
import { ViewHead } from "./ViewHead";
// The view fills the tab below its head, as in a view on a branch.
import "./BranchFloorPlan.css";

/**
 * The 3D view on the Model Branch `branch` (#393), only to look at: the core draws it from the
 * state of the last commit of the branch, without a checkout (`branchModelScene`), anew with
 * every `reload` and with every Model Commit. As the floor plan on a branch (see
 * `BranchFloorPlan`) it has the band „Nur lesbar: <branch>“ with the button „Zu <branch>
 * wechseln“ in its head (once switched, the 3D view of the current branch is shown), stays on
 * its branch and is dropped by the workspace once the branch is deleted, with the 3D view of
 * the current branch shown instead. A click selects like in the 3D view (Shift adds or takes
 * out), shown highlighted and in the hint text; nothing changes the project, there is no
 * settings dialog and no Edit Action. Its selection is its own.
 */
export function BranchThreeDView({
  branch,
  reload,
  pointerStyle,
}: {
  branch: string;
  reload: unknown;
  pointerStyle: ViewportPointerStyle;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const loadAgain = useBranchReload(reload);
  const isCurrent = useCurrentBranch(loadAgain) === branch;
  useReturnWhenDeleted(branch, THREE_D_VIEW);
  const [loaded, setLoaded] = useState<AllStoreysScene | null>(null);
  // Why the core gives no 3D view, e.g. a branch deleted meanwhile.
  const [refusal, setRefusal] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    void backend.branchModelScene(branch).then((result) => {
      if (!current) {
        return;
      }
      if (result.status === "ok") {
        setLoaded(result.data);
        setRefusal(null);
      } else {
        setRefusal(result.error.message);
      }
    });
    return () => {
      current = false;
    };
  }, [backend, branch, loadAgain]);
  const scene = loaded ?? EMPTY_SCENE;
  const selection = useSelection(scene);
  useShortcuts({ Escape: () => void selection.clear() });
  useEffect(() => {
    contract.setStatus("hint", selection.hint);
    return () => contract.setStatus("hint", null);
  }, [contract, selection.hint]);

  return (
    <div className="branch-floor-plan">
      <ViewHead>
        <ReadOnlyBand
          branch={branch}
          current={isCurrent}
          onSwitch={() =>
            requestBranchSwitch(branch, () => {
              if (loaded !== null) {
                contract.openTab(THREE_D_VIEW);
              }
            })
          }
        />
      </ViewHead>
      <div className="branch-floor-plan-view">
        <ModelViewportView
          label={branchThreeDTitle(branch)}
          scene={scene}
          highlighted={selection.ids}
          pointerStyle={pointerStyle}
          onPick={(entityId, { shift }) => selection.click(entityId, shift)}
        />
        {refusal === null ? null : (
          <p className="branch-floor-plan-refusal" role="alert">
            {refusal}
          </p>
        )}
      </div>
    </div>
  );
}

/** The 3D view without anything, until the core sent it. */
const EMPTY_SCENE: AllStoreysScene = { meshes: [], surfaces: [] };
