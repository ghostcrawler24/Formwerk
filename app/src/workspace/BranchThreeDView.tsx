import { useEffect, useMemo, useState } from "react";

import type { AllStoreysScene, CompareModelScene, ModelBranch } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useLayoutContract } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import {
  ModelViewportView,
  type ViewportCompareColours,
  type ViewportPointerStyle,
} from "../viewport";
import { ReadOnlyBand } from "./BranchFloorPlan";
import { currentBranch, useBranchReload, useReturnWhenDeleted } from "./BranchFollow";
import { branchThreeDTitle } from "./BranchViews";
import { CHANGES_PANEL } from "./ChangesPanel";
import { CompareChoice } from "./CompareChoice";
import { compareCaption, type Compared, type CompareSettings } from "./CompareMode";
import { CompareSwitch } from "./CompareSwitch";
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
 *
 * Its head has the switch *Vergleich* as the 3D view has (#394): while `comparing`, the model is
 * drawn in `compareColors` by `comparison`, the last commit of the branch against the base of
 * `compareSettings` (by default the last commit of the current branch); the head names both and
 * chooses the base and „Geändert violett“.
 */
export function BranchThreeDView({
  branch,
  branches,
  reload,
  pointerStyle,
  compareColors,
  comparing,
  comparison,
  onCompareChange,
  compareSettings,
  onCompareSettingsChange,
}: {
  branch: string;
  /** The Model Branches of the project, empty until the core answered. */
  branches: readonly ModelBranch[];
  reload: unknown;
  pointerStyle: ViewportPointerStyle;
  /** The colours of the Compare Mode, from the working environment (#391). */
  compareColors: ViewportCompareColours;
  /** Whether the view is in the Compare Mode (#394), which the caller keeps for the tab. */
  comparing: boolean;
  /** The comparison of the view while `comparing`; `null` until the core answers. */
  comparison: (CompareModelScene & Compared) | null;
  onCompareChange: (comparing: boolean) => void;
  compareSettings: CompareSettings;
  onCompareSettingsChange: (settings: CompareSettings) => void;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const loadAgain = useBranchReload(reload);
  const isCurrent = currentBranch(branches) === branch;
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
  const viewportComparison = useMemo(
    () =>
      comparing && comparison !== null
        ? {
            colours: compareColors,
            changedAsOverlay: compareSettings.changedAsOverlay,
            marks: comparison.marks,
            baseMeshes: comparison.baseMeshes,
          }
        : null,
    [comparing, comparison, compareColors, compareSettings.changedAsOverlay],
  );
  // Switched on, the panel „Änderungen“ comes into sight, once its registration is there.
  const [switchedOn, setSwitchedOn] = useState(false);
  useEffect(() => {
    if (switchedOn && comparing) {
      setSwitchedOn(false);
      contract.showPanel(CHANGES_PANEL);
    }
  }, [switchedOn, comparing, contract]);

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
        <CompareSwitch
          on={comparing}
          caption={comparing ? compareCaption(comparison) : null}
          onToggle={() => {
            setSwitchedOn(!comparing);
            onCompareChange(!comparing);
          }}
        >
          <CompareChoice
            settings={compareSettings}
            onChange={onCompareSettingsChange}
            reload={comparison}
          />
        </CompareSwitch>
      </ViewHead>
      <div className="branch-floor-plan-view">
        <ModelViewportView
          label={branchThreeDTitle(branch)}
          scene={scene}
          highlighted={selection.ids}
          comparison={viewportComparison}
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
