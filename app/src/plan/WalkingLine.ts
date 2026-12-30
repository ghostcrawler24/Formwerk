import type { ProjectPoint } from "../viewport";

type Point = readonly [number, number];

/** The point halfway along the Walking Line `line` of a stair; `null` for one without points. */
export function middleOf(line: readonly (readonly [number, number])[]): ProjectPoint | null {
  const lengths = line
    .slice(1)
    .map(([x, y], index) => Math.hypot(x - line[index][0], y - line[index][1]));
  let way = lengths.reduce((sum, length) => sum + length, 0) / 2;
  for (const [index, length] of lengths.entries()) {
    if (way <= length && length > 0) {
      const [[fromX, fromY], [toX, toY]] = [line[index], line[index + 1]];
      const share = way / length;
      return { x: fromX + (toX - fromX) * share, y: fromY + (toY - fromY) * share };
    }
    way -= length;
  }
  return line.length === 0 ? null : { x: line[0][0], y: line[0][1] };
}

/**
 * An operation on a Walking Line, like the kernel's `WalkingLineOperation`; points and pieces are
 * counted from 0 from the Antritt, piece `i` runs from point `i` to point `i + 1`.
 */
export type WalkingLineStep =
  | { readonly kind: "insertPoint"; readonly segment: number; readonly point: Point }
  | { readonly kind: "movePoint"; readonly index: number; readonly to: Point }
  | { readonly kind: "deletePoint"; readonly index: number };

/** The least points a Walking Line has, which „Knick löschen“ leaves. */
export const LEAST_POINTS = 2;

/**
 * `line` with `operation` done to it, as the kernel's `walking_line_edit.rs` does it: the mock
 * answers with it and the Pet Palette previews it (#610); `null` where it lacks the point or piece
 * or would lose one of its last two points.
 */
export function editedWalkingLine(
  line: readonly Point[],
  operation: WalkingLineStep,
): Point[] | null {
  switch (operation.kind) {
    case "insertPoint":
      return operation.segment + 1 < line.length
        ? [
            ...line.slice(0, operation.segment + 1),
            operation.point,
            ...line.slice(operation.segment + 1),
          ]
        : null;
    case "movePoint":
      return operation.index < line.length
        ? line.map((point, index) => (index === operation.index ? operation.to : point))
        : null;
    case "deletePoint":
      return operation.index < line.length && line.length > LEAST_POINTS
        ? line.filter((_, index) => index !== operation.index)
        : null;
  }
}
