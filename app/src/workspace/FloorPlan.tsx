import { useEffect, useState } from "react";

import type { ProjectStorey, StoreyScene } from "../backend/BackendClient";
import { useLayoutContract } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import { ViewportView, type ProjectPoint, type ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import { pointToMillimetres } from "./Millimetres";
import { useTools } from "./Tools";

/** Title of the floor plan of `storey`, e.g. „Grundriss Erdgeschoss“. */
export function floorPlanTitle(storey: ProjectStorey): string {
  return `Grundriss ${storey.name}`;
}

/**
 * The floor plan of a Storey: its walls from above, as the display meshes of `scene`,
 * which comes with the project state from the backend, over the Storey below in pale
 * (`sceneBelow`), which nothing can select or snap to. It is no Project Record. It holds
 * the tools for its Storey (see {@link useTools}): „Auswahl“, whose selection it shows
 * highlighted, „Wand“ and the changes on the selection, whose answers from the backend go
 * to `handleChange`. Each new value of `cancelInputSignal` (with each Rückgängig and
 * Wiederholen) drops what the tools have begun. The status bar shows the pointer in
 * project coordinates (metres, to the millimetre) and the scale of the plan („1:n“).
 */
export function FloorPlan({
  storey,
  scene,
  sceneBelow,
  cancelInputSignal,
  handleChange,
}: {
  storey: ProjectStorey;
  scene: StoreyScene;
  /** The scene of the Storey below, shown pale under `scene`; `null` for the lowest. */
  sceneBelow: StoreyScene | null;
  cancelInputSignal: number;
  handleChange: ChangeHandler;
}) {
  const contract = useLayoutContract();
  const tools = useTools({ storeyId: storey.id, scene, cancelInputSignal, handleChange });
  const followPointer = (pointer: ViewportPointer) => {
    contract.setStatus("coordinates", formatCoordinates(pointer.point));
    tools.onPointer(pointer);
  };
  const followScale = (pixelsPerMetre: number) =>
    contract.setStatus("scale", formatScale(pixelsPerMetre));
  // The coordinates and the scale hold only while the plan is there.
  useEffect(
    () => () => {
      contract.setStatus("coordinates", null);
      contract.setStatus("scale", null);
    },
    [contract],
  );
  // „Alles zeigen“: the button at the plan and Pos1.
  const [showAllSignal, setShowAllSignal] = useState(0);
  const showAll = () => setShowAllSignal((signal) => signal + 1);
  useShortcuts({ Home: showAll });

  return (
    <div className="floor-plan">
      <ViewportView
        label={floorPlanTitle(storey)}
        scene={scene}
        underlay={sceneBelow?.meshes}
        preview={tools.preview}
        highlighted={tools.highlighted}
        onPick={tools.onPick}
        onPointer={followPointer}
        onDrag={tools.onDrag}
        onScale={followScale}
        showAllSignal={showAllSignal}
      />
      <div className="floor-plan-navigation">
        <button type="button" className="btn" title="Alles zeigen (Pos1)" onClick={showAll}>
          Alles zeigen
        </button>
      </div>
    </div>
  );
}

/** CSS pixels per metre at 1:1: 96 per inch of 25.4 mm. */
const SCREEN_PIXELS_PER_METRE = 96 / 0.0254;

/** The scale of a view at `pixelsPerMetre` for the status bar, e.g. „1:76“ at 50 px per metre. */
function formatScale(pixelsPerMetre: number): string {
  return `1:${Math.round(SCREEN_PIXELS_PER_METRE / pixelsPerMetre)}`;
}

/** `point` for the status bar, in metres to the millimetre, e.g. „x 1.235 m · y -0.500 m“. */
function formatCoordinates(point: ProjectPoint): string {
  const { x, y } = pointToMillimetres(point);
  return `x ${x.toFixed(3)} m · y ${y.toFixed(3)} m`;
}
