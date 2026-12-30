import type { PlanSegment } from "../PlanGeometry";
import type { BufferItem, BufferLayout, Look } from "./StoreyBuffer";

/*
 * How the lines of the floor plan lie in a buffer (ADR 0024): each straight piece is four
 * vertices on its two ends, which the shader moves outwards by half the width.
 */

/** The two triangles of a piece by its vertices. */
const TRIANGLES = [0, 1, 2, 0, 2, 3] as const;

/** The end (−1 start, 1 end) and the side (−1 right, 1 left) of the vertices of a piece. */
const CORNERS = [
  [-1, -1],
  [1, -1],
  [1, 1],
  [-1, 1],
] as const;

/** A polyline: its straight pieces end to end. */
export interface PlanLine extends BufferItem {
  readonly pieces: readonly PlanSegment[];
  look: Look;
}

/** The pieces of `line` that are drawn: those with a length. */
const drawnPieces = ({ pieces }: PlanLine): number =>
  pieces.reduce((count, piece) => count + (lengthOf(piece) > 0 ? 1 : 0), 0);

/** Position; direction, end and side; length of the line before the piece and of the piece. */
export const LINE_LAYOUT: BufferLayout<PlanLine, "position" | "direction" | "run"> = {
  geometry: { position: 3, direction: 4, run: 2 },
  look: ["paint", "pen"],
  vertices: CORNERS.length,
  placesOf: drawnPieces,
  indicesOf: (line) => drawnPieces(line) * TRIANGLES.length,
  indexAt: (_, at) =>
    Math.floor(at / TRIANGLES.length) * CORNERS.length + TRIANGLES[at % TRIANGLES.length],

  // The difference to the origin and the run length are taken in f64: only what is left is
  // rounded to f32.
  write({ position, direction, run }, first, { pieces }, origin) {
    let vertex = first;
    let start = 0;
    for (const segment of pieces) {
      const length = lengthOf(segment);
      if (length === 0) {
        continue;
      }
      const [from, to] = segment;
      const [alongX, alongY] = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
      for (const [end, side] of CORNERS) {
        const [x, y] = end < 0 ? from : to;
        position.setXYZ(vertex, x - origin[0], y - origin[1], 0);
        direction.setXYZW(vertex, alongX, alongY, end, side);
        run.setXY(vertex, start, length);
        vertex += 1;
      }
      start += length;
    }
  },
};

function lengthOf([from, to]: PlanSegment): number {
  return Math.hypot(to[0] - from[0], to[1] - from[1]);
}
