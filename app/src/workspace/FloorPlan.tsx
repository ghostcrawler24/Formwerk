import { useCallback, useEffect } from "react";

import type { ProjectStorey, StoreyScene } from "../backend/BackendClient";
import { useLayout } from "../layout/contract";
import { ViewportView } from "../viewport";

/** Title of the floor plan of `storey`, e.g. „Grundriss Erdgeschoss“. */
export function floorPlanTitle(storey: ProjectStorey): string {
  return `Grundriss ${storey.name}`;
}

/**
 * The floor plan of a Storey: its walls from above, as the display meshes of `scene`,
 * which comes with the project state from the backend. It is no Project Record. Without
 * an active tool, a click shows the ID of the wall hit in the hint text of the status
 * bar, and a click beside every wall gives the hint back.
 */
export function FloorPlan({ storey, scene }: { storey: ProjectStorey; scene: StoreyScene }) {
  const layout = useLayout();
  const showPicked = useCallback(
    (entityId: string | null) => layout.setStatus("hint", entityId),
    [layout],
  );
  // The hint holds only while the plan is there.
  useEffect(() => () => layout.setStatus("hint", null), [layout]);

  return <ViewportView label={floorPlanTitle(storey)} scene={scene} onPick={showPicked} />;
}
