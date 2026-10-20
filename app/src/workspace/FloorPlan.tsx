import { useEffect } from "react";

import type { ProjectStorey, StoreyScene } from "../backend/BackendClient";
import { useLayoutContract } from "../layout/contract";
import { ViewportView, type ProjectPoint, type ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import { pointToMillimetres } from "./Millimetres";
import type { SettingsTarget } from "./ObjectSettingsDialog";
import { useTools } from "./Tools";

/** Title of the floor plan of `storey`, e.g. „Grundriss Erdgeschoss“. */
export function floorPlanTitle(storey: ProjectStorey): string {
  return `Grundriss ${storey.name}`;
}

/**
 * The floor plan of a Storey: its walls from above, as the display meshes of `scene`,
 * which comes with the project state from the backend. It is no Project Record. It holds
 * the tools for its Storey (see {@link useTools}): „Auswahl“, whose selection it shows
 * highlighted, „Wand“ and the changes on the selection, whose answers from the backend go
 * to `handleChange`. Each new value of `cancelInputSignal` (with each Rückgängig and
 * Wiederholen) drops what the tools have begun. The status bar shows the pointer in
 * project coordinates (metres, to the millimetre). A double click on a wall or Strg+T with a
 * selection hands the walls to `onOpenSettings` and opens the settings dialog.
 */
export function FloorPlan({
  storey,
  scene,
  cancelInputSignal,
  handleChange,
  onOpenSettings,
}: {
  storey: ProjectStorey;
  scene: StoreyScene;
  cancelInputSignal: number;
  handleChange: ChangeHandler;
  onOpenSettings: (target: SettingsTarget) => void;
}) {
  const contract = useLayoutContract();
  const tools = useTools({
    storeyId: storey.id,
    scene,
    cancelInputSignal,
    handleChange,
    onOpenSettings,
  });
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
      onDoublePick={tools.onDoublePick}
      onPointer={followPointer}
      onDrag={tools.onDrag}
    />
  );
}

/** `point` for the status bar, in metres to the millimetre, e.g. „x 1.235 m · y -0.500 m“. */
function formatCoordinates(point: ProjectPoint): string {
  const { x, y } = pointToMillimetres(point);
  return `x ${x.toFixed(3)} m · y ${y.toFixed(3)} m`;
}
