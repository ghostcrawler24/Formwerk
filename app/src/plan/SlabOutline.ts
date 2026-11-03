/*
 * „Umriss bearbeiten“ (#309) on one ring of a slab, the outline or a cut-out, by the same rules
 * as the Project Kernel (`crates/project-kernel/src/slab_edit.rs`): insert a point into an
 * edge, move a point, delete a point. The mock of the backend does the change with it, and the
 * Edit Actions of the Pet Palette show its result as their preview. Points and edges are
 * counted from 0 in the order of the ring; edge `i` runs from point `i` to the next one.
 */

import type { OutlineOperation } from "../backend/BackendClient";
import type { Vertex } from "./Polygon";

type Corner = readonly [number, number];

/**
 * `ring` with `operation` done to it, like the kernel; `null` if the ring lacks the point or
 * edge. A point inserted into a straight edge makes two straight ones, one into an arc two arcs
 * of the circle through its ends and the point; a moved point keeps the bulges of its edges;
 * a deleted point joins its edges into one whose arc spans both central angles. Whether
 * enough points stay and the ring is sound the caller checks.
 */
export function editedRing(ring: readonly Vertex[], operation: OutlineOperation): Vertex[] | null {
  switch (operation.kind) {
    case "insertPoint":
      return insertPoint(ring, operation.edge, operation.point);
    case "movePoint": {
      const { index, to } = operation;
      if (index >= ring.length) {
        return null;
      }
      return ring.map((vertex, at) => (at === index ? { point: to, bulge: vertex.bulge } : vertex));
    }
    case "deletePoint":
      return operation.index < ring.length ? deletePoint(ring, operation.index) : null;
    case "addPolygon":
    case "subtractPolygon":
      // Not a change of the ring alone: it also closes or opens cut-outs (`EditSlabPolygon.ts`).
      return null;
  }
}

function insertPoint(ring: readonly Vertex[], edge: number, point: Corner): Vertex[] | null {
  const from = ring[edge];
  if (from === undefined) {
    return null;
  }
  const to = ring[(edge + 1) % ring.length];
  // The arc through both ends and the point: the bulge of each part is the tangent of half the
  // inscribed angle at the other end (a quarter of its central angle).
  const [before, after] =
    from.bulge === 0
      ? [0, 0]
      : [
          roundBulge(Math.tan(angleBetween(sub(from.point, to.point), sub(point, to.point)) / 2)),
          roundBulge(Math.tan(angleBetween(sub(point, from.point), sub(to.point, from.point)) / 2)),
        ];
  return [
    ...ring.slice(0, edge),
    { point: from.point, bulge: before },
    { point, bulge: after },
    ...ring.slice(edge + 1),
  ];
}

function deletePoint(ring: readonly Vertex[], index: number): Vertex[] {
  const removed = ring[index];
  const changed = ring.filter((_, at) => at !== index);
  const before = (index + changed.length - 1) % changed.length;
  const joined = Math.atan(changed[before].bulge) + Math.atan(removed.bulge);
  changed[before] = {
    point: changed[before].point,
    bulge: joined === 0 ? 0 : roundBulge(Math.tan(joined)),
  };
  return changed;
}

const sub = (a: Corner, b: Corner): Corner => [a[0] - b[0], a[1] - b[1]];

/** The angle from `a` to `b`, counter-clockwise positive, in (−π, π]. */
function angleBetween(a: Corner, b: Corner): number {
  return Math.atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1]);
}

/** `bulge` rounded to 12 places, like the kernel and `bulgeOfArcAngle`. */
function roundBulge(bulge: number): number {
  return Math.round(bulge * 1e12) / 1e12 + 0;
}
