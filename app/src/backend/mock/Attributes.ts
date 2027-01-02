/*
 * The CAD Attributes of the mock's projects (#174): the entries a project the mock was given
 * starts with, the parameter list of each kind, the values a new entry starts with, the
 * entries Formwerk supplies, and the kernel's validation of them, in its wording.
 */

import type {
  CadAttributeKind,
  ParameterDefinition,
  ParameterSetting,
  ParameterValue,
  ProjectDiagnostic,
} from "../BackendClient";
// The data the kernel supplies, read as it is, so that the mock does not copy it.
import lineTypes from "../../../../crates/project-kernel/data/line-types.json";
import renovationFilters from "../../../../crates/project-kernel/data/renovation-filters.json";
import modelViewOptions from "../../../../crates/project-kernel/data/model-view-options.json";
import surfaceCatalog from "../../../../crates/project-kernel/data/surface-catalog.json";
import { criterionProblem } from "./Criteria";
import { MOCK_DISPLAYED_KINDS } from "./ModelViewOptions";
import { overrideRuleErrors } from "./OverrideRuleChecks";

/** An entry of a CAD Attribute in the mock: its ID and its values by parameter key. */
export interface MockAttributeEntry {
  readonly id: string;
  readonly values: Readonly<Record<string, ParameterValue | null>>;
}

/** The CAD Attributes of the open project in the mock, by kind. */
export type MockAttributes = Readonly<Record<CadAttributeKind, readonly MockAttributeEntry[]>>;

/** The Layers of the mock's projects, as options. */
export const MOCK_LAYERS = [{ value: "layer-001", label: "Wand" }];

/** The Building Materials of the mock's projects, as options. */
export const MOCK_MATERIALS = [
  { value: "material-001", label: "Beton" },
  { value: "material-002", label: "Mauerwerk" },
];

/**
 * The Assemblies the mock's projects start with, as options, with the thicknesses of their
 * layers from the left face; those of the open project are in its CAD Attributes (see
 * {@link assemblyLayers}).
 */
export const MOCK_ASSEMBLIES = [
  { value: "assembly-001", label: "Außenwand verputzt", layers: [0.015, 0.3, 0.05] },
  { value: "assembly-002", label: "Innenwand", layers: [0.015, 0.115, 0.015] },
];

/**
 * The Line Types of the mock's projects, as options, with their dashes and gaps in mm on
 * paper (none for a solid one): the standard set of the kernel, read from its data, with the
 * IDs a new project gives them.
 */
export const MOCK_LINE_TYPES: readonly {
  value: string;
  label: string;
  dashes: readonly (readonly [number, number])[];
}[] = lineTypes.map((lineType, index) => ({
  value: `line-type-${String(index + 1).padStart(3, "0")}`,
  label: lineType.name,
  dashes: (("dashes" in lineType ? lineType.dashes : undefined) ?? []).map(
    ({ dash, gap }) => [dash, gap] as const,
  ),
}));

/** The orientations of a cut hatch, of a wall (#182) and of an Assembly layer (#195). */
export const MOCK_HATCH_ORIENTATIONS = [
  { value: "global", label: "Global" },
  { value: "element", label: "Am Element" },
];

/**
 * Each kind of CAD Attribute with its ID prefix, its label in the kernel's messages and the
 * path of its Project Record, like the kernel's table (`cad_attribute_table.rs`).
 */
export const MOCK_ATTRIBUTE_KINDS: readonly {
  kind: CadAttributeKind;
  prefix: string;
  label: string;
  recordPath: string;
}[] = [
  { kind: "layer", prefix: "layer", label: "Layer", recordPath: "cad/layers.json" },
  { kind: "penSet", prefix: "pen-set", label: "Pen Set", recordPath: "cad/pen-sets.json" },
  {
    kind: "hatchPattern",
    prefix: "hatch",
    label: "Hatch Pattern",
    recordPath: "cad/hatch-patterns.json",
  },
  { kind: "surface", prefix: "surface", label: "Surface", recordPath: "cad/surfaces.json" },
  {
    kind: "buildingMaterial",
    prefix: "material",
    label: "Building Material",
    recordPath: "cad/building-materials.json",
  },
  { kind: "assembly", prefix: "assembly", label: "Assembly", recordPath: "cad/assemblies.json" },
  { kind: "lineType", prefix: "line-type", label: "Line Type", recordPath: "cad/line-types.json" },
  {
    kind: "criteriaSet",
    prefix: "criteria",
    label: "Criteria Set",
    recordPath: "cad/criteria.json",
  },
  {
    kind: "layerCombination",
    prefix: "layer-combination",
    label: "Layer Combination",
    recordPath: "cad/layer-combinations.json",
  },
  // The types of windows and doors (#344), see `OpeningTypes.ts`.
  {
    kind: "windowType",
    prefix: "window-type",
    label: "Window Type",
    recordPath: "cad/window-types.json",
  },
  { kind: "doorType", prefix: "door-type", label: "Door Type", recordPath: "cad/door-types.json" },
  {
    kind: "renovationFilter",
    prefix: "renovation-filter",
    label: "Renovation Filter",
    recordPath: "cad/renovation-filters.json",
  },
  {
    kind: "modelViewOptions",
    prefix: "model-view-options",
    label: "Model View Options",
    recordPath: "cad/model-view-options.json",
  },
  {
    kind: "overrideRule",
    prefix: "override-rule",
    label: "Override Rule",
    recordPath: "cad/override-rules.json",
  },
];

/** The Renovation Statuses an Umbau-Filter says something about, with their labels (#586). */
export const MOCK_FILTERED_STATUSES = [
  ["existing", "Bestand"],
  ["demolish", "Abbruch"],
  ["new", "Neu"],
] as const;

/** The path of the Project Record of the CAD Attributes of `kind`, e.g. `cad/layers.json`. */
export function mockRecordPath(kind: CadAttributeKind): string {
  const entry = MOCK_ATTRIBUTE_KINDS.find((candidate) => candidate.kind === kind);
  return entry?.recordPath ?? `cad/${kind}.json`;
}

/**
 * The parameter list of an entry of `kind`, as the kernel describes it, with the entries of
 * `attributes` as the options of the fields that reference them.
 */
export function mockAttributeParameters(
  kind: CadAttributeKind,
  attributes: MockAttributes = MOCK_ATTRIBUTES,
): ParameterDefinition[] {
  const parameter = (
    key: string,
    label: string,
    parameterKind: ParameterDefinition["kind"],
    more: Partial<ParameterDefinition> = {},
  ): ParameterDefinition => ({
    key,
    label,
    group: "general",
    kind: parameterKind,
    attributeKind: null,
    options: [],
    optional: false,
    min: null,
    max: null,
    condition: null,
    columns: [],
    ...more,
  });
  const within = (low: number, high: number) => ({
    min: { value: low, inclusive: true },
    max: { value: high, inclusive: true },
  });
  const positive = { min: { value: 0, inclusive: false } };
  const pen = (key: string, label: string, optional: boolean) =>
    parameter(key, label, "pen", { optional, ...within(1, 255) });
  // A reference with a filter `useWith` offers only the entries for that use (#181).
  const reference = (
    key: string,
    label: string,
    attributeKind: CadAttributeKind,
    useWith?: string,
  ) =>
    parameter(key, label, "cadAttribute", {
      attributeKind,
      options: attributes[attributeKind]
        .filter((entry) => useWith === undefined || isMockUsedWith(entry, useWith))
        .map((entry) => ({
          value: entry.id,
          label: String(entry.values.name ?? ""),
        })),
    });
  // „Verwenden mit“: a switch per use of the kind.
  const useWith = (of: CadAttributeKind) =>
    (MOCK_USES[of] ?? []).map(([use, label]) =>
      parameter(`useWith.${use}`, `Verwenden mit ${label}`, "switch"),
    );
  const name = parameter("name", "Name", "text");
  switch (kind) {
    case "layer":
      return [
        name,
        parameter("visible", "Sichtbar", "switch"),
        parameter("wireframe", "3D als Drahtmodell", "switch"),
        parameter("intersectionGroup", "Verschneidungsgruppe", "integer", {
          min: { value: 0, inclusive: true },
        }),
        parameter("locked", "Gesperrt", "switch"),
        parameter("folder", "Ordner", "text", { optional: true }),
      ];
    case "penSet":
      return [
        name,
        parameter("pens", "Stifte", "table", {
          columns: [
            parameter("number", "Nummer", "integer", within(1, 255)),
            parameter("color", "Farbe", "color"),
            parameter("width", "Dicke (mm)", "number", positive),
            parameter("description", "Beschreibung", "text", { optional: true }),
          ],
          // Fixed rows, shown as a grid (#185).
          grid: { label: "number", color: "color", title: "description" },
        }),
      ];
    case "hatchPattern":
      return [
        name,
        parameter("kind", "Art", "choice", {
          options: [
            { value: "solid", label: "Vollfläche" },
            { value: "lines", label: "Linienscharen" },
          ],
        }),
        parameter("lines", "Linienscharen", "table", {
          optional: true,
          condition: { key: "kind", values: ["lines"], negated: false },
          columns: [
            parameter("angle", "Winkel", "angle"),
            parameter("spacing", "Abstand", "number", positive),
            parameter("offset", "Versatz", "number"),
          ],
        }),
        parameter("scale", "Gebunden an", "choice", {
          options: [
            { value: "paper", label: "Papier (mm)" },
            { value: "model", label: "Modell (m)" },
          ],
        }),
        pen("foregroundPen", "Vordergrundstift", false),
        pen("backgroundPen", "Hintergrundstift", true),
        parameter("opacity", "Deckkraft (%)", "integer", within(0, 100)),
        ...useWith("hatchPattern"),
      ];
    case "surface":
      return [
        name,
        parameter("color", "Farbe", "color"),
        parameter("texture", "Textur", "choice", {
          optional: true,
          options: [
            ["beton", "Beton"],
            ["ziegel", "Ziegel"],
            ["putz", "Putz"],
            ["holz", "Holz"],
            ["daemmung", "Dämmung"],
            ["metall", "Metall"],
            ["lochblech", "Lochblech"],
            ["gitterrost", "Gitterrost"],
          ].map(([value, label]) => ({ value: `builtin:${value}`, label })),
        }),
        parameter("textureSize.0", "Texturbreite", "length", positive),
        parameter("textureSize.1", "Texturhöhe", "length", positive),
        parameter("textureAlpha", "Transparenz aus der Textur", "switch", {
          optional: true,
          condition: { key: "texture", values: [null], negated: true },
        }),
        parameter("roughness", "Rauheit", "number", within(0, 1)),
        parameter("metalness", "Metall", "number", within(0, 1)),
        parameter("transparency", "Transparenz", "number", within(0, 1)),
        parameter("emission.color", "Leuchtfarbe", "color", { optional: true }),
        parameter("emission.strength", "Leuchtstärke", "number", {
          optional: true,
          min: { value: 0, inclusive: true },
        }),
      ];
    case "buildingMaterial": {
      const physical = (key: string, label: string) =>
        parameter(key, label, "number", { optional: true, min: { value: 0, inclusive: true } });
      return [
        name,
        reference("cutHatchRef", "Schnittschraffur", "hatchPattern", "cut"),
        pen("cutForegroundPen", "Vordergrundstift", false),
        pen("cutBackgroundPen", "Hintergrundstift", true),
        reference("surfaceRef", "Oberfläche", "surface"),
        parameter("priority", "Verschneidungspriorität", "integer", within(0, 999)),
        physical("physical.conductivity", "Wärmeleitfähigkeit (W/mK)"),
        physical("physical.density", "Rohdichte (kg/m³)"),
        physical("physical.heatCapacity", "Wärmekapazität (J/kgK)"),
        physical("environmental.embodiedEnergy", "Graue Energie (MJ/kg)"),
        physical("environmental.embodiedCarbon", "CO₂-Äquivalent (kg CO₂-eq/kg)"),
      ];
    }
    case "assembly":
      return [
        name,
        parameter("layers", "Schichten", "table", {
          // Each row is a „Schicht“; its lines and hatch stand below the table (#275).
          rowLabel: "Schicht",
          columns: [
            reference("materialRef", "Baustoff", "buildingMaterial"),
            parameter("thickness", "Dicke", "length", positive),
            parameter("kind", "Schichtart", "choice", {
              options: [
                { value: "core", label: "Kern" },
                { value: "other", label: "andere Schicht" },
                { value: "finish", label: "Endbearbeitung" },
              ],
            }),
            // The boundary to the next layer and the end lines (#180): empty for the wall's
            // contour pen and solid.
            { ...pen("boundaryPen", "Stift der Schichtlinie", true), detail: true },
            {
              ...reference("boundaryLineTypeRef", "Linientyp der Schichtlinie", "lineType"),
              optional: true,
              detail: true,
            },
            { ...pen("endPen", "Stift der Endlinie", true), detail: true },
            {
              ...reference("endLineTypeRef", "Linientyp der Endlinie", "lineType"),
              optional: true,
              detail: true,
            },
            // The orientation of the layer's cut hatch (#195): empty for global.
            parameter("hatchOrientation", "Ausrichtung der Schnittschraffur", "choice", {
              optional: true,
              detail: true,
              options: MOCK_HATCH_ORIENTATIONS,
            }),
          ],
        }),
        ...useWith("assembly"),
      ];
    case "lineType":
      return [
        name,
        parameter("kind", "Art", "choice", {
          options: [
            { value: "solid", label: "Durchgezogen" },
            { value: "dashed", label: "Gestrichelt" },
          ],
        }),
        parameter("dashes", "Striche", "table", {
          optional: true,
          condition: { key: "kind", values: ["dashed"], negated: false },
          columns: [
            parameter("dash", "Strich", "number", positive),
            parameter("gap", "Lücke", "number", positive),
          ],
        }),
        parameter("scale", "Gebunden an", "choice", {
          options: [
            { value: "paper", label: "Papier (mm)" },
            { value: "model", label: "Modell (m)" },
          ],
        }),
      ];
    case "criteriaSet": {
      const options = (entries: readonly (readonly [string, string])[]) =>
        entries.map(([value, label]) => ({ value, label }));
      return [
        name,
        parameter("criteria", "Kriterien", "table", {
          columns: [
            parameter("field", "Feld", "choice", {
              options: options([
                ["type", "Typ"],
                ["layer", "Layer"],
                ["assembly", "Aufbau"],
                ["buildingMaterial", "Baustoff"],
                ["storey", "Geschoss"],
                ["height", "Höhe"],
                ["thickness", "Dicke"],
                ["name", "Name"],
                ["renovationStatus", "Umbau-Status"],
                ["function", "Funktion"],
                ["windowType", "Fenstertyp"],
                ["doorType", "Türtyp"],
                ["typeRef", "Fenster-/Türtyp"],
                ["host", "Host"],
                ["block", "Block"],
                ["id", "ID"],
                ["part", "Detail"],
              ]),
            }),
            parameter("operator", "Vergleich", "choice", {
              options: options([
                ["is", "ist"],
                ["isNot", "ist nicht"],
                ["lessThan", "kleiner als"],
                ["greaterThan", "größer als"],
                ["contains", "enthält"],
              ]),
            }),
            parameter("value", "Wert", "criterionValue", { optional: true }),
          ],
        }),
      ];
    }
    // Their values come from the window or door, see `mockKindParameters` (#344).
    case "windowType":
    case "doorType":
      return [parameter("code", "Kürzel", "text"), name];
    case "renovationFilter":
      return [
        name,
        ...MOCK_FILTERED_STATUSES.flatMap(([status, label]) => [
          parameter(`${status}.visible`, `${label} sichtbar`, "switch"),
          pen(`${status}.pen`, `${label} Stift`, true),
          parameter(`${status}.color`, `${label} Farbe`, "color", { optional: true }),
          { ...reference(`${status}.lineTypeRef`, `${label} Linientyp`, "lineType"), optional: true },
        ]),
      ];
    case "modelViewOptions":
      return [
        name,
        parameter("hatches", "Schraffuren", "switch"),
        parameter("assemblies", "Aufbauten", "choice", {
          options: [
            { value: "full", label: "Voll" },
            { value: "core", label: "Nur Kern" },
          ],
        }),
        // How detailed the kinds are drawn whose module names stages (#589).
        ...MOCK_DISPLAYED_KINDS.map(([kind, label]) =>
          parameter(`${kind}.display`, label, "choice", {
            options: [
              { value: "detailed", label: "Detailliert" },
              { value: "simplified", label: "Vereinfacht" },
            ],
          }),
        ),
      ];
    case "overrideRule":
      return [
        name,
        { ...reference("criteriaSetRef", "Kriterien-Set", "criteriaSet"), optional: true },
        parameter("visibility", "Sichtbarkeit", "choice", {
          optional: true,
          options: [
            { value: "visible", label: "Sichtbar" },
            { value: "hidden", label: "Ausgeblendet" },
          ],
        }),
        pen("pen", "Stift", true),
        parameter("color", "Farbe", "color", { optional: true }),
        parameter("fill", "Füllung", "color", { optional: true }),
        { ...reference("lineTypeRef", "Linientyp", "lineType"), optional: true },
      ];
    case "layerCombination":
      return [
        name,
        parameter("layers", "Layer", "table", {
          columns: [
            reference("layerRef", "Layer", "layer"),
            parameter("visible", "Sichtbar", "switch"),
            parameter("locked", "Gesperrt", "switch"),
            parameter("wireframe", "Drahtmodell", "switch"),
            parameter("intersectionGroup", "Verschneidungsgruppe", "integer", {
              min: { value: 0, inclusive: true },
            }),
          ],
        }),
      ];
  }
}

/** A row of a table value: the settings of its cells, by column key. */
function mockRow(cells: Record<string, ParameterValue | null>): ParameterSetting[] {
  return Object.entries(cells).map(([key, value]) => ({ key, value }));
}

/**
 * The thicknesses of the layers of the Assembly `assemblyRef` in `attributes`, from the left
 * face of a wall and from the top of a slab; `null` if the project has no such Assembly.
 */
export function assemblyLayers(
  attributes: MockAttributes,
  assemblyRef: ParameterValue | null | undefined,
): number[] | null {
  const layers = attributes.assembly.find(({ id }) => id === assemblyRef)?.values.layers;
  return Array.isArray(layers)
    ? layers.map((row) => Number(row.find(({ key }) => key === "thickness")?.value ?? 0))
    : null;
}

/**
 * The key of the cell that the kernel gives each row of a table it reads, after the columns:
 * the position of the row, from 0. A row sent back with it keeps the fields it has beside its
 * columns (#168).
 */
const ROW = "row";

/** `values` of an entry as the kernel reads them: each row of a table with its position. */
export function withRowPositions(values: MockAttributeEntry["values"]): MockAttributeEntry["values"] {
  return Object.fromEntries(
    Object.entries(values).map(([key, value]) => [
      key,
      Array.isArray(value)
        ? value.map((row, position) => [...row, { key: ROW, value: position }])
        : value,
    ]),
  );
}

/**
 * `value` as the mock keeps it: the rows of a table without their position; the mock's rows
 * have no fields beside their columns to keep.
 */
export function withoutRowPositions(value: ParameterValue | null): ParameterValue | null {
  return Array.isArray(value) ? value.map((row) => row.filter(({ key }) => key !== ROW)) : value;
}

/**
 * The kernel's error for `setting` among the parameters `list` of `owner` (e.g. „a Layer“), in
 * its wording (`check_setting` in `object_parameters.rs`): an unknown key, no value where one is
 * needed, or a value of the wrong kind; `null` if it fits.
 */
export function mockSettingProblem(
  list: readonly ParameterDefinition[],
  { key, value }: ParameterSetting,
  owner: string,
): string | null {
  const parameter = list.find((candidate) => candidate.key === key);
  if (parameter === undefined) {
    return `${key} is no parameter of ${owner}`;
  }
  if (value === null) {
    return parameter.optional ? null : `${key} cannot be empty`;
  }
  switch (parameter.kind) {
    case "length":
    case "angle":
    case "number":
      if (typeof value === "number") {
        return null;
      }
      break;
    case "integer":
    case "pen":
      if (typeof value === "number" && Number.isInteger(value)) {
        return null;
      }
      break;
    case "choice":
      if (typeof value === "string") {
        const values = parameter.options.map((option) => option.value);
        return values.includes(value) ? null : `${key} takes one of ${values.join(", ")}`;
      }
      break;
    case "cadAttribute":
    case "storey":
    case "text":
    case "color":
      if (typeof value === "string") {
        return null;
      }
      break;
    case "switch":
      if (typeof value === "boolean") {
        return null;
      }
      break;
    case "criterionValue":
      if (typeof value === "number" || typeof value === "string") {
        return null;
      }
      break;
    case "table":
      if (Array.isArray(value)) {
        const cellOwner = `${key} of ${owner}`;
        for (const cell of value.flat()) {
          const position = cell.value;
          const problem =
            cell.key !== ROW
              ? mockSettingProblem(parameter.columns, cell, cellOwner)
              : typeof position === "number" && position >= 0 && Number.isInteger(position)
                ? null
                : `${ROW} of ${cellOwner} takes the position of a row, a whole number from 0`;
          if (problem !== null) {
            return problem;
          }
        }
        return null;
      }
      break;
  }
  const expected = {
    length: "a number",
    angle: "a number",
    number: "a number",
    integer: "a number",
    pen: "a pen number",
    switch: "on or off",
    table: "a list of rows",
    criterionValue: "a number or a text",
  }[parameter.kind as string];
  return `${key} takes ${expected ?? "a text"}`;
}

/**
 * The Pen Sets Formwerk supplies, like the kernel's „Standard“, „Graustufen“, „Entwurf“ and
 * „Umbau“ (#184, #327), each with the pens 1–255 (#185); only the pens 1, 2 and 9 have their own colour,
 * width and description, the others the colour of pen 1, 0.25 mm and none.
 */
const MOCK_SUPPLIED_PEN_SETS: readonly {
  readonly name: string;
  readonly values: MockAttributeEntry["values"];
}[] = [
  { name: "Standard", colors: ["#000000", "#000000", "#ffffff"] },
  { name: "Graustufen", colors: ["#000000", "#666666", "#ffffff"] },
  { name: "Entwurf", colors: ["#1d4ed8", "#15803d", "#ffffff"] },
  // The pens of „Standard“; the kernel's one also has `colorBy` `renovationStatus`, which a
  // new Pen Set from it does not copy, so it is not among these values (see
  // {@link MOCK_PEN_SET_COLORED_BY_RENOVATION_STATUS}).
  { name: "Umbau", colors: ["#000000", "#000000", "#ffffff"] },
].map(({ name, colors: [first, second, ninth] }) => {
  const own: Record<number, Record<string, ParameterValue | null>> = {
    1: { color: first, width: 0.13, description: "Kontur und Schraffur" },
    2: { color: second, width: 0.25, description: "Linie mittel" },
    9: { color: ninth, width: 0.1, description: "Hintergrund" },
  };
  return {
    name,
    values: {
      name,
      pens: Array.from({ length: 255 }, (_, index) =>
        mockRow({
          number: index + 1,
          ...(own[index + 1] ?? { color: first, width: 0.25, description: null }),
        }),
      ),
    },
  };
});

/** The names of the Surfaces of {@link MOCK_SURFACE_CATALOG}. */
const MOCK_CATALOG_NAMES = ["Sichtbeton glatt", "Lochblech verzinkt", "Glas klar"];

/**
 * The Oberflächen-Katalog Formwerk supplies (#189), read from the kernel's data, but with only
 * three of its 30 Surfaces: one with a texture, one with a texture with alpha, one without
 * texture.
 */
const MOCK_SURFACE_CATALOG: readonly {
  readonly name: string;
  readonly values: MockAttributeEntry["values"];
}[] = surfaceCatalog
  .filter(({ name }) => MOCK_CATALOG_NAMES.includes(name))
  .map((surface) => ({
    name: surface.name,
    values: {
      name: surface.name,
      color: surface.color,
      texture: surface.texture,
      "textureSize.0": surface.textureSize[0],
      "textureSize.1": surface.textureSize[1],
      textureAlpha: "textureAlpha" in surface ? (surface.textureAlpha ?? false) : false,
      roughness: surface.roughness,
      metalness: surface.metalness,
      transparency: surface.transparency,
    },
  }));

/**
 * The key and the value of the marker of a Pen Set that colours the floor plan by the
 * Renovation Status instead of by its pens (#327), which only the supplied „Umbau“ of a new
 * project has; a project given to the mock names it in the values of its entry.
 */
export const MOCK_PEN_SET_COLORED_BY_RENOVATION_STATUS = {
  colorBy: "renovationStatus",
} as const;

/** The Pen Sets of a new project, like the core: all supplied ones, „Umbau“ with its marker. */
export const MOCK_NEW_PROJECT_PEN_SETS: readonly MockAttributeEntry[] = MOCK_SUPPLIED_PEN_SETS.map(
  ({ name, values }, index) => ({
    id: `pen-set-${String(index + 1).padStart(3, "0")}`,
    values:
      name === "Umbau" ? { ...values, ...MOCK_PEN_SET_COLORED_BY_RENOVATION_STATUS } : values,
  }),
);

/**
 * Whether the Pen Set with the values `values` colours the floor plan by the Renovation
 * Status (#327): it has the marker {@link MOCK_PEN_SET_COLORED_BY_RENOVATION_STATUS}.
 */
export function colorsByRenovationStatus(values: MockAttributeEntry["values"]): boolean {
  return values.colorBy === MOCK_PEN_SET_COLORED_BY_RENOVATION_STATUS.colorBy;
}

/** The entries the mock supplies per kind: Pen Sets (#184) and the Oberflächen-Katalog (#189). */
export const MOCK_SUPPLIED: Partial<Record<CadAttributeKind, typeof MOCK_SUPPLIED_PEN_SETS>> = {
  penSet: MOCK_SUPPLIED_PEN_SETS,
  surface: MOCK_SURFACE_CATALOG,
};

/**
 * The value the field `key` of an entry of `kind` has while the entry does not name it, like
 * the kernel's, e.g. a Layer's `wireframe` or `locked` (open, #171) or a Surface's
 * `textureAlpha`, `false`, a Layer's `intersectionGroup`, 1 (#173); `null`: none.
 */
export function mockStandardAttributeValue(kind: CadAttributeKind, key: string): ParameterValue | null {
  switch (`${kind}.${key}`) {
    case "layer.wireframe":
    case "layer.locked":
    case "surface.textureAlpha":
      return false;
    case "renovationFilter.existing.visible":
    case "renovationFilter.demolish.visible":
    case "renovationFilter.new.visible":
    case "modelViewOptions.hatches":
      return true;
    case "modelViewOptions.assemblies":
      return "full";
    case "modelViewOptions.window.display":
    case "modelViewOptions.door.display":
    case "modelViewOptions.stair.display":
      return "detailed";
    case "layer.intersectionGroup":
      return 1;
    case "lineType.scale":
      return "paper";
    default:
      // Without `useWith` an entry is for every use (#181).
      return key.startsWith("useWith.") && kind in MOCK_USES ? true : null;
  }
}

/**
 * The uses of a Hatch Pattern and of an Assembly with the labels of their switches, like the
 * kernel's `useWith` (#181); the mock keeps them as switches `useWith.<use>`.
 */
const MOCK_USES: Partial<Record<CadAttributeKind, readonly (readonly [string, string])[]>> = {
  hatchPattern: [
    ["drafting", "Zeichnungsschraffur"],
    ["cut", "Schnittschraffur"],
    ["cover", "Deckschraffur"],
  ],
  assembly: [
    ["wall", "Wand"],
    ["slab", "Decke"],
    ["roof", "Dach"],
  ],
};

/** Whether `entry` is for the use `use`: its switch `useWith.<use>` is not off (#181). */
export function isMockUsedWith(entry: MockAttributeEntry, use: string): boolean {
  return entry.values[`useWith.${use}`] !== false;
}

/** The values a new entry of `kind` starts with, like the kernel's. */
export function mockNewAttributeValues(
  kind: CadAttributeKind,
  attributes: MockAttributes,
): Record<string, ParameterValue | null> {
  const first = (of: CadAttributeKind) => attributes[of][0]?.id ?? null;
  switch (kind) {
    case "layer":
      return { name: "Neuer Layer", visible: true, wireframe: false, intersectionGroup: 1, locked: false };
    case "penSet":
      return { name: "Neues Stiftset", pens: MOCK_SUPPLIED_PEN_SETS[0].values.pens };
    case "hatchPattern":
      return {
        name: "Neues Muster",
        kind: "solid",
        lines: null,
        scale: "paper",
        foregroundPen: 1,
        backgroundPen: null,
        opacity: 100,
      };
    case "surface":
      return {
        name: "Neue Oberfläche",
        color: "#cccccc",
        texture: null,
        "textureSize.0": 1,
        "textureSize.1": 1,
        roughness: 0.5,
        metalness: 0,
        transparency: 0,
      };
    case "buildingMaterial":
      return {
        name: "Neuer Baustoff",
        // The first Hatch Pattern for the cut (#181).
        cutHatchRef:
          attributes.hatchPattern.find((entry) => isMockUsedWith(entry, "cut"))?.id ?? null,
        cutForegroundPen: 1,
        cutBackgroundPen: null,
        surfaceRef: first("surface"),
        priority: 500,
      };
    case "assembly": {
      const material = first("buildingMaterial");
      return {
        name: "Neuer Aufbau",
        layers:
          material === null ? [] : [mockRow({ materialRef: material, thickness: 0.2, kind: "core" })],
      };
    }
    case "lineType":
      return { name: "Neuer Linientyp", kind: "solid", dashes: null, scale: "paper" };
    case "criteriaSet":
      return { name: "Neues Kriterien-Set", criteria: [] };
    case "layerCombination":
      return { name: "Neue Layer-Kombination", layers: mockLayerStates(attributes) };
    // With their code and values, see `mockNewKindValues` (#344).
    case "windowType":
      return { name: "Neuer Fenstertyp" };
    case "doorType":
      return { name: "Neuer Türtyp" };
    case "renovationFilter":
      return {
        name: "Neuer Umbau-Filter",
        ...Object.fromEntries(MOCK_FILTERED_STATUSES.map(([status]) => [`${status}.visible`, true])),
      };
    case "modelViewOptions":
      return {
        name: "Neue Modellansichtsoptionen",
        hatches: true,
        assemblies: "full",
        ...Object.fromEntries(MOCK_DISPLAYED_KINDS.map(([kind]) => [`${kind}.display`, "detailed"])),
      };
    case "overrideRule":
      return { name: "Neue Override-Regel", criteriaSetRef: first("criteriaSet") };
  }
}

/**
 * The rows of a new Layer Combination, like the kernel's: the state of every Layer of
 * `attributes`, its ID and its four values, the standard value where it names none (#176).
 */
function mockLayerStates(attributes: MockAttributes): ParameterSetting[][] {
  return attributes.layer.map((layer) => [
    { key: "layerRef", value: layer.id },
    ...["visible", "locked", "wireframe", "intersectionGroup"].map((key) => ({
      key,
      value: layer.values[key] ?? mockStandardAttributeValue("layer", key),
    })),
  ]);
}

/**
 * The CAD Attributes of a project the mock was given: its Layers, a Pen Set „Standard“, two
 * Hatch Patterns, two Surfaces with supplied textures as in the standard set of the Project
 * Kernel, its materials and its Assemblies.
 */
export const MOCK_ATTRIBUTES: MockAttributes = {
  layer: MOCK_LAYERS.map(({ value, label }) => ({
    id: value,
    values: { name: label, visible: true },
  })),
  penSet: [{ id: "pen-set-001", values: MOCK_SUPPLIED_PEN_SETS[0].values }],
  hatchPattern: [
    {
      id: "hatch-001",
      values: {
        name: "Vollfläche schwarz",
        kind: "solid",
        lines: null,
        scale: "paper",
        foregroundPen: 1,
        backgroundPen: null,
        opacity: 100,
      },
    },
    {
      id: "hatch-002",
      values: {
        name: "Schraffur 45°",
        kind: "lines",
        lines: [mockRow({ angle: 45, spacing: 2, offset: 0 })],
        scale: "paper",
        foregroundPen: 1,
        backgroundPen: 9,
        opacity: 100,
      },
    },
  ],
  surface: [
    { id: "surface-001", name: "Beton", color: "#a6a6a6", texture: "builtin:beton", size: [1, 1] },
    {
      id: "surface-002",
      name: "Mauerwerk",
      color: "#b5651d",
      texture: "builtin:ziegel",
      size: [0.5, 0.25],
    },
  ].map(({ id, name, color, texture, size: [width, height] }) => ({
    id,
    values: {
      name,
      color,
      texture,
      "textureSize.0": width,
      "textureSize.1": height,
      roughness: 0.9,
      metalness: 0,
      transparency: 0,
    },
  })),
  buildingMaterial: MOCK_MATERIALS.map(({ value, label }, index) => ({
    id: value,
    values: {
      name: label,
      cutHatchRef: "hatch-002",
      cutForegroundPen: 1,
      cutBackgroundPen: 9,
      surfaceRef: index === 0 ? "surface-001" : "surface-002",
      priority: index === 0 ? 900 : 800,
    },
  })),
  assembly: MOCK_ASSEMBLIES.map(({ value, label, layers }) => ({
    id: value,
    values: {
      name: label,
      // The thickest layer is the core, of the second material; the others finishes of the
      // first.
      layers: layers.map((thickness) => {
        const core = thickness === Math.max(...layers);
        return mockRow({
          materialRef: core ? "material-002" : "material-001",
          thickness,
          kind: core ? "core" : "finish",
        });
      }),
    },
  })),
  lineType: MOCK_LINE_TYPES.map(({ value, label, dashes }) => ({
    id: value,
    values: {
      name: label,
      kind: dashes.length === 0 ? "solid" : "dashed",
      dashes: dashes.length === 0 ? null : dashes.map(([dash, gap]) => mockRow({ dash, gap })),
      scale: "paper",
    },
  })),
  // Like a project without `cad/criteria.json`.
  criteriaSet: [],
  // Like a project without `cad/layer-combinations.json` (#176).
  layerCombination: [],
  // Like a project without `cad/window-types.json` and `cad/door-types.json` (#344).
  windowType: [],
  doorType: [],
  // Like a project without `cad/renovation-filters.json`: the first three supplied Umbau-Filters,
  // which only say what is shown (#587).
  renovationFilter: renovationFilters.slice(0, 3).map((filter, index) => ({
    id: `renovation-filter-${String(index + 1).padStart(3, "0")}`,
    values: {
      name: filter.name,
      ...Object.fromEntries(
        MOCK_FILTERED_STATUSES.map(([status]) => [`${status}.visible`, filter[status].visible]),
      ),
    },
  })),
  // The supplied Modellansichtsoptionen of a new project (#588), likewise.
  modelViewOptions: modelViewOptions.map((entry, index) => ({
    id: `model-view-options-${String(index + 1).padStart(3, "0")}`,
    values: {
      name: entry.name,
      hatches: entry.hatches,
      assemblies: entry.assemblies,
      ...Object.fromEntries(
        MOCK_DISPLAYED_KINDS.map(([kind]) => [`${kind}.display`, entry[kind].display]),
      ),
    },
  })),
  // Like a project without `cad/override-rules.json` (#590).
  overrideRule: [],
};

/**
 * The errors with which the kernel's validation blocks `attributes`: a priority outside 0 to
 * 999, an Assembly without a layer, no Pen Set, a pen number used twice, a criterion of a
 * Criteria Set that does not fit, an intersection group of a Layer that is no whole number of
 * at least 0, a Layer Combination naming a Layer twice, an Override-Regel with a look that does
 * not fit.
 */
export function mockAttributeErrors(attributes: MockAttributes): ProjectDiagnostic[] {
  const errors: ProjectDiagnostic[] = [...mockLayerCombinationErrors(attributes)];
  const error = (kind: CadAttributeKind, entityId: string, message: string) =>
    errors.push({
      severity: "error",
      entityId,
      recordPath: mockRecordPath(kind),
      message,
    });
  for (const entry of attributes.buildingMaterial) {
    const priority = entry.values.priority;
    if (typeof priority !== "number" || priority < 0 || priority > 999) {
      error(
        "buildingMaterial",
        entry.id,
        `Building Material ${entry.id} priority must be an integer from 0 to 999`,
      );
    }
  }
  for (const entry of attributes.assembly) {
    const layers = entry.values.layers;
    if (!Array.isArray(layers) || layers.length === 0) {
      error("assembly", entry.id, `Assembly ${entry.id} layers must contain at least one layer`);
    }
  }
  if (attributes.penSet.length === 0) {
    errors.push({
      severity: "error",
      entityId: null,
      recordPath: "cad/pen-sets.json",
      message: "cad/pen-sets.json must contain at least one Pen Set",
    });
  }
  for (const entry of attributes.penSet) {
    const pens = Array.isArray(entry.values.pens) ? entry.values.pens : [];
    const seen = new Set<unknown>();
    for (const pen of pens) {
      const number = pen.find((cell) => cell.key === "number")?.value;
      if (seen.has(number)) {
        error("penSet", entry.id, `Pen Set ${entry.id} pen number ${String(number)} is used twice`);
      }
      seen.add(number);
    }
  }
  if (attributes.renovationFilter.length === 0) {
    errors.push({
      severity: "error",
      entityId: null,
      recordPath: "cad/renovation-filters.json",
      message: "cad/renovation-filters.json must contain at least one Renovation Filter",
    });
  }
  if (attributes.modelViewOptions.length === 0) {
    errors.push({
      severity: "error",
      entityId: null,
      recordPath: "cad/model-view-options.json",
      message: "cad/model-view-options.json must contain at least one Model View Options",
    });
  }
  for (const entry of attributes.criteriaSet) {
    const rows = Array.isArray(entry.values.criteria) ? entry.values.criteria : [];
    for (const [index, row] of rows.entries()) {
      const cell = (key: string) => row.find((setting) => setting.key === key)?.value ?? null;
      const value = cell("value");
      const problem =
        value === null || typeof value === "number" || typeof value === "string"
          ? criterionProblem({ field: String(cell("field")), operator: String(cell("operator")), value })
          : "the value needs to be a number or a text";
      if (problem !== null) {
        error(
          "criteriaSet",
          entry.id,
          `Criteria Set ${entry.id} criterion ${index + 1}: ${problem}`,
        );
      }
    }
  }
  for (const entry of attributes.layer) {
    if (typeof entry.values.visible !== "boolean") {
      error("layer", entry.id, `Layer ${entry.id} visible must be true or false`);
    }
    const group = entry.values.intersectionGroup;
    const whole = typeof group === "number" && Number.isInteger(group) && group >= 0;
    if (group !== undefined && !whole) {
      error(
        "layer",
        entry.id,
        `Layer ${entry.id} intersectionGroup must be a whole number of at least 0`,
      );
    }
    const folder = entry.values.folder;
    const path =
      typeof folder === "string" &&
      (folder === "" || folder.split("/").every((part) => part.trim() !== ""));
    if (folder !== undefined && folder !== null && !path) {
      error("layer", entry.id, `Layer ${entry.id} folder must be a path like "Tragwerk/Wände"`);
    }
  }
  errors.push(...overrideRuleErrors(attributes));
  errors.push(...mockUseWithErrors(attributes));
  return errors;
}

/**
 * The errors of „Verwenden mit“ in `attributes`, like the kernel's (#181): a Hatch Pattern
 * or Assembly without any use, a Building Material whose cut fill is not for the cut.
 */
function mockUseWithErrors(attributes: MockAttributes): ProjectDiagnostic[] {
  const errors: ProjectDiagnostic[] = [];
  const error = (kind: CadAttributeKind, entityId: string, message: string) =>
    errors.push({ severity: "error", entityId, recordPath: mockRecordPath(kind), message });
  for (const { kind, label } of MOCK_ATTRIBUTE_KINDS) {
    const uses = (MOCK_USES[kind] ?? []).map(([use]) => use);
    for (const entry of uses.length === 0 ? [] : attributes[kind]) {
      if (uses.every((use) => !isMockUsedWith(entry, use))) {
        const message = `${label} ${entry.id} useWith must name at least one of`;
        error(kind, entry.id, `${message} ${uses.join(", ")}`);
      }
    }
  }
  for (const entry of attributes.buildingMaterial) {
    const hatch = attributes.hatchPattern.find(({ id }) => id === entry.values.cutHatchRef);
    if (hatch !== undefined && !isMockUsedWith(hatch, "cut")) {
      error(
        "buildingMaterial",
        entry.id,
        `Building Material ${entry.id} cutHatchRef ${hatch.id} is no Hatch Pattern used with cut`,
      );
    }
  }
  return errors;
}

/** The kernel's error for each Layer a Layer Combination of `attributes` names again (#176). */
function mockLayerCombinationErrors(attributes: MockAttributes): ProjectDiagnostic[] {
  return attributes.layerCombination.flatMap((entry) => {
    const rows = Array.isArray(entry.values.layers) ? entry.values.layers : [];
    const named = new Set<unknown>();
    return rows.flatMap((row, index) => {
      const layer = row.find((cell) => cell.key === "layerRef")?.value;
      const twice = named.has(layer);
      named.add(layer);
      return twice
        ? [
            {
              severity: "error" as const,
              entityId: entry.id,
              recordPath: "cad/layer-combinations.json",
              message: `Layer Combination ${entry.id} layer ${index + 1} layerRef names Layer ${String(layer)} a second time`,
            },
          ]
        : [];
    });
  });
}

/** A status of a supplied Umbau-Filter in the kernel's data; the Line Type by its name. */
interface SuppliedStatus {
  readonly visible: boolean;
  readonly color?: string;
  readonly lineType?: string;
}

/** The Umbau-Filters of a new project (#586, #587), read from the kernel's data. */
export const MOCK_SUPPLIED_RENOVATION_FILTERS: MockAttributes["renovationFilter"] =
  renovationFilters.map((filter, index) => ({
    id: `renovation-filter-${String(index + 1).padStart(3, "0")}`,
    values: {
      name: filter.name,
      ...Object.fromEntries(
        MOCK_FILTERED_STATUSES.flatMap(([status]) => {
          const { visible, color, lineType }: SuppliedStatus = filter[status];
          const lineTypeRef = MOCK_LINE_TYPES.find(({ label }) => label === lineType)?.value;
          return [
            [`${status}.visible`, visible],
            ...(color === undefined ? [] : [[`${status}.color`, color]]),
            ...(lineTypeRef === undefined ? [] : [[`${status}.lineTypeRef`, lineTypeRef]]),
          ];
        }),
      ),
    },
  }));
