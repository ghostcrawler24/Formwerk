import type { ProjectUnits } from "../backend/BackendClient";
import { lengthWithSymbol, parseLength, parseNumber } from "./Units";

/**
 * The special snap (Sonderfang) after Archicad: on the reference line of a wall the pointer
 * snaps onto the points that divide it into `parts` equal lengths („Teilung“), or onto the
 * points `metres` from either end („Abstand“), along the arc on an arc wall. At most one is
 * chosen at a time (see `InputAids.specialSnap`).
 */
export type SpecialSnap =
  | { readonly kind: "division"; readonly parts: number }
  | { readonly kind: "distance"; readonly metres: number };

/**
 * The division typed as `text` (a whole number, also as a sum, e.g. „6 / 2“), `null` unless
 * it is a whole number of at least 2.
 */
export function divisionOf(text: string): SpecialSnap | null {
  const parts = parseNumber(text);
  return parts === null || !Number.isInteger(parts) || parts < 2
    ? null
    : { kind: "division", parts };
}

/**
 * The distance typed as `text` in the length unit of `units` (also as a sum), in metres;
 * `null` unless it is above 0.
 */
export function distanceOf(text: string, units: ProjectUnits): SpecialSnap | null {
  const metres = parseLength(text, units);
  return metres === null || metres <= 0 ? null : { kind: "distance", metres };
}

/** The name of `special`, e.g. „Teilung 3“ or „Abstand 1.20 m“ with the length in `units`. */
export function specialSnapText(special: SpecialSnap, units: ProjectUnits): string {
  return special.kind === "division"
    ? `Teilung ${special.parts}`
    : `Abstand ${lengthWithSymbol(special.metres, units)}`;
}
