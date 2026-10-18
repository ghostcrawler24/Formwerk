import { useCallback, useEffect } from "react";

import type { ProjectState, ProjectStorey, StoreyScene } from "../backend/BackendClient";
import { useLayoutContract } from "../layout/contract";
import { ViewportView, type ProjectPoint, type ViewportPointer } from "../viewport";
import { roundToMillimetres, useWallTool } from "./WallTool";

/** Title of the floor plan of `storey`, e.g. „Grundriss Erdgeschoss“. */
export function floorPlanTitle(storey: ProjectStorey): string {
  return `Grundriss ${storey.name}`;
}

/**
 * The floor plan of a Storey: its walls from above, as the display meshes of `scene`,
 * which comes with the project state from the backend. It is no Project Record. It holds
 * the wall tool for its Storey (see {@link useWallTool}), which hands the project's state
 * after a new wall to `onChanged` and its messages to `notify`. The status bar shows the
 * pointer in project coordinates (metres, to the millimetre). Without an active tool, a
 * click shows the ID of the wall hit in the hint text, and a click beside every wall
 * gives the hint back.
 */
export function FloorPlan({
  storey,
  scene,
  onChanged,
  notify,
}: {
  storey: ProjectStorey;
  scene: StoreyScene;
  onChanged: (state: ProjectState) => void;
  notify: (message: string) => void;
}) {
  const contract = useLayoutContract();
  const wallTool = useWallTool({ storeyId: storey.id, onChanged, notify });
  const showPicked = useCallback(
    (entityId: string | null) => contract.setStatus("hint", entityId),
    [contract],
  );
  const followPointer = (pointer: ViewportPointer) => {
    contract.setStatus("coordinates", formatCoordinates(pointer.point));
    wallTool.onPointer(pointer);
  };
  // Hint and coordinates hold only while the plan is there.
  useEffect(
    () => () => {
      contract.setStatus("hint", null);
      contract.setStatus("coordinates", null);
    },
    [contract],
  );

  return (
    <ViewportView
      label={floorPlanTitle(storey)}
      scene={scene}
      preview={wallTool.preview}
      onPick={wallTool.active ? undefined : showPicked}
      onPointer={followPointer}
    />
  );
}

/** `point` for the status bar, in metres to the millimetre, e.g. „x 1.235 m · y -0.500 m“. */
function formatCoordinates(point: ProjectPoint): string {
  const { x, y } = roundToMillimetres(point);
  return `x ${x.toFixed(3)} m · y ${y.toFixed(3)} m`;
}
