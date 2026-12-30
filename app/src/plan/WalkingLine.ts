import type { ProjectPoint } from "../viewport";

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
