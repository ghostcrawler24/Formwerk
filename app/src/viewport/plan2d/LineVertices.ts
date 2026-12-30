import {
  BufferAttribute,
  BufferGeometry,
  Color,
  DynamicDrawUsage,
} from "three";

import type { PlanCoordinates, PlanSegment } from "../PlanGeometry";

/*
 * How the lines of the floor plan lie in a buffer (ADR 0024): each straight piece is four
 * vertices on its two ends, which the shader moves outwards by half the width. The geometry of a
 * piece never depends on the pen, the paper scale or the zoom; its look, the other attributes,
 * never on where it lies.
 */

/** The vertices of a piece, and the indices of its two triangles. */
export const VERTICES = 4;
export const INDICES = 6;
/** The two triangles of a piece by its vertices. */
export const TRIANGLES = [0, 1, 2, 0, 2, 3] as const;

/** The end (−1 start, 1 end) and the side (−1 right, 1 left) of the vertices of a piece. */
const CORNERS = [
  [-1, -1],
  [1, -1],
  [1, 1],
  [-1, 1],
] as const;

/** How a line is drawn. */
export interface LineLook {
  /** A CSS colour. */
  readonly color: string;
  /** 0 to 1. */
  readonly opacity: number;
  /** The width of its pen, in millimetres on paper. */
  readonly penWidth: number;
  /** Its row in the {@link LineTypeTable}, or `SOLID`. */
  readonly lineType: number;
}

/** A polyline: its straight pieces end to end. */
export type Pieces = readonly PlanSegment[];

/** The attributes of the geometry: position; direction, end and side; run length. */
type GeometryName = "position" | "direction" | "run";
/** Those of the look: colour and opacity; width of the pen and row of the Line Type. */
type LookName = "paint" | "pen";

export type LineAttributes = Readonly<Record<GeometryName | LookName, BufferAttribute>>;

const GEOMETRY_NAMES: readonly GeometryName[] = ["position", "direction", "run"];
const LOOK_NAMES: readonly LookName[] = ["paint", "pen"];

/** The pieces of `pieces` that are drawn: those with a length. */
export const drawnPieces = (pieces: Pieces): number =>
  pieces.reduce((count, piece) => count + (lengthOf(piece) > 0 ? 1 : 0), 0);

/** Attributes with room for `capacity` pieces. */
export function lineAttributes(capacity: number): LineAttributes {
  const vertices = capacity * VERTICES;
  const attributes = {
    position: new BufferAttribute(new Float32Array(vertices * 3), 3),
    direction: new BufferAttribute(new Float32Array(vertices * 4), 4),
    run: new BufferAttribute(new Float32Array(vertices * 2), 2),
    paint: new BufferAttribute(new Uint8Array(vertices * 4), 4, true),
    pen: new BufferAttribute(new Float32Array(vertices * 2), 2),
  };
  for (const attribute of Object.values(attributes)) {
    attribute.setUsage(DynamicDrawUsage);
  }
  return attributes;
}

/**
 * Writes the drawn pieces of `pieces` from the place `first` on, relative to `origin`; the place
 * after them. The difference to the origin and the run length are taken in f64: only what is left
 * is rounded to f32.
 */
export function writePieces(
  { position, direction, run }: LineAttributes,
  first: number,
  pieces: Pieces,
  origin: PlanCoordinates,
): number {
  let piece = first;
  let start = 0;
  for (const segment of pieces) {
    const length = lengthOf(segment);
    if (length === 0) {
      continue;
    }
    const [from, to] = segment;
    const [alongX, alongY] = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
    CORNERS.forEach(([end, side], corner) => {
      const vertex = piece * VERTICES + corner;
      const [x, y] = end < 0 ? from : to;
      position.setXYZ(vertex, x - origin[0], y - origin[1], 0);
      direction.setXYZW(vertex, alongX, alongY, end, side);
      run.setXY(vertex, start, length);
    });
    start += length;
    piece += 1;
  }
  return piece;
}

/** Writes `look` for `count` pieces from the place `first` on. */
export function writeLook(
  { paint, pen }: LineAttributes,
  first: number,
  count: number,
  { color, opacity, penWidth, lineType }: LineLook,
): void {
  // sRGB in and out: the shader hands the bytes on as they are.
  const hex = new Color(color).getHex();
  const rgba = [(hex >> 16) & 255, (hex >> 8) & 255, hex & 255, Math.round(opacity * 255)];
  for (let vertex = first * VERTICES; vertex < (first + count) * VERTICES; vertex += 1) {
    paint.array.set(rgba, vertex * 4);
    pen.setXY(vertex, penWidth, lineType);
  }
}

/** Has the next frame load the pieces `first` to `first + count` anew, all or only their look. */
export function uploadPieces(
  attributes: LineAttributes,
  first: number,
  count: number,
  what: "all" | "look",
): void {
  for (const name of what === "all" ? [...GEOMETRY_NAMES, ...LOOK_NAMES] : LOOK_NAMES) {
    const attribute = attributes[name];
    const size = VERTICES * attribute.itemSize;
    attribute.addUpdateRange(first * size, count * size);
    attribute.needsUpdate = true;
  }
}

/** Lines in a geometry of their own: the pieces of `pieces` in `look`, relative to `origin`. */
export function lineGeometry(
  pieces: Pieces,
  origin: PlanCoordinates,
  look: LineLook,
): BufferGeometry {
  const count = drawnPieces(pieces);
  const attributes = lineAttributes(count);
  writePieces(attributes, 0, pieces, origin);
  writeLook(attributes, 0, count, look);
  const geometry = geometryOn(attributes, count);
  const index = geometry.index!;
  for (let place = 0; place < index.count; place += 1) {
    index.array[place] = indexAt(place);
  }
  return geometry;
}

/** Draws the lines of `geometry`, one of {@link lineGeometry}, in `look` instead. */
export function repaintLines(geometry: BufferGeometry, look: LineLook): void {
  const attributes = geometry.attributes as unknown as LineAttributes;
  const count = attributes.position.count / VERTICES;
  writeLook(attributes, 0, count, look);
  uploadPieces(attributes, 0, count, "look");
}

/** A geometry on `attributes` with an index of its own, with room for `capacity` pieces. */
export function geometryOn(attributes: LineAttributes, capacity: number): BufferGeometry {
  const geometry = new BufferGeometry();
  for (const [name, attribute] of Object.entries(attributes)) {
    geometry.setAttribute(name, attribute);
  }
  const index = new BufferAttribute(new Uint32Array(capacity * INDICES), 1);
  index.setUsage(DynamicDrawUsage);
  return geometry.setIndex(index);
}

/** The index at `place` where the pieces are drawn in the order in which they lie. */
const indexAt = (place: number): number =>
  Math.floor(place / INDICES) * VERTICES + TRIANGLES[place % INDICES];

function lengthOf([from, to]: PlanSegment): number {
  return Math.hypot(to[0] - from[0], to[1] - from[1]);
}
