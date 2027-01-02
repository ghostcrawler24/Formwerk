import type { PlanGeometry, PlanPolygon } from "../src/backend/MeshBytes";

// The triangles of the floor plan (#662) in the tests of the format, the mock and the store.

/** The area the triangles of `polygon` in `plan` have together; clockwise ones count against it. */
export function areaOf(
  { positions, indices }: PlanGeometry,
  { start, count }: PlanPolygon,
): number {
  let doubled = 0;
  for (let first = start; first < start + count; first += 3) {
    const [[ax, ay], [bx, by], [cx, cy]] = [0, 1, 2].map((corner) => {
      const at = 2 * indices[first + corner];
      return [positions[at], positions[at + 1]];
    });
    doubled += (bx - ax) * (cy - ay) - (cx - ax) * (by - ay);
  }
  return doubled / 2;
}
