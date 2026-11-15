/*
 * Der Kantenwinkel der Decke (#313) by the rules of the Project Kernel
 * (`crates/project-kernel/src/component/slab/edge_angle.rs`, `slab_edit.rs`); change them
 * together. Each straight piece of the outline or of a cut-out is upright or leans by its own
 * angle, `edgeAngle` in degrees at the point it starts at, from -80° to 80°, positive where the
 * top of its face reaches farther out of the slab than its bottom. „Umriss bearbeiten“ keeps the
 * angle with its piece, and after the normalisation each piece takes the angle of the piece it
 * lies along. The mock of the backend writes the rings of a slab with it.
 */

import type { OutlineOperation, OutlinePoint } from "../backend/BackendClient";
import { liesAlong, offsetEach, ringPieces, type Vertex } from "./Polygon";
import { editedRing } from "./SlabOutline";

/** The largest edge angle either way, in degrees, like `MAX_EDGE_ANGLE`. */
export const MAX_EDGE_ANGLE = 80;

/** How far a piece may lie off another and still lie along it, like `ALONG_TOLERANCE`. */
const ALONG_TOLERANCE = 1e-6;

/**
 * The points of `ring` with `operation` done to it and the edge angle of each, like
 * `edit_slab_outline`: a new point takes the angle of the edge it splits, a deleted point leaves
 * the angle of the edge before it to the joined edge, an offset piece keeps its angle and a
 * straight piece joining two is upright, „Kantenwinkel setzen“ sets it (0 removes it); `null`
 * where {@link editedRing} is.
 */
export function editedPoints(ring: readonly OutlinePoint[], operation: OutlineOperation): OutlinePoint[] | null {
  const vertices = ring.map(({ point, bulge }): Vertex => ({ point, bulge }));
  const angles = ring.map(({ edgeAngle }) => edgeAngle ?? null);
  let changed: Vertex[] | null;
  let changedAngles = angles;
  switch (operation.kind) {
    case "offsetEdge":
    case "offsetAll": {
      const distances = vertices.map((_, index) =>
        operation.kind === "offsetAll" || index === operation.edge ? operation.distance : 0,
      );
      const offset =
        operation.kind === "offsetEdge" && operation.edge >= vertices.length
          ? null
          : offsetEach(vertices, distances);
      changed = offset?.ring ?? null;
      changedAngles = offset?.origins.map((origin) => (origin === null ? null : angles[origin])) ?? [];
      break;
    }
    case "insertPoint":
      changed = editedRing(vertices, operation);
      changedAngles = [...angles.slice(0, operation.edge + 1), angles[operation.edge], ...angles.slice(operation.edge + 1)];
      break;
    case "deletePoint":
      changed = editedRing(vertices, operation);
      changedAngles = angles.filter((_, index) => index !== operation.index);
      break;
    case "setEdgeAngle":
      changed = editedRing(vertices, operation);
      changedAngles = angles.map((angle, index) =>
        index === operation.edge ? (operation.angle === 0 ? null : operation.angle) : angle,
      );
      break;
    default:
      changed = editedRing(vertices, operation);
  }
  return changed === null ? null : withAngles(changed, changedAngles);
}

/**
 * The edge angles of the pieces of `ring`, a ring about to be written, like `angles_along`: of
 * each, the angle of the first piece among those of `sources` it lies along, `null` where it
 * lies along none.
 */
export function anglesAlong(ring: readonly Vertex[], sources: readonly (readonly OutlinePoint[])[]): (number | null)[] {
  const pieces = sources.map((source) => ({ source, pieces: ringPieces(source) }));
  return ringPieces(ring).map((piece) => {
    for (const { source, pieces: others } of pieces) {
      const index = others.findIndex((other) => liesAlong(piece, other, ALONG_TOLERANCE));
      if (index >= 0) {
        return source[index].edgeAngle ?? null;
      }
    }
    return null;
  });
}

/** `ring` as points of a slab with the edge angles `angles`, none where an angle is `null`. */
export function withAngles(ring: readonly Vertex[], angles: readonly (number | null | undefined)[]): OutlinePoint[] {
  return ring.map(({ point, bulge }, index) => {
    const edgeAngle = angles[index];
    return edgeAngle === null || edgeAngle === undefined
      ? { point: [point[0], point[1]], bulge }
      : { point: [point[0], point[1]], bulge, edgeAngle };
  });
}
