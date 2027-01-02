import { useEffect, useState } from "react";

import type { AllStoreysScene, CompareModelScene, ModelBranch } from "../backend/BackendClient";
import { useBackend, useMeshStore, useWithMeshes } from "../backend/BackendContext";
import { keysOfMeshes } from "../backend/MeshStore";
import { useLayoutContract } from "../layout/contract";
import { useAnswerEffect } from "../project/ProjectContext";
import { useShortcuts } from "../shortcuts/useShortcuts";
import {
  ModelViewportView,
  type ViewportCompareColours,
  type ViewportPointerStyle,
} from "../viewport";
import { currentOnly } from "./BranchFloorPlan";
import { useBranchReload, useReturnWhenDeleted } from "./BranchFollow";
import { branchThreeDTitle } from "./BranchViews";
import { CompareHead } from "./CompareHead";
import { useViewportComparison, type Compared, type ViewCompare } from "./CompareMode";
import { requestBranchSwitch } from "./GitBranches";
import { useBranchPartInfobox } from "./PartInfobox";
import { ReadOnlyBand } from "./ReadOnlyBand";
import { useSelection } from "./Selection";
import { THREE_D_VIEW } from "./ThreeDView";
import { ViewHead } from "./ViewHead";
import "./BranchThreeDView.css";

/**
 * The 3D view on the Model Branch `branch` (#393), only to look at: the core draws it from the
 * state of the last commit of the branch, without a checkout (`branchModelScene`), anew whenever
 * that may be another one, and shown once the mesh store has its meshes (#622). If the core refuses
 * or the meshes cannot be fetched, the next state of the project asks again. As the floor plan on a
 * branch (see `BranchFloorPlan`) it has the band „Nur lesbar: <branch>“ with the button
 * „Zu <branch> wechseln“ in its head (once switched, the 3D view of the current branch is shown),
 * stays on its branch (shown as the 3D view of the current branch while its branch is current) and
 * is dropped by the workspace once the branch is deleted, with the 3D view of the current branch
 * shown instead. A click selects like in the 3D view (Shift adds or takes out), shown highlighted
 * and in the hint text; nothing changes the project, there is no settings dialog and no Edit
 * Action. The infobox shows a promoted detail as the 3D view does, read only (#648). Its selection
 * is its own.
 *
 * Its head has the parts of the Compare Mode as the 3D view has (#394, {@link CompareHead}):
 * while `compare` is on, the model is drawn in `compareColors` by its comparison, the last commit
 * of the branch against the base the head chose (by default the last commit of the current
 * branch), with no other branch as the base than the current one; the head names both.
 */
export function BranchThreeDView({
  branch,
  branches,
  pointerStyle,
  compareColors,
  compare,
}: {
  branch: string;
  /** The Model Branches of the project, empty until the core answered. */
  branches: readonly ModelBranch[];
  pointerStyle: ViewportPointerStyle;
  /** The colours of the Compare Mode, from the working environment (#391). */
  compareColors: ViewportCompareColours;
  /** The Compare Mode of the view (#394), which the caller keeps for the tab. */
  compare: ViewCompare<CompareModelScene & Compared>;
}) {
  const backend = useBackend();
  const meshStore = useMeshStore();
  const contract = useLayoutContract();
  const loadAgain = useBranchReload();
  useReturnWhenDeleted(branch, THREE_D_VIEW);
  const [loaded, setLoaded] = useState<AllStoreysScene | null>(null);
  // Why the core gives no 3D view, e.g. a branch deleted meanwhile.
  const [refusal, setRefusal] = useState<string | null>(null);
  const failed = useAnswerEffect([], (failed) => {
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
        failed();
      }
    });
    return () => {
      current = false;
    };
  }, [backend, branch, loadAgain]);
  const scene = useWithMeshes(loaded ?? EMPTY_SCENE, meshKeysOf, EMPTY_SCENE, failed);
  const selection = useSelection(scene);
  useShortcuts({ Escape: () => void selection.clear() });
  useEffect(() => {
    contract.setStatus("hint", selection.hint);
    return () => contract.setStatus("hint", null);
  }, [contract, selection.hint]);
  useBranchPartInfobox({ branch, selection, meshes: scene.meshes });
  const viewportComparison = useViewportComparison(compare, compareColors);

  return (
    <div className="branch-three-d-view">
      <ViewHead>
        <ReadOnlyBand
          branch={branch}
          onSwitch={() =>
            requestBranchSwitch(branch, () => {
              if (loaded !== null) {
                contract.openTab(THREE_D_VIEW);
              }
            })
          }
        />
        <CompareHead compare={compare} branches={currentOnly(branches)} />
      </ViewHead>
      <div className="branch-three-d-view-body">
        <ModelViewportView
          label={branchThreeDTitle(branch)}
          scene={scene}
          geometryOf={meshStore.geometry}
          highlighted={selection.ids}
          comparison={viewportComparison}
          pointerStyle={pointerStyle}
          onPick={(entityId, { shift }) => selection.click(entityId, shift)}
        />
        {refusal === null ? null : (
          <p className="branch-three-d-view-refusal" role="alert">
            {refusal}
          </p>
        )}
      </div>
    </div>
  );
}

/** The 3D view without anything, until the core sent it. */
const EMPTY_SCENE: AllStoreysScene = { meshes: [], surfaces: [] };

/** The Mesh Keys of `scene`. */
function meshKeysOf(scene: AllStoreysScene): ReadonlySet<string> {
  return keysOfMeshes(scene.meshes);
}
