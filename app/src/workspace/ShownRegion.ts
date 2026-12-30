import { useEffect } from "react";

import type { ViewRegion } from "../backend/BackendClient";
import { roundCoordinate } from "../plan/WallPlan";
import type { ViewportRegion } from "../viewport";

/** `region` of a Saved View as the viewport shows it. */
export function viewportRegion({ center: [x, y], width }: ViewRegion): ViewportRegion {
  return { centre: { x, y }, width };
}

/**
 * The part of the project the floor plan shown shows now, for „Ausschnitt übernehmen“ and „Saved
 * View anlegen…“ (#584): one per workspace. It is read at the click, so that zooming and moving
 * the plan tell nobody.
 */
export class ShownRegion {
  #read: (() => ViewportRegion | null) | null = null;

  /** The region shown, to 1e-9 m like every coordinate; `null` without a floor plan to edit. */
  readonly current = (): ViewRegion | null => {
    const region = this.#read?.() ?? null;
    return region === null
      ? null
      : {
          center: [roundCoordinate(region.centre.x), roundCoordinate(region.centre.y)],
          width: roundCoordinate(region.width),
        };
  };

  /** Asks `read` until the function returned takes it back. */
  offer(read: () => ViewportRegion | null): () => void {
    this.#read = read;
    return () => {
      if (this.#read === read) {
        this.#read = null;
      }
    };
  }
}

/** Offers what `read`, the same function on every render, gives while the plan is mounted. */
export function useShownRegion(shownRegion: ShownRegion, read: () => ViewportRegion | null): void {
  useEffect(() => shownRegion.offer(read), [shownRegion, read]);
}
