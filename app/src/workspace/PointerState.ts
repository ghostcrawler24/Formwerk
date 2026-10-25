import { useEffect, useMemo, useState, type PointerEvent } from "react";

import type { ProjectUnits } from "../backend/BackendClient";
import { useLayoutContract } from "../layout/contract";
import type {
  PreviewShape,
  ProjectPoint,
  ViewportPointer,
  ViewportPointerStyle,
  ViewportPointerTool,
} from "../viewport";
import { fromUserOrigin, type InputAids } from "./InputAids";
import { lengthSymbol, lengthText, useUnits } from "./Units";

/** A place over the plan, in px from its top left corner. */
export interface PlanPixel {
  readonly left: number;
  readonly top: number;
}

/** The pointer of a floor plan, as {@link usePointerState} keeps it. */
export interface PointerState {
  /** The pointer the viewport draws: crosshair or arrow, as the working environment says. */
  readonly style: ViewportPointerStyle;
  /** The point the crosshair sits on: the one the tool snapped to, which its snap marker names. */
  readonly snap: ProjectPoint | null;
  /** The Pipette or Spritze the pointer shows (#199); `null` for none. */
  readonly tool: ViewportPointerTool | null;
  /** Where the pointer is over the plan, for the Eingabefeld am Zeiger; `null` before a move. */
  readonly at: PlanPixel | null;
  /** Takes a move of the pointer over the element of the plan. */
  readonly onPlanMove: (event: PointerEvent<HTMLElement>) => void;
  /** Takes the pointer of the viewport, in project coordinates. */
  readonly follow: (pointer: ViewportPointer) => void;
}

/**
 * The pointer of a floor plan, apart from the tools (#197): what the viewport draws as its
 * pointer (the style of the working environment of `aids`, the crosshair on the snap point
 * of `preview`, and `tool`, the Pipette or Spritze of the tools), where it is over the plan,
 * and its coordinates in the status bar, from the user origin of `aids` (Benutzerursprung, the
 * project zero point without one) in the length unit of the project: anew with every move and
 * at once when the user origin changes. They hold only while the calling component is
 * mounted.
 */
export function usePointerState({
  aids,
  preview,
  tool,
}: {
  aids: InputAids;
  preview: readonly PreviewShape[];
  tool: ViewportPointerTool | null;
}): PointerState {
  const contract = useLayoutContract();
  const units = useUnits();
  // The last pointer over the plan, in project coordinates.
  const [lastPoint, setLastPoint] = useState<ProjectPoint | null>(null);
  const { userOrigin } = aids;
  useEffect(() => {
    if (lastPoint !== null) {
      contract.setStatus(
        "coordinates",
        formatCoordinates(fromUserOrigin(lastPoint, userOrigin), units),
      );
    }
  }, [contract, lastPoint, userOrigin, units]);
  useEffect(() => () => contract.setStatus("coordinates", null), [contract]);
  const [at, setAt] = useState<PlanPixel | null>(null);
  // The crosshair sits on the point the tool snapped to, which its snap marker names (#198).
  const snap = useMemo(
    () => preview.find((shape) => shape.kind === "snapMarker")?.point ?? null,
    [preview],
  );
  return {
    style: aids.environment.pointer.style,
    snap,
    tool,
    at,
    onPlanMove: (event) => {
      const bounds = event.currentTarget.getBoundingClientRect();
      setAt({ left: event.clientX - bounds.left, top: event.clientY - bounds.top });
    },
    follow: (pointer) => setLastPoint(pointer.point),
  };
}

/**
 * `point` for the status bar, in the length unit of `units` with its decimals, e.g.
 * „x 1.23 m · y -0.50 m“ for (1.2346, −0.5002) in m with two decimals.
 */
function formatCoordinates({ x, y }: ProjectPoint, units: ProjectUnits): string {
  const unit = lengthSymbol(units);
  return `x ${lengthText(x, units)} ${unit} · y ${lengthText(y, units)} ${unit}`;
}
