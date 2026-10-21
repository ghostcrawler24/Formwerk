import { useEffect, useState, type PointerEvent } from "react";

import type { ProjectStorey, ProjectUnits, StoreyScene } from "../backend/BackendClient";
import { useAction, useLayoutContract } from "../layout/contract";
import {
  ViewportView,
  type ProjectPoint,
  type ViewportLineWeight,
  type ViewportPointer,
} from "../viewport";
import type { ChangeHandler } from "./Changes";
import type { InputAids } from "./InputAids";
import type { SettingsTarget } from "./ObjectSettingsDialog";
import { PointerInput } from "./PointerInput";
import { useTools } from "./Tools";
import { lengthSymbol, lengthText, useUnits } from "./Units";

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
 * project coordinates, in the length unit of the project. A double click on a wall or Strg+T with a
 * selection hands the walls to `onOpenSettings` and opens the settings dialog. It draws its
 * lines in `lineWeight`; the switch „Dünne Linien“ hands the other one to
 * `onLineWeightChange`. The line weight belongs to the tab, not to the project, so the caller
 * keeps it while the tab is not shown and nothing goes to the backend. Its tools hand the
 * input aids `aids` (Eingabehilfen, e.g. the switch „Fang“, which the caller holds for every
 * tab) on unchanged to the drawing aid. The Eingabefeld
 * am Zeiger of the wall tool stands over the plan beside the pointer (see {@link PointerInput}).
 */
export function FloorPlan({
  storey,
  scene,
  cancelInputSignal,
  aids,
  handleChange,
  onOpenSettings,
  lineWeight,
  onLineWeightChange,
}: {
  storey: ProjectStorey;
  scene: StoreyScene;
  cancelInputSignal: number;
  aids: InputAids;
  handleChange: ChangeHandler;
  onOpenSettings: (target: SettingsTarget) => void;
  lineWeight: ViewportLineWeight;
  onLineWeightChange: (lineWeight: ViewportLineWeight) => void;
}) {
  const contract = useLayoutContract();
  const units = useUnits();
  const tools = useTools({
    storeyId: storey.id,
    scene,
    cancelInputSignal,
    aids,
    handleChange,
    onOpenSettings,
  });
  // After the tools, so that it stands behind them in the topbar.
  useAction({
    id: "thin-lines",
    label: "Dünne Linien",
    title: "Dünne Linien: alle Linien 1 px statt der Stiftbreite",
    pressed: lineWeight === "thin",
    run: () => onLineWeightChange(lineWeight === "thin" ? "pen" : "thin"),
  });
  const followPointer = (pointer: ViewportPointer) => {
    contract.setStatus("coordinates", formatCoordinates(pointer.point, units));
    tools.onPointer(pointer);
  };
  // Where the pointer is over the plan, in px from its top left corner, for the field there.
  const [pointerAt, setPointerAt] = useState<{ left: number; top: number } | null>(null);
  const trackPointer = (event: PointerEvent<HTMLDivElement>) => {
    const bounds = event.currentTarget.getBoundingClientRect();
    setPointerAt({ left: event.clientX - bounds.left, top: event.clientY - bounds.top });
  };
  // The coordinates hold only while the plan is there.
  useEffect(() => () => contract.setStatus("coordinates", null), [contract]);

  return (
    <div className="floor-plan" onPointerMove={trackPointer}>
      <ViewportView
        label={floorPlanTitle(storey)}
        scene={scene}
        preview={tools.preview}
        highlighted={tools.highlighted}
        lineWeight={lineWeight}
        onPick={tools.onPick}
        onDoublePick={tools.onDoublePick}
        onPointer={followPointer}
        onDrag={tools.onDrag}
      />
      {tools.pointerField !== null && <PointerInput field={tools.pointerField} at={pointerAt} />}
    </div>
  );
}

/**
 * `point` for the status bar, in the length unit of `units` with its decimals, e.g.
 * „x 1.23 m · y -0.50 m“ for (1.2346, −0.5002) in m with two decimals.
 */
function formatCoordinates({ x, y }: ProjectPoint, units: ProjectUnits): string {
  const unit = lengthSymbol(units);
  return `x ${lengthText(x, units)} ${unit} · y ${lengthText(y, units)} ${unit}`;
}
