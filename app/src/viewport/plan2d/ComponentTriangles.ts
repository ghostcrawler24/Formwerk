import type { PlanCoordinates } from "../PlanGeometry";
import { trianglesOf } from "../Triangulation";
import type { ViewportOptions } from "../ViewportTypes";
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
 * The one place where the triangles of the plan come from: from the backend, which `planGeometryOf`
 * gives under `geometryKey`, the Plan-Geometrie-Schlüssel of the component. Where it has none (never
 * in a scene of the core, only in tests), they are cut here, where nothing is known of cut-outs. Ones
 * missing under a key are an error: cut here, a slab would be filled over its cut-outs unnoticed.
 */
export function trianglesFrom(
  geometryKey: string | null,
  planGeometryOf: NonNullable<ViewportOptions["planGeometryOf"]>,
): ComponentTriangles {
  return (kind, index, points) => {
    if (geometryKey === null) {
      return {
        anchor: [0, 0],
        positions: points.flat(),
        indices: trianglesOf(points, []).flat(),
        firstVertex: 0,
      };
    }
    const component = planGeometryOf(geometryKey);
    const polygon = component?.[kind][index];
    if (component === undefined || polygon === undefined) {
      throw new Error(`Zum Plan-Geometrie-Schlüssel „${geometryKey}“ fehlen Dreiecke.`);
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
