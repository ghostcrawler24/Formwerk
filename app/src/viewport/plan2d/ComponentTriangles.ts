import type { PlanCoordinates } from "../PlanGeometry";
import { trianglesOf } from "../Triangulation";
import type { ViewportPlanTriangles } from "../ViewportTypes";
import type { FaceTriangles } from "./FaceLayout";

/**
 * The triangles of the faces of a component: those of its `index`-th cut polygon (`"fills"`) or
 * outline (`"outlines"`, or `"areas"` without the cut-outs in it) in the scene, whose corners are
 * `points`.
 */
export type ComponentTriangles = (
  kind: "fills" | "outlines" | "areas",
  index: number,
  points: readonly PlanCoordinates[],
) => FaceTriangles;

/**
 * The one place where the triangles of the plan come from: from the backend with `component`, or,
 * where there is none (a scene without Plan-Geometrie-Schlüssel, as in tests), cut here,
 * where nothing is known of cut-outs.
 */
export function trianglesFrom(component: ViewportPlanTriangles | undefined): ComponentTriangles {
  return (kind, index, points) => {
    const polygon = component?.[kind][index];
    if (component === undefined || polygon === undefined) {
      return {
        anchor: [0, 0],
        positions: points.flat(),
        indices: trianglesOf(points, []).flat(),
        firstVertex: 0,
      };
    }
    const { firstVertex, vertexCount, start, count } = polygon;
    return {
      anchor: component.anchor,
      positions: component.positions.subarray(2 * firstVertex, 2 * (firstVertex + vertexCount)),
      indices: component.indices.subarray(start, start + count),
      firstVertex,
    };
  };
}
