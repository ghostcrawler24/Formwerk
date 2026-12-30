/*
 * The parameters of the stairs in the mock (#604): the parameter list as the kernel describes it
 * (`component/stair/fields.rs`), the presets, the standard values of a new stair and the kernel's
 * checks of a setting and of a value, in its wording.
 */

import type {
  ParameterDefinition,
  ParameterGroup,
  ParameterKind,
  ParameterSetting,
  ParameterValue,
} from "../BackendClient";
import { MOCK_LAYERS, MOCK_LINE_TYPES, MOCK_MATERIALS, type MockAttributes } from "./Attributes";
import { firstSolidLineType } from "./Contour";
import {
  MOCK_RENOVATION_STATUS,
  MOCK_RENOVATION_STATUSES,
  renovationStatusError,
} from "./RenovationStatus";

/** The parameter values of a stair in the mock, by key of {@link MOCK_STAIR_PARAMETERS}. */
export type MockStairValues = Readonly<Record<string, ParameterValue | null>>;

/** The sides, left and right seen upwards, the value `side` of a handrail or stringer names. */
export function sidesOf(side: unknown): readonly [boolean, boolean] {
  return [side !== "right", side !== "left"];
}

/** A parameter of the stair without what the arguments leave out. */
function parameter(
  key: string,
  label: string,
  group: ParameterGroup,
  kind: ParameterKind,
  more: Partial<ParameterDefinition> = {},
): ParameterDefinition {
  return {
    key,
    label,
    group,
    kind,
    attributeKind: null,
    options: [],
    optional: false,
    min: null,
    max: null,
    condition: null,
    columns: [],
    ...more,
  };
}

/** A length greater than zero. */
const POSITIVE = { min: { value: 0, inclusive: false } } as const;

/** A length that can be 0. */
const FROM_ZERO = { min: { value: 0, inclusive: true } } as const;

const SIDES = [
  { value: "both", label: "Beidseitig" },
  { value: "left", label: "Links" },
  { value: "right", label: "Rechts" },
];

/** A parameter that applies only while `key` has the value `value`. */
function whileIs(key: string, value: ParameterValue): Partial<ParameterDefinition> {
  return { condition: { key, values: [value], negated: false } };
}

const SOLID = whileIs("construction", "solid");
const STRINGER = whileIs("construction", "stringer");
const LANDING = whileIs("form", "landing");
const SPIRAL = whileIs("form", "spiral");
const HANDRAIL = whileIs("handrail.enabled", true);

/** The Building Material of a part of the stair, which it may lack. */
function material(
  key: string,
  label: string,
  group: ParameterGroup,
  more: Partial<ParameterDefinition> = {},
): ParameterDefinition {
  return parameter(key, label, group, "cadAttribute", {
    attributeKind: "buildingMaterial",
    options: MOCK_MATERIALS,
    optional: true,
    ...more,
  });
}

/** The parameter list of the stair, in the order of the kernel's. */
export const MOCK_STAIR_PARAMETERS: ParameterDefinition[] = [
  parameter("form", "Form", "geometry", "choice", {
    options: [
      { value: "landing", label: "Mit Podest" },
      { value: "winder", label: "Gewendelt (experimentell)" },
      { value: "spiral", label: "Spindel (experimentell)" },
    ],
  }),
  parameter("walkingLineSide", "Lage der Lauflinie", "geometry", "choice", {
    options: [
      { value: "center", label: "Mitte" },
      { value: "left", label: "Links" },
      { value: "right", label: "Rechts" },
    ],
  }),
  parameter("width", "Laufbreite", "geometry", "length", POSITIVE),
  parameter("spiral.turn", "Drehsinn", "geometry", "choice", {
    options: [
      { value: "left", label: "Links herum" },
      { value: "right", label: "Rechts herum" },
    ],
    ...SPIRAL,
  }),
  parameter("spiral.angle", "Drehwinkel", "geometry", "angle", { ...POSITIVE, ...SPIRAL }),
  parameter("baseStorey", "Bezugsgeschoss", "storeys", "storey"),
  parameter("baseOffset", "Versatz", "storeys", "length"),
  parameter("topStorey", "Oberes Geschoss", "storeys", "storey"),
  parameter("topOffset", "Versatz oben", "storeys", "length"),
  parameter("riserMode", "Steigung nach", "rise", "choice", {
    options: [
      { value: "targetRiser", label: "Zielsteigung" },
      { value: "stepRule", label: "Schrittmaßregel" },
    ],
  }),
  parameter("targetRiser", "Zielsteigung", "rise", "length", {
    ...POSITIVE,
    ...whileIs("riserMode", "targetRiser"),
  }),
  parameter("stepRule", "Schrittmaß", "rise", "length", {
    ...POSITIVE,
    ...whileIs("riserMode", "stepRule"),
  }),
  parameter("riserCountOverride", "Steigungen überschreiben", "rise", "integer", {
    optional: true,
    min: { value: 2, inclusive: true },
  }),
  parameter("goingOverride", "Auftritt überschreiben", "rise", "length", {
    optional: true,
    ...POSITIVE,
  }),
  parameter("totalHeight", "Gesamthöhe", "rise", "length", { readOnly: true }),
  parameter("riserCount", "Anzahl Steigungen", "rise", "integer", { readOnly: true }),
  parameter("riserHeight", "Steigungshöhe", "rise", "length", { readOnly: true }),
  parameter("going", "Auftritt", "rise", "length", { readOnly: true }),
  parameter("runLength", "Lauflänge", "rise", "length", { readOnly: true }),
  parameter("construction", "Konstruktionsart", "construction", "choice", {
    options: [
      { value: "solid", label: "Massiv" },
      { value: "stringer", label: "Wangentreppe" },
    ],
  }),
  parameter("waist.thickness", "Dicke Laufplatte", "construction", "length", {
    ...POSITIVE,
    ...SOLID,
  }),
  material("waist.materialRef", "Baustoff Laufplatte", "construction", SOLID),
  parameter("stringer.side", "Seite der Wange", "construction", "choice", {
    options: SIDES,
    ...STRINGER,
  }),
  parameter("stringer.height", "Höhe Wange", "construction", "length", {
    ...POSITIVE,
    ...STRINGER,
  }),
  parameter("stringer.thickness", "Dicke Wange", "construction", "length", {
    ...POSITIVE,
    ...STRINGER,
  }),
  material("stringer.materialRef", "Baustoff Wange", "construction", STRINGER),
  parameter("tread.thickness", "Dicke Trittstufe", "steps", "length", POSITIVE),
  parameter("tread.nosing", "Unterschneidung", "steps", "length", FROM_ZERO),
  material("tread.materialRef", "Baustoff Stufe", "steps"),
  parameter("riser.closed", "Setzstufe geschlossen", "steps", "switch"),
  parameter("riser.thickness", "Dicke Setzstufe", "steps", "length", {
    ...POSITIVE,
    ...whileIs("riser.closed", true),
  }),
  // Without one the width of the stair.
  parameter("landing.length", "Podestlänge", "landing", "length", {
    optional: true,
    ...POSITIVE,
    ...LANDING,
  }),
  parameter("landing.thickness", "Dicke Podest", "landing", "length", { ...POSITIVE, ...LANDING }),
  material("landing.materialRef", "Baustoff Podest", "landing", LANDING),
  parameter("handrail.enabled", "Handlauf", "handrail", "switch"),
  parameter("handrail.side", "Seite Handlauf", "handrail", "choice", {
    options: SIDES,
    ...HANDRAIL,
  }),
  parameter("handrail.height", "Höhe Handlauf", "handrail", "length", { ...POSITIVE, ...HANDRAIL }),
  parameter("handrail.profileRef", "Profil Handlauf", "handrail", "text", {
    optional: true,
    ...HANDRAIL,
  }),
  parameter("handrail.wallOffset", "Abstand zur Wand", "handrail", "length", {
    ...FROM_ZERO,
    ...HANDRAIL,
  }),
  material("handrail.materialRef", "Baustoff Handlauf", "handrail", HANDRAIL),
  parameter("plan.numbers", "Stufennummern", "display", "switch"),
  parameter("layerRef", "Layer", "display", "cadAttribute", {
    attributeKind: "layer",
    options: MOCK_LAYERS,
  }),
  parameter("cutContourPen", "Konturstift", "display", "pen", {
    optional: true,
    min: { value: 1, inclusive: true },
    max: { value: 255, inclusive: true },
  }),
  parameter("cutContourLineTypeRef", "Linientyp der Kontur", "display", "cadAttribute", {
    attributeKind: "lineType",
    options: MOCK_LINE_TYPES.map(({ value, label }) => ({ value, label })),
    optional: true,
  }),
  parameter(MOCK_RENOVATION_STATUS, "Umbau-Status", "general", "choice", {
    options: MOCK_RENOVATION_STATUSES,
  }),
  parameter("description", "Beschreibung", "general", "text", { optional: true }),
];

/**
 * The parameters of the Werkzeug-Voreinstellungen of the stair, as in the core: without the
 * description, the Base Storey and the computed values.
 */
export const MOCK_STAIR_PRESET_PARAMETERS: ParameterDefinition[] = MOCK_STAIR_PARAMETERS.filter(
  ({ key, readOnly }) => key !== "description" && key !== "baseStorey" && readOnly !== true,
);

/** The parts with a Building Material, by the key of its reference. */
const MATERIAL_KEYS = MOCK_STAIR_PARAMETERS.filter(
  ({ attributeKind }) => attributeKind === "buildingMaterial",
).map(({ key }) => key);

/** The values of a new stair in a project with the CAD Attributes `attributes`, as in the core. */
export function standardStairValues(
  attributes: MockAttributes,
): Record<string, ParameterValue | null> {
  const general =
    attributes.buildingMaterial.find(({ values }) => values.name === "Allgemein")?.id ?? null;
  const layer =
    attributes.layer.find(({ values }) => values.name === "Wand") ?? attributes.layer[0];
  return {
    form: "landing",
    walkingLineSide: "center",
    width: 1,
    "spiral.turn": "left",
    "spiral.angle": 360,
    baseStorey: null,
    baseOffset: 0,
    topStorey: null,
    topOffset: 0,
    riserMode: "targetRiser",
    targetRiser: 0.175,
    stepRule: 0.63,
    riserCountOverride: null,
    goingOverride: null,
    construction: "solid",
    "waist.thickness": 0.18,
    "stringer.side": "both",
    "stringer.height": 0.3,
    "stringer.thickness": 0.05,
    "tread.thickness": 0.04,
    "tread.nosing": 0.03,
    "riser.closed": true,
    "riser.thickness": 0.02,
    "landing.length": null,
    "landing.thickness": 0.2,
    "handrail.enabled": false,
    "handrail.side": "both",
    "handrail.height": 0.9,
    "handrail.profileRef": null,
    "handrail.wallOffset": 0.05,
    "plan.numbers": false,
    ...Object.fromEntries(MATERIAL_KEYS.map((key) => [key, general])),
    layerRef: layer?.id ?? null,
    cutContourPen: 1,
    cutContourLineTypeRef: firstSolidLineType(attributes),
    [MOCK_RENOVATION_STATUS]: "new",
    description: null,
  };
}

/**
 * The kernel's error of the setting `setting` of a stair (`check_setting`): an unknown key, a
 * computed value, an empty one that is needed and one of the wrong kind; `null` if it fits.
 */
export function stairSettingError(setting: ParameterSetting): string | null {
  if (setting.key === MOCK_RENOVATION_STATUS) {
    return renovationStatusError(setting);
  }
  const { key, value } = setting;
  const found = MOCK_STAIR_PARAMETERS.find((candidate) => candidate.key === key);
  if (found === undefined) {
    return `invalid change: ${key} is no parameter of a stair`;
  }
  if (found.readOnly === true) {
    return value === null
      ? null
      : `invalid change: ${key} of a stair is computed and cannot be set`;
  }
  if (value === null) {
    return found.optional ? null : `invalid change: ${key} cannot be empty`;
  }
  switch (found.kind) {
    case "length":
    case "angle":
      return typeof value === "number" ? null : `invalid change: ${key} takes a number`;
    case "integer":
    case "pen":
      return typeof value === "number" && Number.isInteger(value)
        ? null
        : `invalid change: ${key} takes ${found.kind === "pen" ? "a pen number" : "a number"}`;
    case "switch":
      return typeof value === "boolean" ? null : `invalid change: ${key} takes on or off`;
    case "choice": {
      const values = found.options.map((option) => option.value);
      return typeof value !== "string"
        ? `invalid change: ${key} takes a text`
        : values.includes(value)
          ? null
          : `invalid change: ${key} takes one of ${values.join(", ")}`;
    }
    default:
      return typeof value === "string" ? null : `invalid change: ${key} takes a text`;
  }
}

/**
 * The ends of the kernel's messages, after the stair, for the numbers of `values` outside the
 * bounds of their field, in the order of the list; those of the contour are checked elsewhere.
 */
export function stairValueErrors(values: MockStairValues): string[] {
  return MOCK_STAIR_PARAMETERS.flatMap(({ key, min, readOnly }) => {
    const value = values[key];
    if (readOnly === true || key === "cutContourPen" || min === null || typeof value !== "number") {
      return [];
    }
    if (min.inclusive ? value >= min.value : value > min.value) {
      return [];
    }
    const bounds = min.inclusive
      ? `of at least ${min.value}`
      : min.value === 0
        ? "greater than zero"
        : `greater than ${min.value}`;
    return [`parameters.${key} must be ${bounds}`];
  });
}

/** The Building Materials that `values` name for the parts of a stair, by their path. */
export function stairMaterials(values: MockStairValues): (readonly [string, string])[] {
  return MATERIAL_KEYS.flatMap((key) => {
    const value = values[key];
    return typeof value === "string" ? [[`parameters.${key}`, value] as const] : [];
  });
}

/** Whether the part with the parameter `key` is one the stair with `values` has. */
export function stairApplies(key: string, values: MockStairValues): boolean {
  const condition =
    MOCK_STAIR_PARAMETERS.find((candidate) => candidate.key === key)?.condition ?? null;
  return condition === null || condition.values.includes(values[condition.key] ?? null);
}
