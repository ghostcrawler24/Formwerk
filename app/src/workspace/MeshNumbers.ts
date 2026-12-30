import type { MeshGeometry, SceneMesh } from "../backend/BackendClient";

/** Gives the geometry of a mesh by its Mesh Key, as `MeshStore.geometry` does. */
export type GeometryOf = (meshKey: SceneMesh["meshKey"]) => MeshGeometry | undefined;

/** The decimals a coordinate is tried with, the fewest first: 1 mm to 1 µm. */
const SCALES = [1e3, 1e4, 1e5, 1e6];

/**
 * A coordinate of a mesh as the decimal number it stands for: the geometry holds numbers of 32
 * bits, whose 3.2 is 3.2000000477 otherwise, so that a point on an edge would lie beside it. One
 * that is no such decimal, e.g. of an arc, stays as it is.
 */
export function meshCoordinate(value: number): number {
  for (const scale of SCALES) {
    const decimal = Math.round(value * scale) / scale;
    if (Math.fround(decimal) === value) {
      return decimal;
    }
  }
  return value;
}
