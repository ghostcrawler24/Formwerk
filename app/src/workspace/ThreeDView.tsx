import { useEffect, type ReactNode } from "react";

import type { AllStoreysScene } from "../backend/BackendClient";
import { useAction, useLayoutContract } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import { ModelViewportView } from "../viewport";
import { useSelection } from "./Selection";

/** The id of the tab 3D in the layout contract. */
export const THREE_D_VIEW = "3d";

/** Title of the tab 3D. */
export const THREE_D_TITLE = "3D";

/**
 * The tab 3D: the walls of all Storeys perspectively, simply shaded, as the backend sends
 * them in `scene`. A click selects like the tool „Auswahl“ in the floor plan (Shift adds or
 * takes out), shown highlighted and in the hint text; selecting calls no backend. Editing
 * (moving and the like) happens only in the floor plan, so it offers no tool. Tab switches
 * to the floor plan shown last, the tab with the id `lastFloorPlan()`.
 */
export function ThreeDView({
  scene,
  lastFloorPlan,
}: {
  scene: AllStoreysScene;
  lastFloorPlan: () => string | null;
}) {
  const contract = useLayoutContract();
  const selection = useSelection(scene);
  useShortcuts({
    Tab: () => {
      const floorPlan = lastFloorPlan();
      if (floorPlan !== null) {
        contract.openTab(floorPlan);
      }
    },
    Escape: () => selection.clear(),
  });
  useEffect(() => {
    contract.setStatus("hint", selection.hint);
    return () => contract.setStatus("hint", null);
  }, [contract, selection.hint]);

  return (
    <ModelViewportView
      label={THREE_D_TITLE}
      scene={scene}
      highlighted={selection.ids}
      onPick={(entityId, { shift }) => selection.click(entityId, shift)}
    />
  );
}

/**
 * A floor plan as a tab: while it is shown, it is the floor plan shown last (`onShown`
 * gets its tab's `id`), and Tab switches to 3D.
 */
export function FloorPlanTab({
  id,
  onShown,
  children,
}: {
  id: string;
  onShown: (id: string) => void;
  children: ReactNode;
}) {
  const contract = useLayoutContract();
  useEffect(() => onShown(id), [id, onShown]);
  useShortcuts({ Tab: () => contract.openTab(THREE_D_VIEW) });
  return children;
}

/**
 * Offers the action „3D“ while the calling component is mounted: it opens the tab 3D. It
 * belongs to the project, not to a tab.
 */
export function useThreeDAction(): void {
  const contract = useLayoutContract();
  useAction({
    id: "3d",
    label: THREE_D_TITLE,
    title: "3D (Tab)",
    run: () => contract.openTab(THREE_D_VIEW),
  });
}
