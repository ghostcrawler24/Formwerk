import { useEffect } from "react";

import type { ProjectState, ProjectStorey, StoreyScene } from "../backend/BackendClient";
import { useLayoutContract } from "../layout/contract";
import { ViewportView, type ProjectPoint, type ViewportPointer } from "../viewport";
import { useTools } from "./Tools";
import { roundToMillimetres } from "./WallTool";

/** Title of the floor plan of `storey`, e.g. „Grundriss Erdgeschoss“. */
export function floorPlanTitle(storey: ProjectStorey): string {
  return `Grundriss ${storey.name}`;
}

/**
 * The floor plan of a Storey: its walls from above, as the display meshes of `scene`,
 * which comes with the project state from the backend. It is no Project Record. It holds
 * the tools for its Storey (see {@link useTools}): „Auswahl“, whose selection it shows
 * highlighted, and „Wand“, which hands the project's state after a new wall to
 * `onChanged` and its messages to `notify`. A change of `historySteps`, the count of
 * Rückgängig and Wiederholen, drops what the tools have begun. The status bar shows the
 * pointer in project coordinates (metres, to the millimetre).
 */
export function FloorPlan({
  storey,
  scene,
  historySteps,
  onChanged,
  notify,
}: {
  storey: ProjectStorey;
  scene: StoreyScene;
  historySteps: number;
  onChanged: (state: ProjectState) => void;
  notify: (message: string) => void;
}) {
  const contract = useLayoutContract();
  const tools = useTools({ storeyId: storey.id, scene, historySteps, onChanged, notify });
  const followPointer = (pointer: ViewportPointer) => {
    contract.setStatus("coordinates", formatCoordinates(pointer.point));
    tools.onPointer(pointer);
  };
  // The coordinates hold only while the plan is there.
  useEffect(() => () => contract.setStatus("coordinates", null), [contract]);

  return (
    <ViewportView
      label={floorPlanTitle(storey)}
      scene={scene}
      preview={tools.preview}
      highlighted={tools.highlighted}
      onPick={tools.onPick}
      onPointer={followPointer}
      onDrag={tools.onDrag}
    />
  );
}

/** `point` for the status bar, in metres to the millimetre, e.g. „x 1.235 m · y -0.500 m“. */
function formatCoordinates(point: ProjectPoint): string {
  const { x, y } = roundToMillimetres(point);
  return `x ${x.toFixed(3)} m · y ${y.toFixed(3)} m`;
}
