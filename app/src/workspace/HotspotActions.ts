import type { ViewportHotspot } from "../viewport";

/** An action on a selected component that a click on one of its hotspots starts. */
export type HotspotActionId = "move" | "corner" | "split";

/** An action on a hotspot, with its name, e.g. „Verschieben“. */
export interface HotspotAction {
  readonly id: HotspotActionId;
  readonly label: string;
}

/**
 * The actions on each kind of hotspot of a selected component, the one a click starts first:
 * on an end point of a wall's axis „Ecke verschieben“, on its reference line between the ends
 * a new point there („Wand teilen“), on its body „Verschieben“. Like in ArchiCAD, the body
 * moves and the end points and the reference line manipulate; there is no Pet Palette, a click
 * starts the first action directly. The list stays in this one place, so that a small choice
 * of tools at the pointer (later, not in M2) can offer the others. A new action gets its
 * entry here and its start in the tools (see `useTools`).
 */
export const HOTSPOT_ACTIONS: {
  readonly [Kind in ViewportHotspot["kind"]]: readonly HotspotAction[];
} = {
  endpoint: [{ id: "corner", label: "Ecke verschieben" }],
  referenceLine: [{ id: "split", label: "Neuer Punkt" }],
  body: [{ id: "move", label: "Verschieben" }],
};

/** An action on the hotspot it belongs to. */
export interface HotspotEntry extends HotspotAction {
  readonly hotspot: ViewportHotspot;
}

/**
 * The action a click on `hotspots` (as the viewport reports them, the most specific first)
 * starts with the selection `selection`: the first action of the first hotspot of a selected
 * component that has one. None if the click hits no selected component, and none if it hits
 * the body of a component not selected but no selected body: the end points of a selected
 * wall reach a few pixels beyond its body, but there the body of another component, e.g. at
 * an L corner, is a click to select that one. Where the bodies of both overlap, the selected
 * one wins.
 */
export function hotspotAction(
  hotspots: readonly ViewportHotspot[],
  selection: ReadonlySet<string>,
): HotspotEntry | null {
  const bodies = hotspots.filter((hotspot) => hotspot.kind === "body");
  if (bodies.length > 0 && !bodies.some((body) => selection.has(body.entityId))) {
    return null;
  }
  for (const hotspot of hotspots) {
    const [action] = selection.has(hotspot.entityId) ? HOTSPOT_ACTIONS[hotspot.kind] : [];
    if (action !== undefined) {
      return { ...action, hotspot };
    }
  }
  return null;
}
