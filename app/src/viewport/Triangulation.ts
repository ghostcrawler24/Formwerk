import { ShapeUtils, Vector2 } from "three";

/**
 * The triangles of the face inside `outline` and outside `holes`, whose corners count on from
 * the outline to the holes: three of them per triangle, in the orientation of the outline.
 */
export function trianglesOf(
  outline: readonly (readonly [number, number])[],
  holes: readonly (readonly (readonly [number, number])[])[],
): number[][] {
  const [contour, ...inner] = [outline, ...holes].map((ring) =>
    ring.map(([x, y]) => new Vector2(x, y)),
  );
  return ShapeUtils.triangulateShape(contour, inner);
}
