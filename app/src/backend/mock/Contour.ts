/*
 * The Line Types of the contour of a wall or slab (#178, #471) in the mock, as in the kernel's
 * `contour.rs`: which one a new component gets, and what „Wand anlegen“ and „Decke anlegen“
 * take for one of the presets that the project lacks.
 */

import type { MockAttributes } from "./Attributes";

/** The first solid Line Type of `attributes`, `null` without one. */
export function firstSolidLineType(attributes: MockAttributes): string | null {
  return attributes.lineType.find((entry) => entry.values.kind === "solid")?.id ?? null;
}

/**
 * The value a new `component` gets for its field `key`, whose Line Type `id` of the presets
 * `attributes` lack, and the notice in the core's words: its contour the first solid one, the
 * layer lines of a wall none, those of its Assembly.
 */
export function lineTypeFallback(
  attributes: MockAttributes,
  component: "Wand" | "Decke",
  key: string,
  id: string,
): { value: string | null; notice: string } {
  const contour = key === "cutContourLineTypeRef";
  const value = contour ? firstSolidLineType(attributes) : null;
  const name = attributes.lineType.find((entry) => entry.id === value)?.values.name;
  const line = !contour
    ? `die Schichtlinien der ${component} haben den Linientyp ihres Aufbaus`
    : value === null
      ? `die Kontur der ${component} ist durchgezogen`
      : `die Kontur der ${component} hat „${String(name)}“`;
  return {
    value,
    notice: `Den Linientyp „${id}“ der Voreinstellung gibt es im Projekt nicht; ${line}.`,
  };
}
