import type { ProjectPoint } from "../viewport";

/** `metres` rounded to millimetres, without −0. */
export function roundToMillimetres(metres: number): number {
  return Math.round(metres * 1000) / 1000 + 0;
}

/** `point` with x and y rounded to millimetres, without −0. */
export function pointToMillimetres(point: ProjectPoint): ProjectPoint {
  return { x: roundToMillimetres(point.x), y: roundToMillimetres(point.y) };
}
