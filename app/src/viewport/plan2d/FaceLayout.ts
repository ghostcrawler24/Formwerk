import type { PlanCoordinates } from "../PlanGeometry";
import type { BufferItem, BufferLayout, Look } from "./StoreyBuffer";

/*
 * How the faces of the floor plan lie in a buffer (ADR 0024): their triangles as they come from the
 * backend (#662), three indices each, on a vertex per corner.
 */

/** The triangles of a face. */
export interface FaceTriangles {
  /** Where its corners count from, in project coordinates. */
  readonly anchor: PlanCoordinates;
  /** Its corners as consecutive x, y, from the anchor on. */
  readonly positions: ArrayLike<number>;
  /** Three corners per triangle, the first corner of the face being {@link firstVertex}. */
  readonly indices: ArrayLike<number>;
  readonly firstVertex: number;
}

/** A face of the floor plan. */
export interface PlanFace extends BufferItem {
  readonly triangles: FaceTriangles;
}

/** The background of a cut area, a face in one colour. */
export interface PlanBackground extends PlanFace {
  look: Look;
}

/** What the layouts of all faces have in common. */
export const FACE_PLACES = {
  vertices: 1,
  placesOf: ({ triangles }: PlanFace) => triangles.positions.length / 2,
  indicesOf: ({ triangles }: PlanFace) => triangles.indices.length,
  indexAt: ({ triangles }: PlanFace, at: number) => triangles.indices[at] - triangles.firstVertex,
};

/**
 * Calls `write` for each corner of `triangles` with its index and how far it lies from `from`. The
 * anchor less `from` is taken in f64: only what is left is rounded to f32.
 */
export function forEachCorner(
  { anchor, positions }: FaceTriangles,
  from: PlanCoordinates,
  write: (corner: number, x: number, y: number) => void,
): void {
  const [x, y] = [anchor[0] - from[0], anchor[1] - from[1]];
  for (let corner = 0; corner < positions.length / 2; corner += 1) {
    write(corner, x + positions[2 * corner], y + positions[2 * corner + 1]);
  }
}

type FaceLayout<Item extends PlanFace> = BufferLayout<Item, "position">;

const write: FaceLayout<PlanFace>["write"] = ({ position }, first, { triangles }, origin) =>
  forEachCorner(triangles, origin, (corner, x, y) => position.setXYZ(first + corner, x, y, 0));

/** The backgrounds: position; colour. */
export const BACKGROUND_LAYOUT: FaceLayout<PlanBackground> = {
  ...FACE_PLACES,
  geometry: { position: 3 },
  look: ["paint"],
  write,
};

/** The areas a click hits: position alone, their colour is that of the material. */
export const PICK_LAYOUT: FaceLayout<PlanFace> = {
  ...FACE_PLACES,
  geometry: { position: 3 },
  look: [],
  write,
};
