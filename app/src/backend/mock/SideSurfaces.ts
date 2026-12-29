/*
 * The Surfaces of the sides of a wall (#187, #196) or slab (#478) in the mock, as in the
 * kernel's `side_surfaces.rs`: which sides each kind has, their fields in its parameter list
 * and the switch „Seiten einzeln“, which is on while a side has a Surface of its own.
 */

import type { ParameterDefinition, ParameterSetting, ParameterValue } from "../BackendClient";

/** The sides of a kind that can have a Surface of their own, each with its label. */
export type Sides = readonly (readonly [side: string, label: string])[];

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

/**
 * `settings` with the Surface of all sides given to each of `sides` without one of its own, if
 * they have both, like the kernel's `surfaces_by_side`.
 */
export function surfacesBySide(
  settings: readonly ParameterSetting[],
  sides: Sides,
): ParameterSetting[] {
  const valueOf = (key: string) => settings.find((setting) => setting.key === key)?.value ?? null;
  const surface = valueOf("surface");
  if (valueOf("separateSides") !== true || surface === null) {
    return [...settings];
  }
  const keys = sides.map(([side]) => `sideSurfaces.${side}`);
  return [
    ...settings.map(({ key, value }) => ({
      key,
      value: key === "surface" ? null : keys.includes(key) ? (value ?? surface) : value,
    })),
    ...keys
      .filter((key) => !settings.some((setting) => setting.key === key))
      .map((key) => ({ key, value: surface })),
  ];
}

/**
 * What the „Spritze“ sends for a component with `sides` and the values `recorded`: of
 * `applicable`, the presets that apply to it, those that change it. A Surface of all sides
 * beside that of a side counts as one per side and goes with a change, unless the presets
 * have one, like the core.
 */
export function sprayedSettings(
  applicable: readonly ParameterSetting[],
  recorded: Readonly<Record<string, ParameterValue | null>>,
  sides: Sides,
): ParameterSetting[] {
  const current = new Map(
    surfacesBySide(
      Object.entries(recorded).map(([key, value]) => ({ key, value })),
      sides,
    ).map(({ key, value }) => [key, value]),
  );
  if (applicable.every(({ key, value }) => value === (current.get(key) ?? null))) {
    return [];
  }
  const drops =
    recorded.surface != null &&
    current.get("surface") === null &&
    !applicable.some(({ key }) => key === "surface");
  return [
    ...(drops ? [{ key: "surface", value: null }] : []),
    // Only what changes: an unchanged Reference Side moves no axis.
    ...applicable.filter(({ key, value }) => value !== (recorded[key] ?? null)),
  ];
}

/** Whether one of `sides` has a Surface of its own in `values`: „Seiten einzeln“ is on. */
export function hasSeparateSides(
  values: Readonly<Record<string, ParameterValue | null>>,
  sides: Sides,
): boolean {
  return sides.some(([side]) => values[`sideSurfaces.${side}`] != null);
}
