import type { SceneSlab } from "../backend/BackendClient";
import { enclosesPoint, holds } from "./Polygon";
import { placed, slopeAreas } from "./SlopeAreas";
import { roundCoordinate } from "./WallPlan";

/**
 * The height of the top of `slab` at `point` in plan, where its outline holds the point and no
 * cut-out encloses it; else `null`: its top, lower or higher by the slope of the slope area the
 * point lies in, like the kernel's `slab_top_at`.
 */
export function slabTopAt(slab: SceneSlab, point: [number, number]): number | null {
  if (
    !holds(slab.outline, point) ||
    (slab.cutouts ?? []).some((cutout) => enclosesPoint(cutout, point))
  ) {
    return null;
  }
  const slopes = slab.slopes ?? [];
  if (slopes.length === 0) {
    return slab.top;
  }
  const areas = slopeAreas(slab.outline, slab.slopeDividers ?? []);
  const places = placed(areas, slopes);
  const slope = slopes.find((_, index) => {
    const place = places[index];
    return place.kind === "area" && holds(areas[place.area], point);
  });
  if (slope === undefined) {
    return slab.top;
  }
  const along =
    (point[0] - slope.start[0]) * slope.direction[0] +
    (point[1] - slope.start[1]) * slope.direction[1];
  return roundCoordinate(slab.top - slope.slope * along);
}
