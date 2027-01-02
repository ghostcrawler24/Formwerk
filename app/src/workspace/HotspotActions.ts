import type { ViewportHotspot } from "../viewport";
import type { DetailComponents } from "./ComponentListSource";
import { hostOfSelectedDetail } from "./SelectedDetails";

/** The hotspots of the kind `Kind`, e.g. `HotspotOf<"endpoint">`. */
export type HotspotOf<Kind extends HotspotKind> = Extract<
  ViewportHotspot,
  { readonly kind: Kind }
>;

/**
 * A kind of hotspot of a selected component: an end point of a wall's axis (`endpoint`), its
 * reference line between the ends (`referenceLine`) or its body (`body`); a point of a ring of
 * a slab (`vertex`) or an edge of it (`edge`, #309), the shaft of a slope arrow of a slab
 * (`slopeArrow`, #314); a point of the Walking Line of a stair (`walkingLinePoint`), the line
 * between its points (`walkingLine`) or an edge of its runs and landings (`stairEdge`, #610).
 * Like in ArchiCAD, the body moves and the end points, the reference line and the arrow
 * manipulate; which Edit Actions start on each, and which first, says the list of the Edit
 * Actions (see `EditActions.ts`).
 */
export type HotspotKind = ViewportHotspot["kind"];

/**
 * The hotspot whose action a click on `hotspots` (as the viewport reports them, the most
 * specific first) starts with the selection `selection`: the first hotspot of a selected
 * component. None if the click hits no selected component, and none if it hits the body of
 * a component not selected but no selected body: the end points of a selected wall reach a
 * few pixels beyond its body, but there the body of another component, e.g. at an L corner,
 * is a click to select that one. Where the bodies of both overlap, the selected one wins.
 *
 * With one promoted detail of `details` selected (#647), a click on its window or door hits the
 * body of the detail: the plan draws the opening as a whole.
 */
export function actedHotspot(
  hotspots: readonly ViewportHotspot[],
  selection: ReadonlySet<string>,
  details?: DetailComponents,
): ViewportHotspot | null {
  const bodies = hotspots.filter((hotspot) => hotspot.kind === "body");
  const [detailId] = selection;
  const host = hostOfSelectedDetail(selection, details);
  if (detailId !== undefined && host !== null && bodies[0]?.entityId === host) {
    return { kind: "body", entityId: detailId };
  }
  if (bodies.length > 0 && !bodies.some((body) => selection.has(body.entityId))) {
    return null;
  }
  return hotspots.find((hotspot) => selection.has(hotspot.entityId)) ?? null;
}
