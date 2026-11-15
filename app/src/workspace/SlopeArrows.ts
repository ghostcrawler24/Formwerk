/*
 * What the Edit Actions of the slope arrows of a slab share (#314): the arrow a click on the
 * Pet Palette names, the preview of an arrow and the value of a slope as typed. „Gefälle“
 * sets an arrow (see `SlopeAction.ts`); „Verschieben“, „Drehen“ and „Löschen“ at the arrow
 * change it (see `SlopeMoveAction.ts`, `SlopeTurnAction.ts`, `SlopeDeleteAction.ts`).
 */

import type { SceneSlab, SceneSlope } from "../backend/BackendClient";
import { slopeArrowLines, unitDirection } from "../plan/SlopeArrow";
import type { PreviewShape, ProjectPoint } from "../viewport";
import type { HotspotClick } from "./EditActions";
import { parseNumber } from "./Units";

/** A slope arrow of a slab: the slab, its place in the slab's list from 0, and the arrow. */
export interface ClickedArrow {
  readonly slabId: string;
  readonly index: number;
  readonly slope: SceneSlope;
}

/** The arrow among `slabs` whose shaft the click `from` hit; `null` for any other click. */
export function clickedArrow(
  from: HotspotClick | null,
  slabs: readonly SceneSlab[],
): ClickedArrow | null {
  if (from?.hotspot.kind !== "slopeArrow") {
    return null;
  }
  const { entityId, index } = from.hotspot;
  const slope = slabs.find((slab) => slab.entityId === entityId)?.slopes?.[index];
  return slope === undefined ? null : { slabId: entityId, index, slope };
}

/**
 * The preview of an arrow from `start` along `towards`, a direction of any length, as the
 * floor plan draws it: its shaft and the two strokes of its head; none without a direction.
 */
export function arrowPreview(start: ProjectPoint, towards: ProjectPoint): PreviewShape[] {
  const direction = unitDirection([towards.x, towards.y]);
  if (direction === null) {
    return [];
  }
  const [shaft, head] = slopeArrowLines([start.x, start.y], direction);
  const point = ([x, y]: [number, number]): ProjectPoint => ({ x, y });
  return [
    { kind: "line", start: point(shaft[0]), end: point(shaft[1]) },
    { kind: "line", start: point(head[0]), end: point(head[1]) },
    { kind: "line", start: point(head[1]), end: point(head[2]) },
  ];
}

/**
 * The slope typed as `text`, as the ratio of height to length the core keeps: a number in
 * per cent (a „%“ after it may stand), or an angle with „°“ after it; each may be a sum (see
 * {@link parseNumber}). `null` for no number, a value below 0 or an angle of 90° or more.
 * The ratio is rounded to 12 decimals, so that 1.1 % is 0.011.
 */
export function slopeRatio(text: string): number | null {
  const trimmed = text.trim();
  const degrees = trimmed.endsWith("°");
  const value = parseNumber(degrees ? trimmed.slice(0, -1) : trimmed.replace(/%$/, ""));
  if (value === null || value < 0 || (degrees && value >= 90)) {
    return null;
  }
  const ratio = degrees ? Math.tan((value * Math.PI) / 180) : value / 100;
  return Math.round(ratio * 1e12) / 1e12;
}
