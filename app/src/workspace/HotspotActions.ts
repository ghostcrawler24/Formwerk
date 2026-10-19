import type { ProjectPoint, ViewportHotspot } from "../viewport";

/** The hotspots of the kind `Kind`, e.g. `HotspotOf<"endpoint">`. */
export type HotspotOf<Kind extends ViewportHotspot["kind"]> = Extract<
  ViewportHotspot,
  { readonly kind: Kind }
>;

/**
 * How the action on each kind of hotspot of a selected component starts, from the click
 * `point` on the hotspot: on an end point of a wall's axis „Ecke verschieben“, on its
 * reference line between the ends a new point there („Wand teilen“), on its body
 * „Verschieben“. Like in ArchiCAD, the body moves and the end points and the reference line
 * manipulate; there is no Pet Palette, a click starts the action directly. This one table,
 * which `useTools` fills, holds the start of every kind, so that a new kind of hotspot cannot
 * lack one; a small choice of tools at the pointer (later, not in M2) would offer further
 * actions per kind here.
 */
export type HotspotActions = {
  readonly [Kind in ViewportHotspot["kind"]]: (
    point: ProjectPoint,
    hotspot: HotspotOf<Kind>,
  ) => void;
};

/** Starts the action of `actions` on `hotspot`, from the click `point`. */
export function startHotspotAction<Kind extends ViewportHotspot["kind"]>(
  actions: HotspotActions,
  point: ProjectPoint,
  hotspot: HotspotOf<Kind>,
): void {
  const start: HotspotActions[Kind] = actions[hotspot.kind];
  start(point, hotspot);
}

/**
 * The hotspot whose action a click on `hotspots` (as the viewport reports them, the most
 * specific first) starts with the selection `selection`: the first hotspot of a selected
 * component. None if the click hits no selected component, and none if it hits the body of
 * a component not selected but no selected body: the end points of a selected wall reach a
 * few pixels beyond its body, but there the body of another component, e.g. at an L corner,
 * is a click to select that one. Where the bodies of both overlap, the selected one wins.
 */
export function actedHotspot(
  hotspots: readonly ViewportHotspot[],
  selection: ReadonlySet<string>,
): ViewportHotspot | null {
  const bodies = hotspots.filter((hotspot) => hotspot.kind === "body");
  if (bodies.length > 0 && !bodies.some((body) => selection.has(body.entityId))) {
    return null;
  }
  return hotspots.find((hotspot) => selection.has(hotspot.entityId)) ?? null;
}
