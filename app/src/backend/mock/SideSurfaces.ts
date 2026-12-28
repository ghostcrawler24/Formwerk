/*
 * The Surfaces of the sides of a wall (#187, #196) or slab (#478) in the mock, as in the
 * kernel's `side_surfaces.rs`: which sides each kind has, their fields in its parameter list
 * and the switch „Seiten einzeln“, which is on while a side has a Surface of its own.
 */

import type { ParameterDefinition, ParameterValue } from "../BackendClient";
import type { MockAttributes } from "./Attributes";

/** The sides of a kind that can have a Surface of their own, each with its label. */
type Sides = readonly (readonly [side: string, label: string])[];

/** The sides of a wall, as in the core. */
export const MOCK_WALL_SIDES: Sides = [
  ["left", "Links"],
  ["right", "Rechts"],
  ["start", "Anfang"],
  ["end", "Ende"],
  ["top", "Oben"],
  ["bottom", "Unten"],
];

/** The sides of a slab, as in the core: `edge` is all faces along outline and cut-outs. */
export const MOCK_SLAB_SIDES: Sides = [
  ["top", "Oben"],
  ["bottom", "Unten"],
  ["edge", "Kanten"],
];

/**
 * The fields of the group „Oberflächen“ of a kind with `sides`: „Alle Seiten“ while „Seiten
 * einzeln“ is off, the sides while it is on (#196). The options of the Surfaces are those of
 * the open project (see `parameterList`).
 */
export function sideSurfaceParameters(sides: Sides): ParameterDefinition[] {
  const surface = (key: string, label: string, separate: boolean): ParameterDefinition => ({
    key,
    label,
    group: "surfaces",
    kind: "cadAttribute",
    attributeKind: "surface",
    options: [],
    optional: true,
    min: null,
    max: null,
    condition: { key: "separateSides", values: [true], negated: !separate },
    columns: [],
  });
  return [
    surface("surface", "Alle Seiten", false),
    {
      ...surface("separateSides", "Seiten einzeln", true),
      kind: "switch",
      attributeKind: null,
      optional: false,
      condition: null,
    },
    ...sides.map(([side, label]) => surface(`sideSurfaces.${side}`, label, true)),
  ];
}

/** The Surfaces of `attributes`, as options. */
export function surfaceOptions(attributes: MockAttributes): { value: string; label: string }[] {
  return attributes.surface.map(({ id, values }) => ({ value: id, label: String(values.name) }));
}

/**
 * „Seiten einzeln“ set to `separate` in `values` of a component with `sides`: on drops „Alle
 * Seiten“, off the sides (#196).
 */
export function switchSides(
  values: Record<string, ParameterValue | null>,
  sides: Sides,
  separate: boolean,
): void {
  if (separate) {
    values.surface = null;
  } else {
    for (const [side] of sides) {
      values[`sideSurfaces.${side}`] = null;
    }
  }
}

/** Whether one of `sides` has a Surface of its own in `values`: „Seiten einzeln“ is on. */
export function hasSeparateSides(
  values: Readonly<Record<string, ParameterValue | null>>,
  sides: Sides,
): boolean {
  return sides.some(([side]) => values[`sideSurfaces.${side}`] != null);
}
