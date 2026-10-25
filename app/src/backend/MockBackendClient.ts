import type {
  AiAccess,
  AllStoreysScene,
  BackendClient,
  CadAttributeEdit,
  CadAttributeKind,
  CadAttributeList,
  ChangeEntry,
  ComponentEntry,
  ChangeResult,
  CornerMove,
  Criterion,
  ErrorMessage,
  ModelCommit,
  NewWall,
  ObjectParameter,
  ObjectTransform,
  ParameterDefinition,
  ParameterSetting,
  ParameterValue,
  ProjectDiagnostic,
  ProjectSettings,
  ProjectState,
  ProjectStorey,
  ProjectUnits,
  RecentProject,
  Result,
  SceneMesh,
  SceneSurface,
  SceneWall,
  StoreyEntry,
  StoreyScene,
  Transformation,
  WallAdjust,
  WallChain,
  WallEnd,
  WallCurve,
  WallEndRef,
  WallSplit,
  WallTrim,
} from "./BackendClient";
// The data the kernel supplies, read as it is, so that the mock does not copy it.
import lineTypes from "../../../crates/project-kernel/data/line-types.json";
import surfaceCatalog from "../../../crates/project-kernel/data/surface-catalog.json";
import {
  COLLINEAR_TOLERANCE,
  WALL_ENDS,
  alongAndAcross,
  arcAngleThrough,
  axisArc,
  axisLength,
  axisPoint,
  endIndex,
  footprint,
  leftAtEnds,
  lineCrossing,
  onLineOfAxis,
  roundCoordinate,
  roundedPoint,
  type PlanPoint,
} from "../plan/WallPlan";
import { lineCuts, wallParts } from "../plan/LineCuts";
import { mockComponentList, mockLockedForAi, withAiAccess } from "./MockComponents";
import type {
  AiDecision,
  AiOpenSet,
  AiOrder,
  AiOrderAttachments,
  AiOrderEnded,
} from "./BackendClient";
import type { AiLockAnswer } from "./BackendClient";
import type { AiAccount, AiKeyCheck } from "./BackendClient";
import type { AiChatRecord, AiProviderInfo } from "./BackendClient";
import type { AiPriceList, AiUsage } from "./BackendClient";
import { MockAi, type MockAiState } from "./MockAi";
import { adjustedWalls, nearerEnd } from "../plan/WallAdjust";
import { offsetAxes } from "../plan/WallOffset";
import {
  isIdentity,
  timesOver,
  transformedPoint,
  transformWording,
} from "../plan/Transformation";
import { trimmedPart, type TrimCut } from "../plan/WallTrim";

/** What the mock starts with; whatever is left out starts empty. */
export interface MockBackendState {
  recentProjects?: RecentProject[];
  /** The folders on disk by their path; every other folder does not exist. */
  folders?: Record<string, MockFolder>;
  /**
   * The native folder dialog: gets the title and answers with a folder, or `null` like a
   * cancelled dialog. Without it, every dialog is cancelled.
   */
  folderDialog?: (title: string) => string | null;
  /**
   * The settings for the author of a Model Commit that the Git configuration lacks, e.g.
   * `["user.email"]`; left out, the configuration names the author.
   */
  missingAuthorSettings?: string[];
  /**
   * The Werkzeug-Voreinstellungen saved in the user-local folder, per tool (`wall`) and
   * parameter key; what is left out has its standard value.
   */
  toolPresets?: Record<string, Record<string, ParameterValue | null>>;
  /**
   * The CAD Attributes an opened project has, by kind, in place of the mock's (e.g. Layers
   * in folders for the panel „Ebenen“, #174); a kind left out has the mock's.
   */
  attributes?: Partial<Record<CadAttributeKind, readonly MockAttributeEntry[]>>;
  /** The answers of the AI (#217), see {@link MockAi}; left out, there is no provider. */
  ai?: MockAiState;
}

/**
 * A folder on disk: a Formwerk project with the state the core would load from it, or a
 * folder that is no Formwerk project, with the names of the files in it (none: an empty
 * folder). `workingChanges` says whether the project changed since its last Model Commit
 * (or was never committed); left out, there is nothing to commit.
 */
export type MockFolder =
  | {
      project: ProjectState;
      workingChanges?: boolean;
      /**
       * The Bauteil-Liste the core gives for the project (`componentList`, #224), with windows,
       * doors and names; left out, the walls of its scenes.
       */
      components?: ComponentEntry[];
    }
  | { files: string[] };

/** Longest list of recently used projects, as in the core. */
const MAX_RECENT_PROJECTS = 10;

/** Most Undo Steps kept, as in the core; with one more, the oldest falls out. */
const MAX_UNDO_STEPS = 100;

/** The core's error for a call that needs an open project, without one. */
const NO_OPEN_PROJECT = "Es ist kein Projekt geöffnet.";

/** The open project of the mock: its folder and the state in it. */
interface OpenProject {
  folder: string;
  project: ProjectState;
  workingChanges?: boolean;
  components?: ComponentEntry[];
}

/** An Undo Step of the mock: the name of the change and the project state around it. */
interface MockUndoStep {
  name: string;
  before: ProjectState;
  after: ProjectState;
  /** For „Einstellungen ändern“: the parameter values the mock keeps, before and after. */
  parameters?: { before: Map<string, MockWallParameters>; after: Map<string, MockWallParameters> };
  /** For „Projekt-Einstellungen ändern“: the project info the mock keeps, before and after. */
  projectInfo?: { before: MockProjectInfo; after: MockProjectInfo };
  /** For „Attribute ändern“: the CAD Attributes the mock keeps, before and after. */
  attributes?: { before: MockAttributes; after: MockAttributes };
  /** For „AI Access ändern“: the components locked for the AI, before and after. */
  lockedForAi?: { before: ReadonlySet<string>; after: ReadonlySet<string> };
}

/** An entry of a CAD Attribute in the mock: its ID and its values by parameter key. */
export interface MockAttributeEntry {
  readonly id: string;
  readonly values: Readonly<Record<string, ParameterValue | null>>;
}

/** The CAD Attributes of the open project in the mock, by kind. */
type MockAttributes = Readonly<Record<CadAttributeKind, readonly MockAttributeEntry[]>>;

/**
 * The Project Settings the project state does not hold (name and units it does), by key of
 * {@link MOCK_PROJECT_SETTINGS_PARAMETERS}.
 */
type MockProjectInfo = Readonly<Record<string, ParameterValue | null>>;

/** The project info of a project the mock was given: no address, no client, ±0.00 at 0 m. */
const NO_PROJECT_INFO: MockProjectInfo = {
  "projectInfo.address": null,
  "projectInfo.client": null,
  referenceElevation: 0,
};

/** The parameter values of a wall in the mock, by key of {@link MOCK_WALL_PARAMETERS}. */
type MockWallParameters = Record<string, ParameterValue | null>;

/** The Layers of the mock's projects, as options. */
const MOCK_LAYERS = [{ value: "layer-001", label: "Wand" }];

/** The Building Materials of the mock's projects, as options. */
const MOCK_MATERIALS = [
  { value: "material-001", label: "Beton" },
  { value: "material-002", label: "Mauerwerk" },
];

/**
 * The Assemblies of the mock's projects, as options, with their total thickness and the
 * thicknesses of their layers from the left face.
 */
const MOCK_ASSEMBLIES = [
  {
    value: "assembly-001",
    label: "Außenwand verputzt",
    thickness: 0.365,
    layers: [0.015, 0.3, 0.05],
  },
  { value: "assembly-002", label: "Innenwand", thickness: 0.145, layers: [0.015, 0.115, 0.015] },
];

/**
 * The Line Types of the mock's projects, as options, with their dashes and gaps in mm on
 * paper (none for a solid one): the standard set of the kernel, read from its data, with the
 * IDs a new project gives them.
 */
const MOCK_LINE_TYPES: readonly {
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
const MOCK_HATCH_ORIENTATIONS = [
  { value: "global", label: "Global" },
  { value: "element", label: "Am Element" },
];

/** Each kind of CAD Attribute with its ID prefix and its label in the kernel's messages. */
const MOCK_ATTRIBUTE_KINDS: readonly { kind: CadAttributeKind; prefix: string; label: string }[] =
  [
    { kind: "layer", prefix: "layer", label: "Layer" },
    { kind: "penSet", prefix: "pen-set", label: "Pen Set" },
    { kind: "hatchPattern", prefix: "hatch", label: "Hatch Pattern" },
    { kind: "surface", prefix: "surface", label: "Surface" },
    { kind: "buildingMaterial", prefix: "material", label: "Building Material" },
    { kind: "assembly", prefix: "assembly", label: "Assembly" },
    { kind: "lineType", prefix: "line-type", label: "Line Type" },
    { kind: "criteriaSet", prefix: "criteria", label: "Criteria Set" },
    { kind: "layerCombination", prefix: "layer-combination", label: "Layer Combination" },
  ];

/**
 * The parameter list of an entry of `kind`, as the kernel describes it, with the entries of
 * `attributes` as the options of the fields that reference them.
 */
function mockAttributeParameters(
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
            pen("boundaryPen", "Stift der Schichtlinie", true),
            {
              ...reference("boundaryLineTypeRef", "Linientyp der Schichtlinie", "lineType"),
              optional: true,
            },
            pen("endPen", "Stift der Endlinie", true),
            {
              ...reference("endLineTypeRef", "Linientyp der Endlinie", "lineType"),
              optional: true,
            },
            // The orientation of the layer's cut hatch (#195): empty for global.
            parameter("hatchOrientation", "Ausrichtung der Schnittschraffur", "choice", {
              optional: true,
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
 * The key of the cell that the kernel gives each row of a table it reads, after the columns:
 * the position of the row, from 0. A row sent back with it keeps the fields it has beside its
 * columns (#168).
 */
const ROW = "row";

/** `values` of an entry as the kernel reads them: each row of a table with its position. */
function withRowPositions(values: MockAttributeEntry["values"]): MockAttributeEntry["values"] {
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
function withoutRowPositions(value: ParameterValue | null): ParameterValue | null {
  return Array.isArray(value) ? value.map((row) => row.filter(({ key }) => key !== ROW)) : value;
}

/**
 * The Pen Sets Formwerk supplies, like the kernel's „Standard“, „Graustufen“ and „Entwurf“
 * (#184), each with the pens 1–255 (#185); only the pens 1, 2 and 9 have their own colour,
 * width and description, the others the colour of pen 1, 0.25 mm and none.
 */
const MOCK_SUPPLIED_PEN_SETS: readonly {
  readonly name: string;
  readonly values: MockAttributeEntry["values"];
}[] = [
  { name: "Standard", colors: ["#000000", "#000000", "#ffffff"] },
  { name: "Graustufen", colors: ["#000000", "#666666", "#ffffff"] },
  { name: "Entwurf", colors: ["#1d4ed8", "#15803d", "#ffffff"] },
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

/** The entries the mock supplies per kind: Pen Sets (#184) and the Oberflächen-Katalog (#189). */
const MOCK_SUPPLIED: Partial<Record<CadAttributeKind, typeof MOCK_SUPPLIED_PEN_SETS>> = {
  penSet: MOCK_SUPPLIED_PEN_SETS,
  surface: MOCK_SURFACE_CATALOG,
};

/**
 * The value the field `key` of an entry of `kind` has while the entry does not name it, like
 * the kernel's, e.g. a Layer's `wireframe` or `locked` (open, #171) or a Surface's
 * `textureAlpha`, `false`, a Layer's `intersectionGroup`, 1 (#173); `null`: none.
 */
function mockStandardAttributeValue(kind: CadAttributeKind, key: string): ParameterValue | null {
  switch (`${kind}.${key}`) {
    case "layer.wireframe":
    case "layer.locked":
    case "surface.textureAlpha":
      return false;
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
function isMockUsedWith(entry: MockAttributeEntry, use: string): boolean {
  return entry.values[`useWith.${use}`] !== false;
}

/** The values a new entry of `kind` starts with, like the kernel's. */
function mockNewAttributeValues(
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
const MOCK_ATTRIBUTES: MockAttributes = {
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
};

/**
 * The errors with which the kernel's validation blocks `attributes`: a priority outside 0 to
 * 999, an Assembly without a layer, no Pen Set, a pen number used twice, a criterion of a
 * Criteria Set that does not fit, an intersection group of a Layer that is no whole number of
 * at least 0, a Layer Combination naming a Layer twice.
 */
function mockAttributeErrors(attributes: MockAttributes): ProjectDiagnostic[] {
  const errors: ProjectDiagnostic[] = [...mockLayerCombinationErrors(attributes)];
  const error = (kind: CadAttributeKind, entityId: string, message: string) =>
    errors.push({
      severity: "error",
      entityId,
      recordPath: `cad/${kind}.json`,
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
    errors.push({ severity: "error", entityId, recordPath: `cad/${kind}.json`, message });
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

/** The sides of a wall with a Surface of their own (#187) and their labels, as in the core. */
const MOCK_WALL_SIDES = [
  ["left", "Links"],
  ["right", "Rechts"],
  ["start", "Anfang"],
  ["end", "Ende"],
  ["top", "Oben"],
  ["bottom", "Unten"],
] as const;

/** The parameter list of the wall, as the kernel describes it, with the mock's attributes. */
const MOCK_WALL_PARAMETERS: ParameterDefinition[] = (() => {
  const positive = { value: 0, inclusive: false };
  const onlyWith = (structure: string) => ({
    key: "structure",
    values: [structure],
    negated: false,
  });
  // Without a Top Storey the wall has a height of its own, with one an offset at the top.
  const unbound = (negated: boolean) => ({ key: "topStorey", values: [null], negated });
  const separately = (negated: boolean) => ({
    key: "separateSides",
    values: [true],
    negated,
  });
  const onlyWithSide = (side: string) => ({
    key: "referenceSide",
    values: [side],
    negated: false,
  });
  const parameter = (
    key: string,
    label: string,
    group: ParameterDefinition["group"],
    kind: ParameterDefinition["kind"],
    more: Partial<ParameterDefinition> = {},
  ): ParameterDefinition => ({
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
  });
  return [
    parameter("height", "Höhe", "geometry", "length", {
      min: positive,
      condition: unbound(false),
    }),
    parameter("referenceSide", "Bezugsseite", "geometry", "choice", {
      options: [
        { value: "left", label: "Links" },
        { value: "center", label: "Mitte" },
        { value: "right", label: "Rechts" },
        { value: "layer", label: "Schicht" },
        { value: "free", label: "Frei" },
      ],
    }),
    parameter("referenceLayerBoundary", "Schichtgrenze", "geometry", "integer", {
      min: { value: 1, inclusive: true },
      condition: onlyWithSide("layer"),
    }),
    parameter("referenceOffset", "Abstand ab links", "geometry", "length", {
      min: { value: 0, inclusive: true },
      condition: onlyWithSide("free"),
    }),
    parameter("arcAngle", "Bogenwinkel", "geometry", "angle", {
      min: { value: -360, inclusive: false },
      max: { value: 360, inclusive: false },
    }),
    parameter("inclination", "Neigung", "geometry", "angle", {
      min: { value: -90, inclusive: false },
      max: { value: 90, inclusive: false },
    }),
    parameter("baseOffset", "Versatz", "storeys", "length"),
    // The options are the Storeys of the open project (see `parameterList`).
    parameter("topStorey", "Oberes Geschoss", "storeys", "storey", { optional: true }),
    parameter("topOffset", "Versatz oben", "storeys", "length", {
      optional: true,
      condition: unbound(true),
    }),
    parameter("structure", "Dicke oder Aufbau", "structure", "choice", {
      options: [
        { value: "thickness", label: "Dicke" },
        { value: "assembly", label: "Aufbau" },
      ],
    }),
    parameter("thickness", "Dicke", "structure", "length", {
      min: positive,
      condition: onlyWith("thickness"),
    }),
    parameter("materialRef", "Baustoff", "structure", "cadAttribute", {
      attributeKind: "buildingMaterial",
      options: MOCK_MATERIALS,
      optional: true,
      condition: onlyWith("thickness"),
    }),
    parameter("assemblyRef", "Aufbau", "structure", "cadAttribute", {
      attributeKind: "assembly",
      options: MOCK_ASSEMBLIES.map(({ value, label }) => ({ value, label })),
      condition: onlyWith("assembly"),
    }),
    parameter("layerRef", "Layer", "display", "cadAttribute", {
      attributeKind: "layer",
      options: MOCK_LAYERS,
    }),
    // Only with thickness: with an Assembly each layer has its own (#195).
    parameter("hatchOrientation", "Ausrichtung der Schnittschraffur", "display", "choice", {
      options: MOCK_HATCH_ORIENTATIONS,
      condition: onlyWith("thickness"),
    }),
    // None is pen 1 and solid, as in the record (#178).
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
    // None takes those of each layer of the Assembly (#180).
    parameter("boundaryPen", "Stift der Schichtlinien", "display", "pen", {
      optional: true,
      min: { value: 1, inclusive: true },
      max: { value: 255, inclusive: true },
    }),
    parameter("boundaryLineTypeRef", "Linientyp der Schichtlinien", "display", "cadAttribute", {
      attributeKind: "lineType",
      options: MOCK_LINE_TYPES.map(({ value, label }) => ({ value, label })),
      optional: true,
    }),
    // The options are the Surfaces of the open project (see `parameterList`). „Alle Seiten“
    // while „Seiten einzeln“ is off, the sides while it is on (#196).
    parameter("surface", "Alle Seiten", "surfaces", "cadAttribute", {
      attributeKind: "surface",
      optional: true,
      condition: separately(true),
    }),
    parameter("separateSides", "Seiten einzeln", "surfaces", "switch"),
    ...MOCK_WALL_SIDES.map(([side, label]) =>
      parameter(`sideSurfaces.${side}`, label, "surfaces", "cadAttribute", {
        attributeKind: "surface",
        optional: true,
        condition: separately(false),
      }),
    ),
  ];
})();

/** The standard values of the Werkzeug-Voreinstellungen of the wall, as in the core. */
const MOCK_WALL_PRESETS: MockWallParameters = {
  height: 2.8,
  referenceSide: "center",
  arcAngle: 0,
  inclination: 0,
  baseOffset: 0,
  structure: "thickness",
  thickness: 0.24,
  materialRef: null,
  assemblyRef: null,
  layerRef: MOCK_LAYERS[0].value,
  hatchOrientation: "global",
  separateSides: false,
};

/**
 * The values of a new wall from `parameters`, like the core: a Layer missing among `layers`
 * (the Layers of the mock) falls back to the first of them, an Assembly or Building Material
 * the mock lacks falls back too, and `notice` says so in the core's words.
 */
function newWallValues(
  parameters: readonly ParameterSetting[],
  layers: readonly { value: string; label: string }[] = MOCK_LAYERS,
): {
  values: MockWallParameters;
  notice: string | null;
} {
  const values: MockWallParameters = {};
  for (const { key, value } of parameters) {
    values[key] = value;
  }
  const notices: string[] = [];
  const missing = (options: readonly { value: string }[], key: string) =>
    typeof values[key] === "string" && !options.some(({ value }) => value === values[key]);
  for (const { key } of parameters) {
    if (key === "assemblyRef" && missing(MOCK_ASSEMBLIES, key)) {
      notices.push(
        `Den Aufbau „${String(values[key])}“ der Voreinstellung gibt es im Projekt nicht; die Wand hat die Dicke 0,24 m ohne Baustoff.`,
      );
      Object.assign(values, {
        structure: "thickness",
        thickness: 0.24,
        materialRef: null,
        assemblyRef: null,
      });
    } else if (key === "layerRef" && layers.length > 0 && missing(layers, key)) {
      notices.push(
        `Den Layer „${String(values[key])}“ der Voreinstellung gibt es im Projekt nicht; die Wand liegt auf „${layers[0].label}“.`,
      );
      values.layerRef = layers[0].value;
    } else if (key === "materialRef" && missing(MOCK_MATERIALS, key)) {
      notices.push(
        `Den Baustoff „${String(values[key])}“ der Voreinstellung gibt es im Projekt nicht; die Wand hat keinen Baustoff.`,
      );
      values.materialRef = null;
    }
  }
  return { values, notice: notices.length === 0 ? null : notices.join(" ") };
}

/** The parameter list of the Project Settings, as the kernel describes it. */
const MOCK_PROJECT_SETTINGS_PARAMETERS: ParameterDefinition[] = (() => {
  const parameter = (
    key: string,
    label: string,
    group: ParameterDefinition["group"],
    kind: ParameterDefinition["kind"],
    more: Partial<ParameterDefinition> = {},
  ): ParameterDefinition => ({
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
  });
  const decimals = (key: string) =>
    parameter(key, "Nachkommastellen", "units", "integer", {
      min: { value: 0, inclusive: true },
      max: { value: 6, inclusive: true },
    });
  return [
    parameter("name", "Projektname", "projectInfo", "text"),
    parameter("projectInfo.address", "Adresse", "projectInfo", "text", { optional: true }),
    parameter("projectInfo.client", "Bauherr", "projectInfo", "text", { optional: true }),
    parameter("units.length", "Länge", "units", "choice", {
      options: [
        { value: "m", label: "m" },
        { value: "cm", label: "cm" },
        { value: "mm", label: "mm" },
      ],
    }),
    decimals("units.lengthDecimals"),
    parameter("units.area", "Fläche", "units", "choice", {
      options: [{ value: "m2", label: "m²" }],
    }),
    decimals("units.areaDecimals"),
    parameter("units.volume", "Volumen", "units", "choice", {
      options: [{ value: "m3", label: "m³" }],
    }),
    decimals("units.volumeDecimals"),
    parameter("units.angle", "Winkel", "units", "choice", {
      options: [{ value: "deg", label: "Grad" }],
    }),
    decimals("units.angleDecimals"),
    parameter("referenceElevation", "Bezugshöhe ±0.00 über Meer", "elevation", "length"),
  ];
})();

/** The units of a project whose `project.json` names none, as the core sends them. */
export const MOCK_DEFAULT_UNITS: ProjectUnits = {
  length: "m",
  lengthDecimals: 2,
  area: "m2",
  areaDecimals: 2,
  volume: "m3",
  volumeDecimals: 2,
  angle: "deg",
  angleDecimals: 1,
};

/**
 * {@link BackendClient} without Rust, for UI tests and for the UI in the browser
 * (`npm run dev`). It keeps its data in memory and answers like the core would, with the
 * core's messages. Tests pass the state they need and watch calls with `vi.spyOn`.
 */
export class MockBackendClient implements BackendClient {
  #recentProjects: RecentProject[];
  readonly #folders: Map<string, MockFolder>;
  readonly #folderDialog: (title: string) => string | null;
  readonly #missingAuthorSettings: string[];
  /** The saved Werkzeug-Voreinstellungen, per tool; they outlast closing the project. */
  readonly #toolPresets: Map<string, Record<string, ParameterValue | null>>;
  /** The folder of the open project; `null` without one. */
  #openFolder: string | null = null;
  /** How many Model Commits the mock made, for their IDs. */
  #commitCount = 0;
  /**
   * The Undo Steps of the open project, the latest last; like the core, they last as long
   * as the project is open.
   */
  #undoSteps: MockUndoStep[] = [];
  #redoSteps: MockUndoStep[] = [];
  /**
   * The highest wall number given out per folder, like `id-counters.json`: Rückgängig of a
   * new wall does not give its ID out again.
   */
  readonly #wallCounters = new Map<string, number>();
  /** The highest Storey number given out per folder, like `id-counters.json`. */
  readonly #storeyCounters = new Map<string, number>();
  /**
   * The parameter values given to the walls of the open project by „Einstellungen ändern“,
   * besides those the scenes hold (see {@link #wallParameters}).
   */
  #parameters = new Map<string, MockWallParameters>();
  /** The project info of the open project, given by „Projekt-Einstellungen ändern“. */
  #projectInfo: MockProjectInfo = NO_PROJECT_INFO;
  /** The CAD Attributes of the open project, given by „Attribute ändern“. */
  #attributes: MockAttributes = MOCK_ATTRIBUTES;
  /** The highest number given out per ID prefix of a CAD Attribute, like `id-counters.json`. */
  readonly #attributeCounters = new Map<string, number>();
  /** The CAD Attributes an opened project starts with (see `MockBackendState.attributes`). */
  readonly #startAttributes: MockAttributes;
  /** The Pen Set chosen for the floor plan of each Storey, by its ID, for the session (#185). */
  #planPenSets = new Map<string, string>();
  /** The AI of the mock (#217). */
  readonly #ai: MockAi;
  /** The components of the open project locked for the AI (#225), by „AI Access ändern“. */
  #lockedForAi: ReadonlySet<string> = new Set();

  constructor(state: MockBackendState = {}) {
    this.#recentProjects = state.recentProjects?.map((project) => ({ ...project })) ?? [];
    this.#folders = new Map(Object.entries(state.folders ?? {}));
    this.#folderDialog = state.folderDialog ?? (() => null);
    this.#missingAuthorSettings = [...(state.missingAuthorSettings ?? [])];
    this.#toolPresets = new Map(
      Object.entries(state.toolPresets ?? {}).map(([tool, values]) => [tool, { ...values }]),
    );
    this.#startAttributes = { ...MOCK_ATTRIBUTES, ...state.attributes };
    this.#ai = new MockAi(state.ai);
  }

  recentProjects(): Promise<RecentProject[]> {
    return Promise.resolve(this.#recentProjects.map((project) => ({ ...project })));
  }

  pickFolder(title: string): Promise<string | null> {
    return Promise.resolve(this.#folderDialog(title));
  }

  createProject(folder: string): Promise<Result<ProjectState, ErrorMessage>> {
    const contents = this.#folders.get(folder);
    if (contents === undefined) {
      return error(`Der Ordner „${folder}“ existiert nicht.`);
    }
    if ("project" in contents || contents.files.length > 0) {
      return error(
        `Der Ordner „${folder}“ ist nicht leer. Ein neues Projekt braucht einen leeren Ordner.`,
      );
    }
    const project = newProject(folder);
    // Not committed yet: the first Model Commit of the user is the first commit.
    this.#folders.set(folder, { project, workingChanges: true });
    return this.#open(project);
  }

  openProject(folder: string): Promise<Result<ProjectState, ErrorMessage>> {
    const contents = this.#folders.get(folder);
    if (contents === undefined) {
      this.#recentProjects = this.#recentProjects.filter((entry) => entry.folder !== folder);
      return error(`Der Ordner „${folder}“ existiert nicht.`);
    }
    if ("files" in contents) {
      const missing = ["project.json", "storeys.json"].filter(
        (record) => !contents.files.includes(record),
      );
      const verb = missing.length === 1 ? "fehlt" : "fehlen";
      return error(`„${folder}“ ist kein Formwerk-Projekt: ${missing.join(" und ")} ${verb}.`);
    }
    return this.#open(contents.project);
  }

  closeProject(): Promise<void> {
    this.#openFolder = null;
    this.#ai.discardSet();
    this.#undoSteps = [];
    this.#redoSteps = [];
    return Promise.resolve();
  }

  projectState(): Promise<Result<ProjectState, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    return Promise.resolve({ status: "ok", data: this.#state(open.project) });
  }

  /**
   * „Wand anlegen“ with the parameters `wall.parameters`, like the core: thickness or the
   * thickness of the mock Assembly, height, Reference Side and arc angle shape the mesh, the rest is
   * kept as the wall's values. A Layer, Assembly or Building Material the mock lacks falls
   * back (first Layer; thickness 0.24 without Building Material; none), with the core's
   * notice.
   */
  createWall(wall: NewWall): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    const { wallNumber, wallId: entityId } = this.#nextWall(folder, project);
    const { values, notice } = newWallValues(wall.parameters, this.#layerOptions());
    const assembly = MOCK_ASSEMBLIES.find(({ value }) => value === values.assemblyRef);
    const thickness =
      values.structure === "assembly" && assembly !== undefined
        ? assembly.thickness
        : typeof values.thickness === "number"
          ? values.thickness
          : 0.24;
    const height = typeof values.height === "number" ? values.height : 2.8;
    // Like the kernel, the arc angle goes into the placement: 0 or none is straight.
    const arcAngle = typeof values.arcAngle === "number" ? values.arcAngle : 0;
    const referenceOffset =
      mockReferenceOffset(values, mockLayers(values, thickness)) ?? Math.round(thickness * 5e8) / 1e9;
    // The kernel's rules a wall from the wall tool can break, in its order and wording.
    const storey = project.storeys.find((candidate) => candidate.id === wall.baseStorey);
    const errors: string[] = [];
    if (storey === undefined) {
      errors.push(`baseStorey references missing Storey ${wall.baseStorey}`);
    }
    if (wall.start[0] === wall.end[0] && wall.start[1] === wall.end[1]) {
      errors.push(`wall ${entityId} placement.axis must have a length greater than zero in plan`);
    }
    const axis: SceneWall["axis"] = [wall.start, wall.end];
    const connections: SceneWall["connections"] = {
      start: wall.connections?.start ?? [],
      end: wall.connections?.end ?? [],
      // T joints, unchecked by the mock.
      ...(wall.connections?.startOnBody?.length
        ? { startOnBody: wall.connections.startOnBody }
        : {}),
      ...(wall.connections?.endOnBody?.length ? { endOnBody: wall.connections.endOnBody } : {}),
    };
    errors.push(...connectionErrors(project, entityId, axis, connections));
    errors.push(
      ...this.#lockErrors([[entityId, values.layerRef ?? MOCK_LAYERS[0].value]]).map(
        (diagnostic) => diagnostic.message,
      ),
    );
    // A missing Storey is among the errors; checked again so that it is known below.
    if (errors.length > 0 || storey === undefined) {
      return blocked(
        this.#state(project),
        "Die Wand wurde nicht angelegt",
        errors.map(
          (message): ProjectDiagnostic => ({
            severity: "error",
            entityId,
            recordPath: `objects/${entityId}/object.json`,
            message,
          }),
        ),
      );
    }

    const mesh = mockWallMesh(
      entityId,
      { x: wall.start[0], y: wall.start[1] },
      { x: wall.end[0], y: wall.end[1] },
      { thickness, height, elevation: storey.elevation, referenceOffset, arcAngle },
    );
    const newWall: SceneWall = {
      entityId,
      axis,
      arcAngle,
      thickness,
      height,
      referenceOffset,
      connections,
    };
    const changed: ProjectState = {
      ...project,
      // Like the kernel, every connection stands in both walls.
      scenes: project.scenes.map((scene) => ({
        ...scene,
        meshes: scene.storeyId === storey.id ? [...scene.meshes, mesh] : scene.meshes,
        walls: [
          ...scene.walls.map((other) => connectedBack(other, newWall)),
          ...(scene.storeyId === storey.id ? [newWall] : []),
        ],
      })),
    };
    this.#folders.set(folder, { project: changed, workingChanges: true });
    this.#wallCounters.set(folder, wallNumber);
    this.#parameters = new Map(this.#parameters).set(entityId, {
      structure: values.structure ?? "thickness",
      materialRef: values.materialRef ?? null,
      assemblyRef: values.assemblyRef ?? null,
      layerRef: values.layerRef ?? MOCK_LAYERS[0].value,
      referenceSide: values.referenceSide ?? "center",
      referenceLayerBoundary: values.referenceLayerBoundary ?? null,
      referenceOffset: values.referenceSide === "free" ? (values.referenceOffset ?? null) : null,
    });
    const entries = this.#record({ name: "Wand anlegen", before: project, after: changed });
    return accepted(
      this.#state(changed),
      entries,
      this.#newWallsNotice(notice, [values.layerRef ?? MOCK_LAYERS[0].value]),
    );
  }

  moveObjects(
    entityIds: string[],
    offset: [number, number],
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    // The kernel's invalid changes the UI can send, in its wording. The mock knows walls only
    // by their meshes, so it has neither Subblocks nor components without an axis.
    const shown = new Set(
      project.scenes.flatMap((scene) => scene.meshes.map((mesh) => mesh.entityId)),
    );
    const unknown = entityIds.find((id) => !shown.has(id));
    if (entityIds.length === 0) {
      return error("invalid change: moving needs at least one 3D Object");
    }
    if (unknown !== undefined) {
      return error(`invalid change: ${unknown} is no 3D Object of the project`);
    }

    // The meshes and axes of the walls move along x and y; z stays. A connection to a wall
    // that stays where it is dissolves, in both walls.
    const [dx, dy] = offset;
    const isMoved = (wallId: string) => entityIds.includes(wallId);
    const moved: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => ({
        ...scene,
        walls: scene.walls.map((wall) =>
          isMoved(wall.entityId)
            ? {
                ...withoutConnections(wall, (partner) => !isMoved(partner.wallId)),
                axis: [
                  [wall.axis[0][0] + dx, wall.axis[0][1] + dy],
                  [wall.axis[1][0] + dx, wall.axis[1][1] + dy],
                ],
              }
            : withoutConnections(wall, (partner) => isMoved(partner.wallId)),
        ),
        meshes: scene.meshes.map((mesh) =>
          entityIds.includes(mesh.entityId)
            ? {
                ...mesh,
                positions: mesh.positions.map((value, index) =>
                  index % 3 === 0 ? value + dx : index % 3 === 1 ? value + dy : value,
                ),
              }
            : mesh,
        ),
      })),
    };
    this.#folders.set(folder, { project: moved, workingChanges: true });
    const entries = this.#record({ name: "Verschieben", before: project, after: moved });
    return accepted(this.#state(moved), entries);
  }

  /**
   * Moves the end of a wall of the scenes to the target, like the kernel without rounding:
   * the axis and the mesh (built anew, see {@link mockWallMesh}, with the height and
   * elevation of the old one) follow. The wall ends connected to it, directly or through
   * others, go along and stay connected, except those of the walls `staying` (see
   * {@link leaveStaying}), and there the moved ends are connected to
   * `connections`, in both walls. An end that stays and connects to nothing new changes
   * nothing and is no Undo Step. Length zero and an end of `connections` that does not lie at
   * the target are blocked with the kernel's texts; an ID that is no wall of the scenes is
   * the kernel's error.
   */
  moveCorner({
    corner,
    target,
    connections = [],
    staying = [],
  }: CornerMove): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    const walls = project.scenes.flatMap((scene) => scene.walls);
    const wall = walls.find((candidate) => candidate.entityId === corner.wallId);
    if (wall === undefined) {
      return error(`invalid change: ${corner.wallId} is no wall of the project`);
    }
    const moving: WallEndRef[] = [corner];
    for (let next = 0; next < moving.length; next++) {
      const { wallId, end } = moving[next];
      const partners = walls.find((other) => other.entityId === wallId)?.connections[end] ?? [];
      moving.push(
        ...partners.filter(
          (partner) => !moving.some(sameEnd(partner)) && !staying.includes(partner.wallId),
        ),
      );
    }
    // The ends of the partners that stay, connected to a moved end (#208).
    const left = moving.flatMap((end) =>
      (walls.find((other) => other.entityId === end.wallId)?.connections[end.end] ?? [])
        .filter((partner) => !moving.some(sameEnd(partner)))
        .map((partner) => ({ moving: end, staying: partner })),
    );
    const joined = connections.filter((end) => !moving.some(sameEnd(end)));
    // An end that stays and connects to nothing new changes nothing, like in the kernel.
    const [oldX, oldY] = axisPoint(wall.axis, corner.end);
    const stays = oldX === target[0] && oldY === target[1];
    if (stays && joined.length === 0) {
      return accepted(this.#state(project));
    }

    const after = (other: SceneWall): SceneWall =>
      leaveStaying(shifted(other), left, walls, stays ? null : target);
    const shifted = (other: SceneWall): SceneWall => {
      const at = (end: WallEnd): WallEndRef => ({ wallId: other.entityId, end });
      const axis: SceneWall["axis"] = [...other.axis];
      const added = (end: WallEnd): WallEndRef[] => {
        const own = other.connections[end];
        const partners = moving.some(sameEnd(at(end)))
          ? joined
          : joined.some(sameEnd(at(end)))
            ? moving
            : [];
        return partners.filter((partner) => !own.some(sameEnd(partner)));
      };
      for (const end of WALL_ENDS) {
        if (moving.some(sameEnd(at(end)))) {
          axis[endIndex(end)] = target;
        }
      }
      return {
        ...other,
        axis,
        connections: {
          start: [...other.connections.start, ...added("start")],
          end: [...other.connections.end, ...added("end")],
        },
      };
    };
    const zeroLength = walls
      .map(after)
      .find(({ axis }) => axis[0][0] === axis[1][0] && axis[0][1] === axis[1][1]);
    if (zeroLength !== undefined) {
      return blocked(this.#state(project), "Die Ecke wurde nicht verschoben", [
        {
          severity: "error",
          entityId: zeroLength.entityId,
          recordPath: `objects/${zeroLength.entityId}/object.json`,
          message: `wall ${zeroLength.entityId} placement.axis must have a length greater than zero in plan`,
        },
      ]);
    }
    const unmet = unmetConnections(walls.map(after));
    if (unmet.length > 0) {
      return blocked(this.#state(project), "Die Ecke wurde nicht verschoben", unmet);
    }

    const moved: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => ({
        ...scene,
        walls: scene.walls.map(after),
        meshes: scene.meshes.map((mesh) => {
          const other = scene.walls.find((candidate) => candidate.entityId === mesh.entityId);
          if (other === undefined || !moving.some((end) => end.wallId === other.entityId)) {
            return mesh;
          }
          return rebuiltMesh(mesh, after(other));
        }),
      })),
    };
    this.#folders.set(folder, { project: moved, workingChanges: true });
    const entries = this.#record({ name: "Ecke verschieben", before: project, after: moved });
    return accepted(this.#state(moved), entries);
  }

  /**
   * Splits a wall of the scenes like the kernel, without rounding and without windows and
   * doors, which the mock does not know: the wall keeps its ID up to the target, the new wall
   * (the next wall ID, never given out again) runs from there to the old end with its
   * thickness and reference side, after the walls of its scene, with a mesh of the height and
   * elevation of the old one (see {@link mockWallMesh}). Both are connected at the target and
   * to `connections`; the connections of the old end go over to the new wall, in the partners
   * as well. An ID that is no wall of the scenes, a distance not between the ends and a
   * target on the line of the axis are the kernel's errors; an end of `connections` that does
   * not lie at the target is blocked with its text.
   */
  splitWall({
    wallId,
    distance,
    target,
    connections = [],
  }: WallSplit): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    const walls = project.scenes.flatMap((scene) => scene.walls);
    const wall = walls.find((candidate) => candidate.entityId === wallId);
    if (wall === undefined) {
      return error(`invalid change: ${wallId} is no wall of the project`);
    }
    const length = axisLength(wall.axis);
    if (!(distance > 0 && distance < length)) {
      return error(
        `invalid change: the split point of ${wallId} must lie between the ends of its axis, more than 0 and less than ${length} from its start, not ${distance}`,
      );
    }
    if (onLineOfAxis(wall.axis, target)) {
      return error(
        `invalid change: the target (${target[0]}, ${target[1]}) lies on the line of the axis of ${wallId}, so splitting it makes no new corner`,
      );
    }

    const { wallNumber, wallId: newId } = this.#nextWall(folder, project);
    const oldEnd: WallEndRef = { wallId, end: "end" };
    const newStart: WallEndRef = { wallId: newId, end: "start" };
    const newEnd: WallEndRef = { wallId: newId, end: "end" };
    const first: SceneWall = {
      ...wall,
      axis: [wall.axis[0], target],
      connections: { start: wall.connections.start, end: [newStart, ...connections] },
    };
    const second: SceneWall = {
      ...wall,
      entityId: newId,
      axis: [target, wall.axis[1]],
      connections: { start: [oldEnd, ...connections], end: wall.connections.end },
    };
    const after = (other: SceneWall): SceneWall => {
      if (other.entityId === wallId) {
        return first;
      }
      const at = (end: WallEnd): WallEndRef[] => [
        ...other.connections[end].map((partner) => (sameEnd(oldEnd)(partner) ? newEnd : partner)),
        ...(connections.some(sameEnd({ wallId: other.entityId, end })) ? [oldEnd, newStart] : []),
      ];
      return { ...other, connections: { start: at("start"), end: at("end") } };
    };
    const unmet = unmetConnections([...walls.map(after), second]);
    if (unmet.length > 0) {
      return blocked(this.#state(project), "Die Wand wurde nicht geteilt", unmet);
    }

    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => {
        const mesh = scene.meshes.find((candidate) => candidate.entityId === wallId);
        const here = scene.walls.some((candidate) => candidate.entityId === wallId);
        return {
          ...scene,
          walls: [...scene.walls.map(after), ...(here ? [second] : [])],
          meshes: [
            ...scene.meshes.map((other) =>
              other.entityId === wallId ? rebuiltMesh(other, first) : other,
            ),
            ...(mesh === undefined ? [] : [rebuiltMesh(mesh, second)]),
          ],
        };
      }),
    };
    this.#folders.set(folder, { project: changed, workingChanges: true });
    this.#wallCounters.set(folder, wallNumber);
    const entries = this.#record({ name: "Wand teilen", before: project, after: changed });
    return accepted(this.#state(changed), entries);
  }

  /**
   * The parameter list of the wall like the kernel's, with the CAD Attributes of the mock
   * (its Layers and Surfaces now, {@link MOCK_MATERIALS}, {@link MOCK_ASSEMBLIES}) and the
   * Storeys of the open project as options; an error for another tool, like the core.
   */
  parameterList(tool: string): Promise<Result<ParameterDefinition[], ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    if (tool !== "wall") {
      return error(`Das Werkzeug „${tool}“ hat keine Einstellungen.`);
    }
    const storeys = open.project.storeys.map(({ id, name }) => ({ value: id, label: name }));
    const list = structuredClone(MOCK_WALL_PARAMETERS).map((parameter) =>
      parameter.kind === "storey" ? { ...parameter, options: storeys } : this.#forWalls(parameter),
    );
    return Promise.resolve({
      status: "ok",
      data: this.#withLayerOptions(this.#withSurfaceOptions(list)),
    });
  }

  /** `parameter` of the wall with only the Assemblies for walls as options (#181). */
  #forWalls(parameter: ParameterDefinition): ParameterDefinition {
    if (parameter.key !== "assemblyRef") {
      return parameter;
    }
    const notForWalls = (id: string) =>
      this.#attributes.assembly.some((entry) => entry.id === id && !isMockUsedWith(entry, "wall"));
    return {
      ...parameter,
      options: parameter.options.filter(({ value }) => !notForWalls(value)),
    };
  }

  /**
   * The values of the walls `entityIds`, merged like the core: thickness, Reference Side and
   * height from their scene data and mesh, the rest from what the mock was given, at first
   * a wall with direct thickness, without Building Material, on `layer-001`.
   */
  objectParameters(entityIds: string[]): Promise<Result<ObjectParameter[], ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const walls: MockWallParameters[] = [];
    for (const id of entityIds) {
      const values = this.#wallParameters(open.project, id);
      if (values === null) {
        return error(`invalid change: ${id} is no 3D Object of the project`);
      }
      walls.push(values);
    }
    if (walls.length === 0) {
      return Promise.resolve({ status: "ok", data: [] });
    }
    const merged = MOCK_WALL_PARAMETERS.map(({ key }): ObjectParameter => {
      const values = walls.map((wall) => wall[key] ?? null);
      const varied = values.some((value) => value !== values[0]);
      return { key, value: varied ? null : (values[0] ?? null), varied };
    });
    return Promise.resolve({ status: "ok", data: merged });
  }

  /**
   * „Einstellungen ändern“ of the walls `entityIds`, one Undo Step: a new thickness or
   * Assembly (with the thickness of the mock Assembly) rebuilds the mesh around the same
   * axis, a new height with the same elevation, a new Reference Side moves the axis so that
   * the body stays. Like the kernel, a thickness or height of zero or less is blocked, and
   * an unknown key or ID is an error.
   */
  changeObjectParameters(
    entityIds: string[],
    settings: ParameterSetting[],
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#changeParameters(
      entityIds,
      settings,
      "Einstellungen ändern",
      "Die Einstellungen wurden nicht geändert",
    );
  }

  /**
   * „Spritze“ of the wall `entityId` like the core: the presets of the wall without arc
   * angle and the fields of the Storeys, those that apply to the wall as it then is, as
   * „Einstellungen ändern“ with the Undo Step „Spritze“.
   */
  sprayToolPresets(entityId: string): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const values = this.#wallParameters(open.project, entityId);
    if (values === null) {
      return error(`invalid change: ${entityId} is no 3D Object of the project`);
    }
    const saved = this.#toolPresets.get("wall") ?? {};
    const transferred = MOCK_WALL_PARAMETERS.filter(
      ({ key, group }) => key !== "arcAngle" && group !== "storeys",
    );
    const after: MockWallParameters = { ...values };
    for (const { key } of transferred) {
      after[key] = key in saved ? (saved[key] ?? null) : (MOCK_WALL_PRESETS[key] ?? null);
    }
    const settings = transferred
      .filter(
        ({ key, optional, condition }) =>
          (after[key] != null || optional) &&
          (condition === null ||
            condition.values.includes(after[condition.key] ?? null) !== condition.negated) &&
          // Only what changes: an unchanged Reference Side moves no axis.
          after[key] !== (values[key] ?? null),
      )
      .map(({ key }) => ({ key, value: after[key] ?? null }));
    // A wall that already has the presets: no Undo Step, like the core.
    if (settings.length === 0) {
      return accepted(this.#state(open.project));
    }
    return this.#changeParameters(
      [entityId],
      settings,
      "Spritze",
      "Die Voreinstellung wurde nicht übertragen",
    );
  }

  #changeParameters(
    entityIds: string[],
    settings: ParameterSetting[],
    name: string,
    notDone: string,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    if (entityIds.length === 0) {
      return error("invalid change: changing the settings needs at least one component");
    }
    const unknownKey = settings.find(
      (setting) => !MOCK_WALL_PARAMETERS.some((parameter) => parameter.key === setting.key),
    );
    if (unknownKey !== undefined) {
      return error(`invalid change: ${unknownKey.key} is no parameter of a wall`);
    }
    const before = new Map(this.#parameters);
    const after = new Map(this.#parameters);
    for (const id of entityIds) {
      const values = this.#wallParameters(project, id);
      if (values === null) {
        return error(`invalid change: ${id} is no 3D Object of the project`);
      }
      after.set(id, withSettings(values, settings));
    }

    // The Layer of each wall before and after the change (#171).
    const errors: ProjectDiagnostic[] = this.#lockErrors(
      entityIds.flatMap((id) => [
        [id, this.#wallParameters(project, id)?.layerRef],
        [id, after.get(id)?.layerRef],
      ]),
    );
    for (const id of entityIds) {
      const values = after.get(id) ?? {};
      const message = referenceLineError(id, values);
      if (message !== null) {
        errors.push({
          severity: "error",
          entityId: id,
          recordPath: `objects/${id}/object.json`,
          message,
        });
      }
      for (const key of ["height", "thickness"]) {
        const value = values[key];
        if (typeof value === "number" && !(value > 0)) {
          errors.push({
            severity: "error",
            entityId: id,
            recordPath: `objects/${id}/object.json`,
            message: `wall ${id} parameters.${key} must be greater than zero`,
          });
        }
      }
    }
    if (errors.length > 0) {
      return blocked(this.#state(project), notDone, errors);
    }

    const changedWall = (wall: SceneWall): SceneWall => {
      const values = after.get(wall.entityId);
      if (values === undefined || !entityIds.includes(wall.entityId)) {
        return wall;
      }
      const layers = mockLayers(values, wall.thickness);
      const thickness = layers.reduce((sum, layer) => sum + layer, 0);
      const offset = mockReferenceOffset(values, layers) ?? wall.referenceOffset;
      // A new reference line keeps the left face where it is; otherwise the axis stays.
      const moved = settings.some(({ key }) => REFERENCE_LINE.includes(key))
        ? withReferenceOffset(wall, offset)
        : wall;
      const arcAngle = typeof values.arcAngle === "number" ? values.arcAngle : wall.arcAngle;
      return {
        ...moved,
        thickness: Math.round(thickness * 1e9) / 1e9,
        height: typeof values.height === "number" ? values.height : wall.height,
        referenceOffset: offset,
        arcAngle,
      };
    };
    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => ({
        ...scene,
        walls: scene.walls.map(changedWall),
        meshes: scene.meshes.map((mesh) => {
          const wall = scene.walls.find((candidate) => candidate.entityId === mesh.entityId);
          if (wall === undefined || !entityIds.includes(mesh.entityId)) {
            return mesh;
          }
          const height = after.get(mesh.entityId)?.height;
          return rebuiltMesh(mesh, changedWall(wall), typeof height === "number" ? height : null);
        }),
      })),
    };
    this.#parameters = after;
    this.#folders.set(folder, { project: changed, workingChanges: true });
    const entries = this.#record({
      name,
      before: project,
      after: changed,
      parameters: { before, after },
    });
    return accepted(this.#state(changed), entries);
  }

  /**
   * The Project Settings of the open project: name and units from its state, the project
   * info from what „Projekt-Einstellungen ändern“ gave it, at first none.
   */
  projectSettings(): Promise<Result<ProjectSettings, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const values = projectSettingValues(open.project, this.#projectInfo);
    return Promise.resolve({
      status: "ok",
      data: {
        parameters: structuredClone(MOCK_PROJECT_SETTINGS_PARAMETERS),
        values: MOCK_PROJECT_SETTINGS_PARAMETERS.map(({ key }) => ({
          key,
          value: values[key] ?? null,
          varied: false,
        })),
      },
    });
  }

  /**
   * „Projekt-Einstellungen ändern“, one Undo Step: name and units go into the project
   * state, the rest into the mock's project info. Like the kernel, decimals that are no
   * whole number from 0 to 6 are blocked, and an unknown key or an empty name is an error.
   */
  changeProjectSettings(settings: ParameterSetting[]): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    for (const setting of settings) {
      if (!MOCK_PROJECT_SETTINGS_PARAMETERS.some(({ key }) => key === setting.key)) {
        return error(`invalid change: ${setting.key} is no parameter of the Project Settings`);
      }
      if (setting.key === "name" && setting.value === null) {
        return error("invalid change: name cannot be empty");
      }
    }
    const wholeFromZeroToSix = (value: ParameterValue | null) =>
      typeof value === "number" && Number.isInteger(value) && value >= 0 && value <= 6;
    const errors: ProjectDiagnostic[] = settings.flatMap(({ key, value }) =>
      key.endsWith("Decimals") && !wholeFromZeroToSix(value)
        ? [
            {
              severity: "error" as const,
              entityId: null,
              recordPath: "project.json",
              message: `settings.${key} must be a whole number from 0 to 6`,
            },
          ]
        : [],
    );
    if (errors.length > 0) {
      return blocked(
        this.#state(project),
        "Die Projekt-Einstellungen wurden nicht geändert",
        errors,
      );
    }

    const before = this.#projectInfo;
    const after: Record<string, ParameterValue | null> = { ...before };
    let changed: ProjectState = { ...project, units: { ...project.units } };
    for (const { key, value } of settings) {
      if (key === "name") {
        changed = { ...changed, name: String(value) };
      } else if (key.startsWith("units.")) {
        changed = { ...changed, units: { ...changed.units, [key.slice("units.".length)]: value } };
      } else {
        after[key] = value;
      }
    }
    this.#projectInfo = after;
    this.#folders.set(folder, { project: changed, workingChanges: true });
    const entries = this.#record({
      name: "Projekt-Einstellungen ändern",
      before: project,
      after: changed,
      projectInfo: { before, after },
    });
    return accepted(this.#state(changed), entries);
  }

  /**
   * The CAD Attributes of the open project, one list per kind like the core's: the mock's
   * Layers, Building Materials and Assemblies, no Criteria Set (and what „Attribute ändern“
   * made of them), each with how many walls of the scenes use it; the Pen Sets and Surfaces
   * with the supplied ones of {@link MOCK_SUPPLIED}.
   */
  cadAttributes(): Promise<Result<CadAttributeList[], ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const usages = this.#attributeUsages(open.project);
    const shown = (
      values: Readonly<Record<string, ParameterValue | null>>,
      kind: CadAttributeKind,
    ): ObjectParameter[] =>
      mockAttributeParameters(kind, this.#attributes).map(({ key }) => ({
        key,
        value: values[key] ?? mockStandardAttributeValue(kind, key),
        varied: false,
      }));
    return Promise.resolve({
      status: "ok",
      data: MOCK_ATTRIBUTE_KINDS.map(({ kind }) => ({
        kind,
        parameters: mockAttributeParameters(kind, this.#attributes),
        newValues: shown(mockNewAttributeValues(kind, this.#attributes), kind),
        entries: this.#attributes[kind].map((entry) => ({
          id: entry.id,
          name: String(entry.values.name ?? ""),
          values: shown(withRowPositions(entry.values), kind),
          usages: usages.get(entry.id)?.length ?? 0,
        })),
        supplied: (MOCK_SUPPLIED[kind] ?? []).map(({ name, values }) => ({
          name,
          values: shown(values, kind),
        })),
      })),
    });
  }

  /**
   * „Attribute ändern“, one Undo Step `stepName` (#174): the edits in their order on the
   * mock's CAD Attributes; a new entry gets the next ID of its kind, never given out again.
   * Like the kernel, deleting an entry a wall uses is blocked with its text, and an unknown
   * ID or key is an error. The scenes stay as they are.
   */
  changeCadAttributes(
    edits: CadAttributeEdit[],
    stepName?: string | null,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    const before = this.#attributes;
    const after: Record<CadAttributeKind, MockAttributeEntry[]> = {
      layer: [...before.layer],
      penSet: [...before.penSet],
      hatchPattern: [...before.hatchPattern],
      surface: [...before.surface],
      buildingMaterial: [...before.buildingMaterial],
      assembly: [...before.assembly],
      lineType: [...before.lineType],
      criteriaSet: [...before.criteriaSet],
      layerCombination: [...before.layerCombination],
    };
    const counters = new Map(this.#attributeCounters);
    const kindOf = (id: string) =>
      MOCK_ATTRIBUTE_KINDS.find(({ kind }) => before[kind].some((entry) => entry.id === id));
    const unknownKey = (kind: CadAttributeKind, settings: ParameterSetting[]) => {
      const keys = mockAttributeParameters(kind).map(({ key }) => key);
      const label = MOCK_ATTRIBUTE_KINDS.find((entry) => entry.kind === kind)?.label ?? kind;
      const unknown = settings.find(({ key }) => !keys.includes(key));
      return unknown === undefined
        ? null
        : `invalid change: ${unknown.key} is no parameter of a ${label}`;
    };
    const withSettings = (
      values: MockAttributeEntry["values"],
      settings: ParameterSetting[],
    ): MockAttributeEntry["values"] => ({
      ...values,
      ...Object.fromEntries(settings.map(({ key, value }) => [key, withoutRowPositions(value)])),
    });
    const deleted: string[] = [];
    for (const edit of edits) {
      if (edit.action === "create") {
        const invalid = unknownKey(edit.kind, edit.settings);
        if (invalid !== null) {
          return error(invalid);
        }
        const prefix = MOCK_ATTRIBUTE_KINDS.find(({ kind }) => kind === edit.kind)?.prefix ?? "";
        const ids = Object.values(after).flatMap((entries) => entries.map((entry) => entry.id));
        const number = highestNumber(ids, prefix, counters.get(prefix) ?? 0) + 1;
        counters.set(prefix, number);
        after[edit.kind].push({
          id: `${prefix}-${String(number).padStart(3, "0")}`,
          values: withSettings({}, edit.settings),
        });
        continue;
      }
      const found = kindOf(edit.id);
      if (found === undefined) {
        return error(`invalid change: ${edit.id} is no CAD Attribute of the project`);
      }
      if (edit.action === "change") {
        const invalid = unknownKey(found.kind, edit.settings);
        if (invalid !== null) {
          return error(invalid);
        }
        after[found.kind] = after[found.kind].map((entry) =>
          entry.id === edit.id
            ? { id: entry.id, values: withSettings(entry.values, edit.settings) }
            : entry,
        );
      } else {
        after[found.kind] = after[found.kind].filter((entry) => entry.id !== edit.id);
        deleted.push(edit.id);
      }
    }

    const usages = this.#attributeUsages(project);
    const errors: ProjectDiagnostic[] = deleted.flatMap((id) =>
      (usages.get(id) ?? []).map((wallId) => ({
        severity: "error" as const,
        entityId: wallId,
        recordPath: `objects/${wallId}/object.json`,
        message: `3D Object ${wallId} layerRef references missing Layer ${id}`,
      })),
    );
    errors.push(...mockAttributeErrors(after));
    errors.push(...this.#wallAssemblyErrors(project, after));
    if (errors.length > 0) {
      return blocked(this.#state(project), "Die Attribute wurden nicht geändert", errors);
    }
    for (const [prefix, number] of counters) {
      this.#attributeCounters.set(prefix, number);
    }
    this.#attributes = after;
    this.#folders.set(folder, { project, workingChanges: true });
    const entries = this.#record({
      name: stepName ?? "Attribute ändern",
      before: project,
      after: project,
      attributes: { before, after },
    });
    return accepted(this.#state(project), entries);
  }

  /**
   * The walls of the scenes of `project` on each Layer and with each Line Type of their
   * contour or of their boundaries (#180), by its ID.
   */
  #attributeUsages(project: ProjectState): Map<string, string[]> {
    const usages = new Map<string, string[]>();
    for (const wall of project.scenes.flatMap((scene) => scene.walls)) {
      const values = this.#wallParameters(project, wall.entityId);
      for (const id of [
        values?.layerRef,
        values?.cutContourLineTypeRef,
        values?.boundaryLineTypeRef,
      ]) {
        if (typeof id === "string") {
          usages.set(id, [...(usages.get(id) ?? []), wall.entityId]);
        }
      }
    }
    return usages;
  }

  /** The errors of the walls of `project` whose Assembly in `attributes` is not for walls. */
  #wallAssemblyErrors(project: ProjectState, attributes: MockAttributes): ProjectDiagnostic[] {
    return project.scenes
      .flatMap((scene) => scene.walls)
      .flatMap(({ entityId }) => {
        const assembly = this.#wallParameters(project, entityId)?.assemblyRef;
        const entry = attributes.assembly.find(({ id }) => id === assembly);
        if (entry === undefined || isMockUsedWith(entry, "wall")) {
          return [];
        }
        const message = `wall ${entityId} parameters.assemblyRef ${entry.id}`;
        return [
          {
            severity: "error" as const,
            entityId,
            recordPath: `objects/${entityId}/object.json`,
            message: `${message} is no Assembly used with wall`,
          },
        ];
      });
  }

  /**
   * The parameter values of the wall `wallId` of `project`: thickness, Reference Side and
   * height from its scene data and mesh, the rest from {@link #parameters}; `null` if the
   * scenes have no such wall.
   */
  #wallParameters(project: ProjectState, wallId: string): MockWallParameters | null {
    const scene = project.scenes.find((candidate) =>
      candidate.walls.some((wall) => wall.entityId === wallId),
    );
    const wall = scene?.walls.find((candidate) => candidate.entityId === wallId);
    if (scene === undefined || wall === undefined) {
      return null;
    }
    const mesh = scene.meshes.find((candidate) => candidate.entityId === wallId);
    const heights = (mesh?.positions ?? []).filter((_, index) => index % 3 === 2);
    const height = heights.length === 0 ? 2.8 : Math.max(...heights) - Math.min(...heights);
    const given = this.#parameters.get(wallId);
    const side = sideOf(wall);
    return {
      structure: "thickness",
      baseOffset: 0,
      topStorey: null,
      topOffset: null,
      materialRef: null,
      assemblyRef: null,
      layerRef: MOCK_LAYERS[0].value,
      cutContourPen: 1,
      cutContourLineTypeRef: null,
      boundaryPen: null,
      boundaryLineTypeRef: null,
      inclination: 0,
      separateSides: false,
      referenceSide: side,
      referenceLayerBoundary: null,
      referenceOffset: side === "free" ? wall.referenceOffset : null,
      ...given,
      height: Math.round(height * 1e9) / 1e9,
      arcAngle: wall.arcAngle,
      thickness: given?.structure === "assembly" ? null : wall.thickness,
      // At a wall with Assembly a field counts for nothing, its layers have their own (#195).
      hatchOrientation:
        given?.structure === "assembly" ? "global" : (given?.hatchOrientation ?? "global"),
    };
  }

  /**
   * The Werkzeug-Voreinstellungen of the wall, as saved in the mock, else the core's standard
   * values (2.80 m high, 0.24 m thick, centre, straight, on `layer-001`).
   */
  toolPresets(tool: string): Promise<Result<ParameterSetting[], ErrorMessage>> {
    if (this.#openProject() === null) {
      return error(NO_OPEN_PROJECT);
    }
    if (tool !== "wall") {
      return error(`Das Werkzeug „${tool}“ hat keine Einstellungen.`);
    }
    const saved = this.#toolPresets.get(tool) ?? {};
    return Promise.resolve({
      status: "ok",
      data: MOCK_WALL_PARAMETERS.map(({ key }) => ({
        key,
        value: key in saved ? (saved[key] ?? null) : (MOCK_WALL_PRESETS[key] ?? null),
      })),
    });
  }

  /** Whether presets of `tool` are saved in the mock, from its state or by `saveToolPresets`. */
  hasSavedToolPresets(tool: string): Promise<Result<boolean, ErrorMessage>> {
    if (tool !== "wall") {
      return error(`Das Werkzeug „${tool}“ hat keine Einstellungen.`);
    }
    return Promise.resolve({
      status: "ok",
      data: Object.keys(this.#toolPresets.get(tool) ?? {}).length > 0,
    });
  }

  /** Saves `settings` into the presets of `tool`; like the core, an unknown key is an error. */
  saveToolPresets(tool: string, settings: ParameterSetting[]): Promise<Result<null, ErrorMessage>> {
    if (tool !== "wall") {
      return error(`Das Werkzeug „${tool}“ hat keine Einstellungen.`);
    }
    const unknown = settings.find(
      (setting) => !MOCK_WALL_PARAMETERS.some(({ key }) => key === setting.key),
    );
    if (unknown !== undefined) {
      return error(`invalid change: ${unknown.key} is no parameter of a wall`);
    }
    const saved = { ...this.#toolPresets.get(tool) };
    for (const { key, value } of settings) {
      saved[key] = value;
    }
    this.#toolPresets.set(tool, saved);
    return Promise.resolve({ status: "ok", data: null });
  }

  undo(): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#step("undo");
  }

  redo(): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#step("redo");
  }

  /**
   * Deletes the walls `entityIds`, the components the mock knows (from the scenes and the
   * geometry hints), with the kernel's texts for no ID and an unknown one. It has no files,
   * so nothing sits in a wall, and every deletion is accepted.
   */
  deleteObjects(entityIds: string[]): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    if (entityIds.length === 0) {
      return error("invalid change: nothing to delete: no ID given");
    }
    const known = new Set(entityIdsOf(project));
    const unknown = entityIds.find((id) => !known.has(id));
    if (unknown !== undefined) {
      return error(`invalid change: cannot delete ${unknown}: no Project Entity has this ID`);
    }

    const deleted = new Set(entityIds);
    const changed: ProjectState = {
      ...project,
      geometryHints: project.geometryHints.filter((hint) => !deleted.has(hint.entityId)),
      scenes: project.scenes.map((scene) => ({
        ...scene,
        meshes: scene.meshes.filter((mesh) => !deleted.has(mesh.entityId)),
        // A wall connected to a deleted one loses that connection.
        walls: scene.walls
          .filter((wall) => !deleted.has(wall.entityId))
          .map((wall) => withoutConnections(wall, (partner) => deleted.has(partner.wallId))),
      })),
    };
    // Like id-counters.json: the number of a deleted wall is not given out again.
    this.#wallCounters.set(
      folder,
      highestNumber(entityIdsOf(project), "wall", this.#wallCounters.get(folder) ?? 0),
    );
    this.#folders.set(folder, { project: changed, workingChanges: true });
    const entries = this.#record({ name: "Löschen", before: project, after: changed });
    return accepted(this.#state(changed), entries);
  }

  /**
   * Joins the walls `wallIds` of the scenes like the kernel: each moves the end of its axis
   * nearer to the intersection of both axes there (rounded to 1e-9 m), its mesh stretches
   * along, a moved end leaves the walls it was connected to, and both are connected there.
   * With the kernel's texts for the invalid changes; the mock has no openings, so every
   * join is accepted. One that changes nothing is no Undo Step.
   */
  joinCorners(wallIds: string[]): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    if (wallIds.length !== 2) {
      return error(
        `invalid change: joining corners needs exactly two walls, not ${wallIds.length}`,
      );
    }
    const [firstId, secondId] = wallIds;
    if (firstId === secondId) {
      return error(
        `invalid change: joining corners needs two different walls, not ${firstId} twice`,
      );
    }
    const walls = project.scenes.flatMap((scene) => scene.walls);
    const pair = wallIds.map((id) => walls.find((wall) => wall.entityId === id));
    const unknown = wallIds.find((_, index) => pair[index] === undefined);
    if (unknown !== undefined) {
      return error(`invalid change: ${unknown} is no wall of the project`);
    }
    const [first, second] = pair as [SceneWall, SceneWall];
    const corner = roundedPoint(lineCrossing(first.axis, second.axis));
    if (corner === null) {
      return error(
        `invalid change: the axes of ${firstId} and ${secondId} are parallel and have no corner`,
      );
    }

    const joined = [first, second].map((wall) => {
      const end = nearerEnd(wall.axis, corner);
      const index = endIndex(end);
      const axis: SceneWall["axis"] = [wall.axis[0], wall.axis[1]];
      axis[index] = corner;
      const [x, y] = wall.axis[index];
      const moved = corner[0] !== x || corner[1] !== y;
      return { wall, own: { wallId: wall.entityId, end }, axis, moved };
    });
    const isMovedEnd = (ref: WallEndRef) =>
      joined.some(({ own, moved }) => moved && own.wallId === ref.wallId && own.end === ref.end);
    const changedWall = (wall: SceneWall): SceneWall => {
      const connections = { start: [...wall.connections.start], end: [...wall.connections.end] };
      // A moved end leaves the wall ends it was connected to, in both walls.
      for (const end of WALL_ENDS) {
        const own = { wallId: wall.entityId, end };
        connections[end] = connections[end].filter(
          (partner) => !isMovedEnd(own) && !isMovedEnd(partner),
        );
      }
      const join = joined.find(({ own }) => own.wallId === wall.entityId);
      if (join === undefined) {
        return { ...wall, connections };
      }
      const partner = (join === joined[0] ? joined[1] : joined[0]).own;
      const at = connections[join.own.end];
      if (!at.some((other) => other.wallId === partner.wallId && other.end === partner.end)) {
        at.push(partner);
      }
      return { ...wall, axis: join.axis, connections };
    };
    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => ({
        ...scene,
        walls: scene.walls.map(changedWall),
        meshes: scene.meshes.map((mesh) => {
          const join = joined.find((other) => other.wall.entityId === mesh.entityId);
          return join === undefined ? mesh : stretched(mesh, join.wall.axis, join.axis);
        }),
      })),
    };
    if (JSON.stringify(changed) === JSON.stringify(project)) {
      // Like the core: a change that changes no file is no Undo Step.
      return accepted(this.#state(project));
    }
    this.#folders.set(folder, { project: changed, workingChanges: true });
    const entries = this.#record({ name: "Schnittpunkt", before: project, after: changed });
    return accepted(this.#state(changed), entries);
  }

  modelCommit(message: string): Promise<Result<ModelCommit, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project, workingChanges } = open;
    if (message.trim() === "") {
      return error("Ein Model Commit braucht eine Nachricht.");
    }
    // Like the core, which checks the folder again: the diagnostics of the folder count.
    const errorCount = project.diagnostics.filter(
      (diagnostic) => diagnostic.severity === "error",
    ).length;
    if (errorCount > 0) {
      return error(`Kein Model Commit möglich: Das Projekt hat ${errorCount} Fehler.`);
    }
    if (workingChanges !== true) {
      return error("Keine Änderungen");
    }
    const missing = this.#missingAuthorSettings;
    if (missing.length > 0) {
      const verb = missing.length === 1 ? "fehlt" : "fehlen";
      return error(
        `Für den Autor des Model Commits ${verb} in der Git-Konfiguration ${missing.join(" und ")}.`,
      );
    }
    this.#folders.set(folder, { project, workingChanges: false });
    this.#commitCount += 1;
    const commitId = this.#commitCount.toString(16).padStart(40, "0");
    return Promise.resolve({ status: "ok", data: { commitId } });
  }

  changeStoreys(storeys: StoreyEntry[]): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    const unknown = storeys.find(
      (entry) => entry.id !== null && !project.storeys.some((storey) => storey.id === entry.id),
    );
    if (unknown !== undefined) {
      return error(`invalid change: there is no Storey ${unknown.id}`);
    }
    // New IDs in the order of the list, like the kernel never given out twice.
    let storeyNumber = highestNumber(
      project.storeys.map((storey) => storey.id),
      "storey",
      this.#storeyCounters.get(folder) ?? 0,
    );
    const changedStoreys = storeys
      .map((entry): ProjectStorey => {
        if (entry.id !== null) {
          return { id: entry.id, name: entry.name, elevation: entry.elevation, height: entry.height };
        }
        storeyNumber += 1;
        const id = `storey-${String(storeyNumber).padStart(3, "0")}`;
        return { id, name: entry.name, elevation: entry.elevation, height: entry.height };
      })
      .sort((lower, upper) => lower.elevation - upper.elevation);

    const errors = storeyErrors(project, changedStoreys);
    if (errors.length > 0) {
      return blocked(
        this.#state(project),
        "Die Geschosse wurden nicht geändert",
        errors.map(
          (message): ProjectDiagnostic => ({
            severity: "error",
            entityId: null,
            recordPath: "storeys.json",
            message,
          }),
        ),
      );
    }
    const unchanged =
      changedStoreys.length === project.storeys.length &&
      changedStoreys.every((storey, index) => {
        const before = project.storeys[index];
        return (
          storey.id === before.id &&
          storey.name === before.name &&
          storey.elevation === before.elevation &&
          storey.height === before.height
        );
      });
    if (unchanged) {
      // Like the core: a change that changes no file is no Undo Step.
      return accepted(this.#state(project));
    }

    const changed: ProjectState = {
      ...project,
      storeys: changedStoreys,
      // The walls of a Storey follow its new elevation.
      scenes: changedStoreys.map((storey) => {
        const before = project.storeys.find((other) => other.id === storey.id);
        const scene = project.scenes.find((other) => other.storeyId === storey.id);
        const offset = before === undefined ? 0 : storey.elevation - before.elevation;
        return {
          storeyId: storey.id,
          walls: scene?.walls ?? [],
          surfaces: scene?.surfaces ?? [],
          ...MOCK_EMPTY_PLAN,
          meshes: (scene?.meshes ?? []).map((mesh) => ({
            ...mesh,
            positions: mesh.positions.map((value, index) =>
              index % 3 === 2 ? value + offset : value,
            ),
          })),
        };
      }),
    };
    this.#folders.set(folder, { project: changed, workingChanges: true });
    this.#storeyCounters.set(folder, storeyNumber);
    const entries = this.#record({ name: "Geschosse ändern", before: project, after: changed });
    return accepted(this.#state(changed), entries);
  }

  /**
   * Switches the walls `wallIds` to their next Reference Side, with the kernel's texts for
   * no ID and an unknown one. The axis jumps across to the new reference line, rounded like
   * the kernel; the display mesh, the body, stays as it is. A connection whose ends no
   * longer meet dissolves, in both walls.
   */
  switchReferenceSides(wallIds: string[]): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    if (wallIds.length === 0) {
      return error("invalid change: switching the Reference Side needs at least one wall");
    }
    const walls = project.scenes.flatMap((scene) => scene.walls);
    const unknown = wallIds.find((id) => !walls.some((wall) => wall.entityId === id));
    if (unknown !== undefined) {
      return error(`invalid change: ${unknown} is no 3D Object of the project`);
    }

    const parametersBefore = new Map(this.#parameters);
    const parametersAfter = new Map(this.#parameters);
    const switched = new Map<string, SceneWall>();
    for (const wall of walls.filter(({ entityId }) => wallIds.includes(entityId))) {
      const values = this.#wallParameters(project, wall.entityId) ?? {};
      const next = withSettings(values, [
        { key: "referenceSide", value: NEXT_SIDE[String(values.referenceSide)] ?? "left" },
      ]);
      parametersAfter.set(wall.entityId, next);
      const offset = mockReferenceOffset(next, mockLayers(next, wall.thickness)) ?? 0;
      switched.set(wall.entityId, {
        ...withReferenceOffset(wall, offset),
        referenceOffset: offset,
      });
    }
    const after = (wall: SceneWall) => switched.get(wall.entityId) ?? wall;
    // Where an end of a connection lies after the change.
    const pointOf = ({ wallId, end }: WallEndRef) => {
      const wall = walls.find((candidate) => candidate.entityId === wallId);
      return wall === undefined ? undefined : axisPoint(after(wall).axis, end);
    };
    const meet = (own: WallEndRef, partner: WallEndRef) => {
      const [a, b] = [pointOf(own), pointOf(partner)];
      return a === undefined || b === undefined || Math.hypot(a[0] - b[0], a[1] - b[1]) <= 1e-9;
    };
    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => ({
        ...scene,
        walls: scene.walls.map((wall) => {
          const ends = (end: WallEnd) =>
            wall.connections[end].filter((partner) =>
              meet({ wallId: wall.entityId, end }, partner),
            );
          return { ...after(wall), connections: { start: ends("start"), end: ends("end") } };
        }),
      })),
    };
    this.#parameters = parametersAfter;
    this.#folders.set(folder, { project: changed, workingChanges: true });
    const entries = this.#record({
      name: "Bezugsseite ändern",
      before: project,
      after: changed,
      parameters: { before: parametersBefore, after: parametersAfter },
    });
    return accepted(this.#state(changed), entries);
  }

  /**
   * „Auf Geschoss verschieben“ (`copy` false) of the walls `entityIds` to the one Storey in
   * `storeys`, or „Auf Geschoss kopieren“ (`copy` true) to each of `storeys`, with the
   * kernel's texts for what it cannot take. The axes stay; the meshes follow the elevation
   * of the new Storey. Moving dissolves the connections to walls that stay behind, in both
   * walls, and a wall on that Storey already stays, so moving everything to its own Storey
   * is no Undo Step. Copies get new IDs like the kernel's, Storey by Storey, and are
   * connected among themselves as their originals are. The mock has no Top Storeys.
   */
  moveToStoreys(
    entityIds: string[],
    storeys: string[],
    copy: boolean,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    const sceneOf = (wallId: string) =>
      project.scenes.find((scene) => scene.walls.some((wall) => wall.entityId === wallId));
    const unknownWall = entityIds.find((id) => sceneOf(id) === undefined);
    const targets = storeys.map((id) => project.storeys.find((storey) => storey.id === id));
    const unknownStorey = storeys.find((_, index) => targets[index] === undefined);
    if (entityIds.length === 0) {
      return error(
        `invalid change: ${copy ? "copying" : "moving"} to a storey needs at least one 3D Object`,
      );
    }
    if (!copy && storeys.length !== 1) {
      return error("invalid change: moving to a storey needs exactly one storey");
    }
    if (copy && storeys.length === 0) {
      return error("invalid change: copying to storeys needs at least one storey");
    }
    if (unknownStorey !== undefined) {
      return error(`invalid change: there is no Storey ${unknownStorey}`);
    }
    if (unknownWall !== undefined) {
      return error(`invalid change: ${unknownWall} is no 3D Object of the project`);
    }

    const elevationOf = (storeyId: string) =>
      project.storeys.find((storey) => storey.id === storeyId)?.elevation ?? 0;
    const raised = (mesh: SceneMesh, by: number): SceneMesh => ({
      ...mesh,
      positions: mesh.positions.map((value, index) => (index % 3 === 2 ? value + by : value)),
    });
    let changed: ProjectState;
    if (!copy) {
      const target = storeys[0];
      const moving = entityIds.filter((id) => sceneOf(id)?.storeyId !== target);
      if (moving.length === 0) {
        // Like the kernel: a change that changes no file is no Undo Step.
        return accepted(this.#state(project));
      }
      const isMoving = (wallId: string) => moving.includes(wallId);
      const goesAlong = (wallId: string) => entityIds.includes(wallId);
      const movedWalls = project.scenes.flatMap((scene) =>
        scene.walls
          .filter((wall) => isMoving(wall.entityId))
          .map((wall) => withoutConnections(wall, (partner) => !goesAlong(partner.wallId))),
      );
      const movedMeshes = project.scenes.flatMap((scene) =>
        scene.meshes
          .filter((mesh) => isMoving(mesh.entityId))
          .map((mesh) => raised(mesh, elevationOf(target) - elevationOf(scene.storeyId))),
      );
      changed = {
        ...project,
        scenes: project.scenes.map((scene) => ({
          ...scene,
          walls: [
            ...scene.walls
              .filter((wall) => !isMoving(wall.entityId))
              .map((wall) =>
                goesAlong(wall.entityId)
                  ? wall
                  : withoutConnections(wall, (partner) => isMoving(partner.wallId)),
              ),
            ...(scene.storeyId === target ? movedWalls : []),
          ],
          meshes: [
            ...scene.meshes.filter((mesh) => !isMoving(mesh.entityId)),
            ...(scene.storeyId === target ? movedMeshes : []),
          ],
        })),
      };
    } else {
      let wallNumber = highestNumber(
        entityIdsOf(project),
        "wall",
        this.#wallCounters.get(folder) ?? 0,
      );
      const copies = storeys.map((target) => {
        const renamed = new Map(
          entityIds.map((id) => {
            wallNumber += 1;
            return [id, `wall-${String(wallNumber).padStart(3, "0")}`] as const;
          }),
        );
        const rename = (ends: WallEndRef[]) =>
          ends.flatMap(({ wallId, end }) => {
            const copied = renamed.get(wallId);
            return copied === undefined ? [] : [{ wallId: copied, end }];
          });
        const walls = entityIds.flatMap((id) => {
          const wall = sceneOf(id)?.walls.find((candidate) => candidate.entityId === id);
          return wall === undefined
            ? []
            : [
                {
                  ...wall,
                  entityId: renamed.get(id) ?? id,
                  connections: {
                    start: rename(wall.connections.start),
                    end: rename(wall.connections.end),
                  },
                },
              ];
        });
        const meshes = entityIds.flatMap((id) => {
          const scene = sceneOf(id);
          return (scene?.meshes ?? [])
            .filter((mesh) => mesh.entityId === id)
            .map((mesh) => ({
              ...raised(mesh, elevationOf(target) - elevationOf(scene?.storeyId ?? target)),
              entityId: renamed.get(id) ?? id,
            }));
        });
        return { target, walls, meshes };
      });
      changed = {
        ...project,
        scenes: project.scenes.map((scene) => {
          const here = copies.filter(({ target }) => target === scene.storeyId);
          return {
            ...scene,
            walls: [...scene.walls, ...here.flatMap(({ walls }) => walls)],
            meshes: [...scene.meshes, ...here.flatMap(({ meshes }) => meshes)],
          };
        }),
      };
      this.#wallCounters.set(folder, wallNumber);
    }
    this.#folders.set(folder, { project: changed, workingChanges: true });
    const entries = this.#record({
      name: copy ? "Auf Geschoss kopieren" : "Auf Geschoss verschieben",
      before: project,
      after: changed,
    });
    return accepted(this.#state(changed), entries);
  }

  /**
   * „Nach Kriterien auswählen“ like the core, on what the mock knows of each wall: its type
   * `wall`, Layer, Assembly, Building Material (`materialRef`; the mock Assemblies have
   * none), Base Storey, height and thickness; the mock walls have no name, so `name` hits
   * only with `isNot`. Invalid criteria are an error in the kernel's words. Changes nothing.
   */
  selectByCriteria(
    criteria: Criterion[],
    storey: string | null,
  ): Promise<Result<string[], ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    for (const [index, criterion] of criteria.entries()) {
      const problem = criterionProblem(criterion);
      if (problem !== null) {
        return error(`invalid criteria: criterion ${index + 1}: ${problem}`);
      }
    }
    // Like the core, nothing on a hidden or locked Layer (#171).
    const unselectable = this.#wallsOnLayers(
      open.project,
      (layer) => layer.values.visible === false || layer.values.locked === true,
    );
    const hits = open.project.scenes
      .filter((scene) => storey === null || scene.storeyId === storey)
      .flatMap((scene) =>
        scene.walls
          .filter((wall) => !unselectable.has(wall.entityId))
          .filter((wall) => {
            const values = this.#wallParameters(open.project, wall.entityId) ?? {};
            const assembly = typeof values.assemblyRef === "string" ? values.assemblyRef : null;
            const properties: CriterionProperties = {
              type: "wall",
              layer: typeof values.layerRef === "string" ? values.layerRef : null,
              assembly,
              buildingMaterial:
                assembly === null && typeof values.materialRef === "string"
                  ? values.materialRef
                  : null,
              storey: scene.storeyId,
              height: typeof values.height === "number" ? values.height : null,
              thickness: wall.thickness,
              name: null,
            };
            return criteria.every((criterion) => criterionHolds(criterion, properties));
          })
          .map((wall) => wall.entityId),
      );
    return Promise.resolve({ status: "ok", data: hits });
  }

  /**
   * „Transformieren“ like the kernel, „Drehen“ and „Spiegeln“: the axes and meshes of the
   * walls `entityIds` turn about the centre, x and y rounded to 1e-9 m, z stays; a connection
   * to a wall not turned dissolves, in both walls. A rotation by a multiple of 360° changes
   * nothing and is no Undo Step, otherwise it is „Drehen“. „Spiegeln“ mirrors the axes at
   * the line and swaps start and end, connections included, and is „Spiegeln“. The kernel's
   * invalid changes the UI can send are errors in its wording; the mock knows walls only by
   * their meshes, so it has neither Subblocks nor components without an axis. „Verschieben“
   * moves them by the offset and is „Verschieben“. „Erhöhen“ goes to {@link #raiseObjects}.
   * With `copies` ≥ 1 the walls stay and copies are made instead, the Undo Step „Kopieren“
   * (see {@link #copies}).
   */
  transformObjects(transform: ObjectTransform): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#transformObjects(transform, "Kopieren");
  }

  /**
   * „Multiplizieren“ like the orchestrator (#148): the copies of {@link transformObjects},
   * `copies` rounds of them in one change, the one Undo Step „Multiplizieren“; no copies are
   * its error.
   */
  multiplyObjects(transform: ObjectTransform): Promise<Result<ChangeResult, ErrorMessage>> {
    if (transform.copies === 0) {
      return error("Multiplizieren braucht mindestens eine Kopie.");
    }
    return this.#transformObjects(transform, "Multiplizieren");
  }

  /**
   * {@link transformObjects}, with copies the Undo Step `copyStep`: „Kopieren“, or
   * „Multiplizieren“ for a row.
   */
  #transformObjects(
    { entityIds, transformation, copies }: ObjectTransform,
    copyStep: string,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    if (transformation.kind === "raise") {
      return this.#raiseObjects(entityIds, transformation.difference, copies, copyStep);
    }
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    const shown = new Set(
      project.scenes.flatMap((scene) => scene.meshes.map((mesh) => mesh.entityId)),
    );
    const unknown = entityIds.find((id) => !shown.has(id));
    const { gerund, step } = transformWording(transformation);
    if (entityIds.length === 0) {
      return error(`invalid change: ${gerund} needs at least one 3D Object`);
    }
    if (unknown !== undefined) {
      return error(`invalid change: ${unknown} is no 3D Object of the project`);
    }
    if (copies !== 0) {
      if (transformation.kind === "mirror" && copies > 1) {
        return error("invalid change: mirroring makes at most one copy");
      }
      return this.#copies(folder, project, entityIds, transformation, copies, copyStep);
    }
    if (isIdentity(transformation)) {
      return accepted(this.#state(project));
    }

    const isTurned = (wallId: string) => entityIds.includes(wallId);
    const point = ([x, y]: readonly number[]) => transformedPoint(transformation, x, y);
    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => ({
        ...scene,
        walls: scene.walls.map((wall) =>
          transformation.kind === "mirror" && isTurned(wall.entityId)
            ? mirroredWall(withoutConnections(wall, (partner) => !isTurned(partner.wallId)), point)
            : isTurned(wall.entityId)
            ? {
                ...withoutConnections(wall, (partner) => !isTurned(partner.wallId)),
                axis: [point(wall.axis[0]), point(wall.axis[1])],
              }
            : withoutConnections(wall, (partner) => isTurned(partner.wallId)),
        ),
        meshes: scene.meshes.map((mesh) => {
          if (!isTurned(mesh.entityId)) {
            return mesh;
          }
          if (transformation.kind === "mirror") {
            const wall = scene.walls.find((candidate) => candidate.entityId === mesh.entityId);
            return wall === undefined ? mesh : rebuiltMesh(mesh, mirroredWall(wall, point));
          }
          const positions = [...mesh.positions];
          for (let index = 0; index + 1 < positions.length; index += 3) {
            [positions[index], positions[index + 1]] = point([
              positions[index],
              positions[index + 1],
            ]);
          }
          return { ...mesh, positions };
        }),
      })),
    };
    this.#folders.set(folder, { project: changed, workingChanges: true });
    const entries = this.#record({ name: step, before: project, after: changed });
    return accepted(this.#state(changed), entries);
  }

  /**
   * „Erhöhen“ like the kernel: the meshes of the walls `entityIds` go up by `difference`
   * metres (down if negative), z rounded to 1e-9 m, and their base offset changes by it; the
   * plan and every connection stay. 0 changes nothing and is no Undo Step, otherwise it is
   * „Erhöhen“. With `copies` ≥ 1 the walls stay and raised copies are made instead (see
   * {@link #copies}). The kernel's invalid changes the UI can send are errors in its wording.
   */
  #raiseObjects(
    entityIds: string[],
    difference: number,
    copies: number,
    copyStep: string,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    if (entityIds.length === 0) {
      return error("invalid change: raising needs at least one 3D Object");
    }
    const before = new Map(this.#parameters);
    const after = new Map(this.#parameters);
    for (const id of entityIds) {
      const values = this.#wallParameters(project, id);
      if (values === null) {
        return error(`invalid change: ${id} is no 3D Object of the project`);
      }
      const offset = typeof values.baseOffset === "number" ? values.baseOffset : 0;
      after.set(id, { ...values, baseOffset: roundCoordinate(offset + difference) });
    }
    if (copies !== 0) {
      return this.#copies(
        folder,
        project,
        entityIds,
        { kind: "raise", difference },
        copies,
        copyStep,
      );
    }
    if (difference === 0) {
      return accepted(this.#state(project));
    }

    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => ({
        ...scene,
        meshes: scene.meshes.map((mesh) =>
          entityIds.includes(mesh.entityId)
            ? {
                ...mesh,
                positions: mesh.positions.map((value, index) =>
                  index % 3 === 2 ? roundCoordinate(value + difference) : value,
                ),
              }
            : mesh,
        ),
      })),
    };
    this.#parameters = after;
    this.#folders.set(folder, { project: changed, workingChanges: true });
    const entries = this.#record({
      name: "Erhöhen",
      before: project,
      after: changed,
      parameters: { before, after },
    });
    return accepted(this.#state(changed), entries);
  }

  /**
   * „Stutzen“ like the kernel (see {@link trimmedPart}): the part of the wall `wallId` around
   * `point` is cut off up to the crossing walls of its scene. A trimmed end leaves its
   * connections; a middle piece leaves a second wall with the next ID, which takes over the
   * connections of the old end and the T joints on the body beyond it. A new end is
   * connected to the crossing wall as a T, or as a corner on an end of it; a T joint whose end
   * no longer lies on the trimmed wall dissolves. The kernel's invalid changes are errors
   * with its text. The mock has no windows or doors, so nothing is blocked.
   */
  trimWall({ wallId, point }: WallTrim): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    const scene = project.scenes.find((candidate) =>
      candidate.walls.some((wall) => wall.entityId === wallId),
    );
    const wall = scene?.walls.find((candidate) => candidate.entityId === wallId);
    if (scene === undefined || wall === undefined) {
      return error(`invalid change: ${wallId} is no wall of the project`);
    }
    const part = trimmedPart(wall, point, scene.walls);
    if (part === "arc") {
      return error(`invalid change: trimming ${wallId} comes later for arc walls`);
    }
    if (part === "outside") {
      return error(
        `invalid change: the point (${point[0]}, ${point[1]}) does not lie beside the axis of ${wallId} between its ends`,
      );
    }
    if (part === "uncrossed") {
      return error(
        `invalid change: no other wall of its storey crosses the reference line of ${wallId}, so there is nothing to trim`,
      );
    }

    const {
      walls,
      connectionsOf,
      onBody,
      bodyOf,
      connect,
      untee,
      leave,
      alongOf,
      dissolveDetached,
      tidy,
    } = connectionEdits(scene.walls);
    const connectAt = (own: WallEndRef, cut: TrimCut) => {
      for (const id of cut.wallIds) {
        const other = walls.get(id)!;
        const corner = WALL_ENDS.find((end) => {
          const [x, y] = axisPoint(other.axis, end);
          return Math.hypot(x - cut.point[0], y - cut.point[1]) <= 1e-9;
        });
        if (corner !== undefined) {
          connect(own, { wallId: id, end: corner });
        } else {
          onBody(own).push(id);
          bodyOf(id).push(own);
        }
      }
    };

    let added: SceneWall | null = null;
    let wallNumber: number | null = null;
    const trimmed = walls.get(wallId)!;
    if (part.from !== null && part.to !== null) {
      const next = this.#nextWall(folder, project);
      wallNumber = next.wallNumber;
      const newId = next.wallId;
      const oldEnd: WallEndRef = { wallId, end: "end" };
      const newEnd: WallEndRef = { wallId: newId, end: "end" };
      walls.set(newId, {
        ...wall,
        entityId: newId,
        axis: [part.to.point, wall.axis[1]],
        connections: { start: [], end: [] },
      });
      trimmed.axis = [wall.axis[0], part.from.point];
      // The old end hands its connections over to the end of the new wall.
      for (const partner of trimmed.connections.end) {
        const at = connectionsOf(partner.wallId);
        at[partner.end] = at[partner.end].map((other) => (sameEnd(oldEnd)(other) ? newEnd : other));
      }
      connectionsOf(newId).end = trimmed.connections.end;
      trimmed.connections.end = [];
      for (const through of onBody(oldEnd)) {
        connectionsOf(through).body = bodyOf(through).map((end) =>
          sameEnd(oldEnd)(end) ? newEnd : end,
        );
        onBody(newEnd).push(through);
      }
      onBody(oldEnd).length = 0;
      // The T joints on the body beyond the middle piece go over to the new wall.
      for (const butting of [...bodyOf(wallId)]) {
        if (alongOf(butting, wall.axis) > part.to.along + 1e-9) {
          untee(butting, wallId);
          onBody(butting).push(newId);
          bodyOf(newId).push(butting);
        }
      }
      dissolveDetached(wallId);
      dissolveDetached(newId);
      connectAt(oldEnd, part.from);
      connectAt({ wallId: newId, end: "start" }, part.to);
      added = walls.get(newId)!;
    } else {
      const own: WallEndRef = { wallId, end: part.to === null ? "end" : "start" };
      const cut = (part.from ?? part.to)!;
      const axis: SceneWall["axis"] = [wall.axis[0], wall.axis[1]];
      axis[endIndex(own.end)] = cut.point;
      trimmed.axis = axis;
      leave(own);
      dissolveDetached(wallId);
      connectAt(own, cut);
    }
    tidy();

    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((candidate) => {
        if (candidate !== scene) {
          return candidate;
        }
        const mesh = candidate.meshes.find((other) => other.entityId === wallId);
        return {
          ...candidate,
          walls: [
            ...candidate.walls.map((other) => walls.get(other.entityId) ?? other),
            ...(added === null ? [] : [added]),
          ],
          meshes: [
            ...candidate.meshes.map((other) =>
              other.entityId === wallId ? rebuiltMesh(other, trimmed) : other,
            ),
            ...(mesh === undefined || added === null ? [] : [rebuiltMesh(mesh, added)]),
          ],
        };
      }),
    };
    this.#folders.set(folder, { project: changed, workingChanges: true });
    if (wallNumber !== null) {
      this.#wallCounters.set(folder, wallNumber);
    }
    const entries = this.#record({ name: "Stutzen", before: project, after: changed });
    return accepted(this.#state(changed), entries);
  }

  /**
   * Offsets the wall `wallId` like the kernel („Versetzen“): both axis points go `distance`
   * across to its left (radially on an arc, which keeps its arc angle), rounded to 1e-9 m.
   * At each end the straight neighbours follow to where their line crosses the new one (the
   * first places the end; on an arc only a radial neighbour, through the new end) and stay
   * connected; every other connection whose ends no longer meet dissolves, and so does
   * every T joint on the body of the offset wall. Unlike the kernel, the T joints of its own
   * ends stay. With the kernel's texts for the invalid changes; a distance of 0 is no Undo
   * Step.
   */
  offsetWall(wallId: string, distance: number): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    if (!Number.isFinite(distance)) {
      return error(
        `invalid change: offsetting ${wallId} needs a finite distance, not ${distance}`,
      );
    }
    const walls = project.scenes.flatMap((scene) => scene.walls);
    const wall = walls.find((candidate) => candidate.entityId === wallId);
    if (wall === undefined) {
      return error(`invalid change: ${wallId} is no wall of the project`);
    }
    if (distance === 0) {
      return accepted(this.#state(project));
    }
    const arc = axisArc(wall);
    if (arc !== null && arc.radius - Math.sign(arc.sweep) * distance <= 1e-9) {
      return error(
        `invalid change: offsetting the arc wall ${wallId} by ${distance} m reaches the centre of its arc`,
      );
    }

    // The new axes of the walls that change, the offset wall last.
    const moved = new Map(
      [...offsetAxes(wall, distance, walls)].map(
        ([id, [[startX, startY], [endX, endY]]]): [string, SceneWall["axis"]] => [
          id,
          [
            [startX, startY],
            [endX, endY],
          ],
        ],
      ),
    );

    const pointOf = ({ wallId: id, end }: WallEndRef) => {
      const found = walls.find((candidate) => candidate.entityId === id);
      return found === undefined ? undefined : axisPoint(moved.get(id) ?? found.axis, end);
    };
    const meet = (own: WallEndRef, partner: WallEndRef) => {
      const [a, b] = [pointOf(own), pointOf(partner)];
      return a === undefined || b === undefined || Math.hypot(a[0] - b[0], a[1] - b[1]) <= 1e-9;
    };
    const changedWall = (other: SceneWall): SceneWall => {
      const ends = (end: WallEnd) =>
        other.connections[end].filter((partner) => meet({ wallId: other.entityId, end }, partner));
      const { body, startOnBody, endOnBody } = other.connections;
      const notOffset = (ids: string[]) => ids.filter((id) => id !== wallId);
      return {
        ...other,
        axis: moved.get(other.entityId) ?? other.axis,
        connections: {
          start: ends("start"),
          end: ends("end"),
          ...(startOnBody === undefined ? {} : { startOnBody: notOffset(startOnBody) }),
          ...(endOnBody === undefined ? {} : { endOnBody: notOffset(endOnBody) }),
          ...(body === undefined || other.entityId === wallId ? {} : { body }),
        },
      };
    };
    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => {
        const changedWalls = scene.walls.map(changedWall);
        return {
          ...scene,
          walls: changedWalls,
          meshes: scene.meshes.map((mesh) => {
            const offset = changedWalls.find(({ entityId }) => entityId === mesh.entityId);
            return offset === undefined || !moved.has(mesh.entityId)
              ? mesh
              : rebuiltMesh(mesh, offset);
          }),
        };
      }),
    };
    this.#folders.set(folder, { project: changed, workingChanges: true });
    const entries = this.#record({ name: "Versetzen", before: project, after: changed });
    return accepted(this.#state(changed), entries);
  }

  /**
   * „Anpassen“ like the kernel (see {@link adjustedWalls}): the end of each of the walls
   * `wallIds` nearer to the wall `targetWall` goes onto the line through its reference line
   * and is connected to it as a T, or as a corner on an end of it; a moved end leaves its
   * connections, and a T joint whose end no longer lies on an adjusted wall dissolves. Walls
   * parallel to the target stay as they are, and the notice names them. The kernel's invalid
   * changes are errors with its text. The mock adjusts only walls of the target's Storey and
   * has no windows or doors, so nothing is blocked.
   */
  adjustWalls({ wallIds, targetWall }: WallAdjust): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    if (wallIds.length === 0) {
      return error("invalid change: adjusting needs at least one wall");
    }
    const scene = project.scenes.find((candidate) =>
      candidate.walls.some((wall) => wall.entityId === targetWall),
    );
    const target = scene?.walls.find((wall) => wall.entityId === targetWall);
    if (scene === undefined || target === undefined) {
      return error(`invalid change: ${targetWall} is no wall of the project`);
    }
    if ((target.arcAngle ?? 0) !== 0) {
      return error(`invalid change: adjusting to ${targetWall} comes later for arc walls`);
    }
    const walls: SceneWall[] = [];
    for (const id of wallIds) {
      if (id === targetWall) {
        return error(`invalid change: ${id} is the target wall and cannot be adjusted to itself`);
      }
      const wall = scene.walls.find((candidate) => candidate.entityId === id);
      if (wall === undefined) {
        return error(`invalid change: ${id} is no wall of the project`);
      }
      if ((wall.arcAngle ?? 0) !== 0) {
        return error(`invalid change: adjusting ${id} comes later for arc walls`);
      }
      walls.push(wall);
    }

    const { adjusted, parallel } = adjustedWalls(walls, target);
    const edits = connectionEdits(scene.walls);
    for (const { wall, axis } of adjusted) {
      const [[startX, startY], [endX, endY]] = axis;
      edits.walls.get(wall.entityId)!.axis = [
        [startX, startY],
        [endX, endY],
      ];
    }
    for (const { wall, end, moved } of adjusted) {
      if (moved) {
        edits.leave({ wallId: wall.entityId, end });
      }
    }
    for (const { wall } of adjusted) {
      edits.dissolveDetached(wall.entityId);
    }
    for (const { wall, end, joint } of adjusted) {
      const own: WallEndRef = { wallId: wall.entityId, end };
      if (joint?.kind === "corner") {
        edits.connect(own, { wallId: targetWall, end: joint.end });
      } else if (joint?.kind === "tee") {
        edits.tee(own, targetWall);
      }
    }
    edits.tidy();
    const notice =
      parallel.length === 0
        ? null
        : `Parallel zur Ziel-Wand und daher nicht angepasst: ${parallel.join(", ")}.`;

    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((candidate) =>
        candidate !== scene
          ? candidate
          : {
              ...candidate,
              walls: candidate.walls.map((other) => edits.walls.get(other.entityId) ?? other),
              meshes: candidate.meshes.map((mesh) =>
                adjusted.some(({ wall, moved }) => moved && wall.entityId === mesh.entityId)
                  ? rebuiltMesh(mesh, edits.walls.get(mesh.entityId)!)
                  : mesh,
              ),
            },
      ),
    };
    if (JSON.stringify(changed) === JSON.stringify(project)) {
      // Like the core: a change that changes no file is no Undo Step.
      return accepted(this.#state(project), [], notice);
    }
    this.#folders.set(folder, { project: changed, workingChanges: true });
    const entries = this.#record({ name: "Anpassen", before: project, after: changed });
    return accepted(this.#state(changed), entries, notice);
  }

  /**
   * „Wände anlegen“ like the core: each wall as with {@link createWall}, in their order, and
   * in a chain connected end to start (closed, the last one to the first one as well), all
   * as the one Undo Step „Wände anlegen“. Blocked as a whole, with the errors of the first
   * wall that is blocked, and then nothing changes.
   */
  async createWalls(
    walls: NewWall[],
    chain: WallChain,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    // The kernel's invalid changes, in its wording.
    if (walls.length === 0) {
      return error("invalid change: creating walls needs at least one wall");
    }
    if (chain === "closed" && walls.length < 3) {
      return error(`invalid change: a closed chain needs at least three walls, not ${walls.length}`);
    }
    const { folder, project } = open;
    const undoSteps = [...this.#undoSteps];
    const redoSteps = this.#redoSteps;
    const counter = this.#wallCounters.get(folder);
    const parameters = this.#parameters;
    const ids: string[] = [];
    // The first notice of a value that fell back, and the Layer of each wall.
    let fallback: string | null = null;
    const layers: (ParameterValue | null | undefined)[] = [];
    for (const [index, wall] of walls.entries()) {
      // Each wall back to the one before, and the last one to the first one: the mock
      // writes the connection back into the partner, which is there already.
      const chained = chain !== "unchained";
      const start = [
        ...(wall.connections?.start ?? []),
        ...(chained && index > 0 ? [{ wallId: ids[index - 1], end: "end" as const }] : []),
      ];
      const end = [
        ...(wall.connections?.end ?? []),
        ...(chain === "closed" && index === walls.length - 1
          ? [{ wallId: ids[0], end: "start" as const }]
          : []),
      ];
      const current = this.#openProject()?.project ?? project;
      ids.push(this.#nextWall(folder, current).wallId);
      const answer = await this.createWall({
        ...wall,
        connections: { ...wall.connections, start, end },
      });
      if (answer.status === "error" || answer.data.status === "blocked") {
        this.#folders.set(folder, { project, workingChanges: open.workingChanges });
        this.#undoSteps = undoSteps;
        this.#redoSteps = redoSteps;
        if (counter === undefined) {
          this.#wallCounters.delete(folder);
        } else {
          this.#wallCounters.set(folder, counter);
        }
        this.#parameters = parameters;
        if (answer.status === "error") {
          return answer;
        }
        return blocked(
          this.#state(project),
          "Die Wände wurden nicht angelegt",
          answer.data.report.slice(project.diagnostics.length),
        );
      }
      const { values, notice } = newWallValues(wall.parameters, this.#layerOptions());
      fallback ??= notice;
      layers.push(values.layerRef ?? MOCK_LAYERS[0].value);
    }
    const changed = this.#openProject()?.project ?? project;
    this.#undoSteps = undoSteps;
    const entries = this.#record({ name: "Wände anlegen", before: project, after: changed });
    return accepted(this.#state(changed), entries, this.#newWallsNotice(fallback, layers));
  }

  /**
   * The copies of „Transformieren“ like the kernel (#147): `copies` rounds of copies of the
   * walls `entityIds` in `project`, round `i` with `transformation` applied `i` times, each
   * copy with the next wall ID, round by round in the order of `entityIds`. Connections
   * among the originals go over to the copies of the same round, every other one is left
   * out. The originals stay as they are; the Undo Step is `stepName`, „Kopieren“ or
   * „Multiplizieren“.
   */
  #copies(
    folder: string,
    project: ProjectState,
    entityIds: readonly string[],
    transformation: Transformation,
    copies: number,
    stepName: string,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    let wallNumber = highestNumber(
      entityIdsOf(project),
      "wall",
      this.#wallCounters.get(folder) ?? 0,
    );
    const rounds = Array.from({ length: copies }, (_, index) => ({
      step: timesOver(transformation, index + 1),
      renamed: new Map(
        entityIds.map((id) => {
          wallNumber += 1;
          return [id, `wall-${String(wallNumber).padStart(3, "0")}`] as const;
        }),
      ),
    }));
    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => {
        const walls: SceneWall[] = [];
        const meshes: SceneMesh[] = [];
        for (const { step, renamed } of rounds) {
          const rename = (ends: readonly WallEndRef[]) =>
            ends.flatMap(({ wallId, end }) => {
              const copied = renamed.get(wallId);
              return copied === undefined ? [] : [{ wallId: copied, end }];
            });
          for (const wall of scene.walls) {
            const id = renamed.get(wall.entityId);
            if (id === undefined) {
              continue;
            }
            const copy = transformedWall(wall, step);
            walls.push({
              ...copy,
              entityId: id,
              connections: {
                start: rename(copy.connections.start),
                end: rename(copy.connections.end),
              },
            });
            const mesh = scene.meshes.find((candidate) => candidate.entityId === wall.entityId);
            if (mesh !== undefined) {
              meshes.push({ ...transformedMesh(mesh, wall, step), entityId: id });
            }
          }
        }
        return {
          ...scene,
          walls: [...scene.walls, ...walls],
          meshes: [...scene.meshes, ...meshes],
        };
      }),
    };
    this.#folders.set(folder, { project: changed, workingChanges: true });
    this.#wallCounters.set(folder, wallNumber);
    const entries = this.#record({ name: stepName, before: project, after: changed });
    return accepted(this.#state(changed), entries);
  }

  /**
   * „Teilen“ like the kernel (`split_objects.rs`): each of the walls `entityIds` that the
   * infinite line `line` crosses strictly between the ends of its reference line falls apart
   * at each crossing (see {@link lineCuts}); the wall keeps its ID up to the first cut, each
   * further part is a new wall with its measures and its share of the arc angle, the parts
   * are connected, and the connections of the old end go over to the last part, in the
   * partners as well. A wall the line does not cross stays. No ID, an unknown one, a line of
   * two same points and a line that crosses none are the kernel's errors.
   */
  splitObjects(
    entityIds: string[],
    line: [[number, number], [number, number]],
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    if (entityIds.length === 0) {
      return error("invalid change: splitting needs at least one wall");
    }
    const [[fromX, fromY], [toX, toY]] = line;
    if (fromX === toX && fromY === toY) {
      return error(
        `invalid change: the line through (${fromX}, ${fromY}) and (${toX}, ${toY}) needs two different points`,
      );
    }
    const wallOf = (state: ProjectState, id: string) =>
      state.scenes.flatMap((scene) => scene.walls).find((wall) => wall.entityId === id);
    const unknown = entityIds.find((id) => wallOf(project, id) === undefined);
    if (unknown !== undefined) {
      return error(`invalid change: ${unknown} is no wall of the project`);
    }

    let changed = project;
    for (const wallId of new Set(entityIds)) {
      const wall = wallOf(changed, wallId);
      const cuts = wall === undefined ? [] : lineCuts(wall, line[0], line[1]);
      if (wall === undefined || cuts.length === 0) {
        continue;
      }
      const ids = [wallId];
      for (const _cut of cuts) {
        const { wallNumber, wallId: newId } = this.#nextWall(folder, changed);
        this.#wallCounters.set(folder, wallNumber);
        ids.push(newId);
      }
      const oldEnd: WallEndRef = { wallId, end: "end" };
      const last: WallEndRef = { wallId: ids[cuts.length], end: "end" };
      const parts = wallParts(wall, cuts).map(
        ({ axis: [start, end], arcAngle }, index): SceneWall => ({
          ...wall,
          entityId: ids[index],
          axis: [
            [start[0], start[1]],
            [end[0], end[1]],
          ],
          ...(arcAngle === undefined ? {} : { arcAngle }),
          connections: {
            start: index === 0 ? wall.connections.start : [{ wallId: ids[index - 1], end: "end" }],
            end:
              index === cuts.length
                ? wall.connections.end
                : [{ wallId: ids[index + 1], end: "start" }],
          },
        }),
      );
      const handedOver = (partners: readonly WallEndRef[]) =>
        partners.map((partner) => (sameEnd(oldEnd)(partner) ? last : partner));
      const after = (other: SceneWall): SceneWall =>
        other.entityId === wallId
          ? parts[0]
          : {
              ...other,
              connections: {
                ...other.connections,
                start: handedOver(other.connections.start),
                end: handedOver(other.connections.end),
              },
            };
      changed = {
        ...changed,
        scenes: changed.scenes.map((scene) => {
          const mesh = scene.meshes.find((candidate) => candidate.entityId === wallId);
          const here = scene.walls.some((candidate) => candidate.entityId === wallId);
          return {
            ...scene,
            walls: [...scene.walls.map(after), ...(here ? parts.slice(1) : [])],
            meshes: [
              ...scene.meshes.map((other) =>
                other.entityId === wallId ? rebuiltMesh(other, parts[0]) : other,
              ),
              ...(mesh === undefined ? [] : parts.slice(1).map((part) => rebuiltMesh(mesh, part))),
            ],
          };
        }),
      };
    }
    if (changed === project) {
      return error(
        `invalid change: the line through (${fromX}, ${fromY}) and (${toX}, ${toY}) crosses none of the walls ${entityIds.join(", ")} between the ends of its reference line`,
      );
    }
    this.#folders.set(folder, { project: changed, workingChanges: true });
    const entries = this.#record({ name: "Teilen", before: project, after: changed });
    return accepted(this.#state(changed), entries);
  }

  /**
   * „Kante krümmen“ like the kernel: the wall gets the arc angle of the arc through the ends
   * of its axis and `through`, rounded to 1e-9°, 0 for a point on the chord between the
   * ends; its axis and the connections at its ends stay, a T joint on its body whose end no
   * longer lies on the reference line dissolves in both walls, and its mesh is built anew.
   * The same arc again is no Undo Step. An unknown ID and a point on the line of the axis
   * outside the wall are an error with the kernel's text.
   */
  curveWall({ wallId, through }: WallCurve): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder, project } = open;
    const wall = project.scenes
      .flatMap((scene) => scene.walls)
      .find((candidate) => candidate.entityId === wallId);
    if (wall === undefined) {
      return error(`invalid change: ${wallId} is no wall of the project`);
    }
    const [[startX, startY], [endX, endY]] = wall.axis;
    const length = axisLength(wall.axis);
    const along =
      ((through[0] - startX) * (endX - startX) + (through[1] - startY) * (endY - startY)) / length;
    let arcAngle = 0;
    if (!onLineOfAxis(wall.axis, through)) {
      arcAngle = Math.round(arcAngleThrough(wall.axis, through) * 1e9) / 1e9 + 0;
    } else if (!(along > COLLINEAR_TOLERANCE && along < length - COLLINEAR_TOLERANCE)) {
      return error(
        `invalid change: no arc of ${wallId} runs through (${through[0]}, ${through[1]}): it lies on the line of its axis, but not between its ends`,
      );
    }
    if (arcAngle === wall.arcAngle) {
      return accepted(this.#state(project));
    }

    const walls = project.scenes.flatMap((scene) => scene.walls);
    const detached = (wall.connections.body ?? []).filter(({ wallId: butting, end }) => {
      const other = walls.find((candidate) => candidate.entityId === butting);
      if (other === undefined) {
        return false;
      }
      const [x, y] = axisPoint(other.axis, end);
      const { along, across, length } = alongAndAcross({ axis: wall.axis, arcAngle }, { x, y });
      return !(Math.abs(across) <= 1e-9 && along > 1e-9 && along < length - 1e-9);
    });
    const curved: SceneWall = {
      ...wall,
      arcAngle,
      connections: {
        ...wall.connections,
        body: (wall.connections.body ?? []).filter((tee) => !detached.includes(tee)),
      },
    };
    const after = (other: SceneWall): SceneWall => {
      if (other.entityId === wallId) {
        return curved;
      }
      const loosened = (end: WallEnd) => {
        const throughs =
          end === "start" ? other.connections.startOnBody : other.connections.endOnBody;
        const loose = detached.some(sameEnd({ wallId: other.entityId, end }));
        return throughs?.filter((through) => through !== wallId || !loose);
      };
      return detached.some((tee) => tee.wallId === other.entityId)
        ? {
            ...other,
            connections: {
              ...other.connections,
              startOnBody: loosened("start"),
              endOnBody: loosened("end"),
            },
          }
        : other;
    };
    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => ({
        ...scene,
        walls: scene.walls.map(after),
        meshes: scene.meshes.map((mesh) =>
          mesh.entityId === wallId ? rebuiltMesh(mesh, curved) : mesh,
        ),
      })),
    };
    this.#folders.set(folder, { project: changed, workingChanges: true });
    const entries = this.#record({ name: "Kante krümmen", before: project, after: changed });
    return accepted(this.#state(changed), entries);
  }

  /** The Layers the mock has now, as options; a missing Layer falls back to the first (#177). */
  #layerOptions(): { value: string; label: string }[] {
    return this.#attributes.layer.map(({ id, values }) => ({
      value: id,
      label: String(values.name),
    }));
  }

  /** `list` with the Layers the mock has now as the options of `layerRef` (#177). */
  #withLayerOptions(list: ParameterDefinition[]): ParameterDefinition[] {
    return list.map((parameter) =>
      parameter.key === "layerRef" ? { ...parameter, options: this.#layerOptions() } : parameter,
    );
  }

  /**
   * The notice of „Wand anlegen“ and „Wände anlegen“ like the core's: `fallback`, the notice
   * of the values that fell back, then, for the new walls on `layers` that lie on a hidden
   * Layer (#177), „Die neue Wand liegt auf dem ausgeblendeten Layer „Möbel“ und ist nicht zu
   * sehen.“ (for several „Die neuen Wände liegen … und sind …“); `null` without either.
   */
  #newWallsNotice(
    fallback: string | null,
    layers: readonly (ParameterValue | null | undefined)[],
  ): string | null {
    const hidden = layers.flatMap((layerRef) =>
      this.#attributes.layer.filter(
        (layer) => layer.id === layerRef && layer.values.visible === false,
      ),
    );
    const names = [...new Set(hidden.map((layer) => `„${String(layer.values.name ?? "")}“`))];
    const where =
      names.length === 1
        ? `dem ausgeblendeten Layer ${names[0]}`
        : `den ausgeblendeten Layern ${names.join(", ")}`;
    const notice =
      hidden.length === 0
        ? null
        : hidden.length === 1
          ? `Die neue Wand liegt auf ${where} und ist nicht zu sehen.`
          : `Die neuen Wände liegen auf ${where} und sind nicht zu sehen.`;
    return fallback === null ? notice : notice === null ? fallback : `${fallback} ${notice}`;
  }

  /** `list` with the Surfaces the mock has now as the options of each Surface field (#187). */
  #withSurfaceOptions(list: ParameterDefinition[]): ParameterDefinition[] {
    const surfaces = this.#attributes.surface.map(({ id, values }) => ({
      value: id,
      label: String(values.name),
    }));
    return list.map((parameter) =>
      parameter.attributeKind === "surface" ? { ...parameter, options: surfaces } : parameter,
    );
  }

  /**
   * Gesperrter Layer (#171) like the kernel: for the first pair of a wall ID and a Layer it
   * is or will be on that is locked, the error „Die Wand wall-002 liegt auf dem gesperrten
   * Layer „Tragwerk““; none if no Layer is locked.
   */
  #lockErrors(
    walls: readonly (readonly [string, ParameterValue | null | undefined])[],
  ): ProjectDiagnostic[] {
    for (const [wallId, layerRef] of walls) {
      const layer = this.#attributes.layer.find(
        (entry) => entry.id === layerRef && entry.values.locked === true,
      );
      if (layer !== undefined) {
        const name = String(layer.values.name ?? "");
        return [
          {
            severity: "error",
            entityId: wallId,
            recordPath: `objects/${wallId}/object.json`,
            message: `Die Wand ${wallId} liegt auf dem gesperrten Layer „${name}“`,
          },
        ];
      }
    }
    return [];
  }

  /**
   * Like the core (#185): draws the floor plan of `storeyId` with the Pen Set `penSetId`
   * (`null`: the first again), for the session only: no Working Change, no Undo Step.
   */
  choosePlanPenSet(
    storeyId: string,
    penSetId: string | null,
  ): Promise<Result<ProjectState, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    if (penSetId === null) {
      this.#planPenSets.delete(storeyId);
    } else {
      this.#planPenSets.set(storeyId, penSetId);
    }
    return Promise.resolve({ status: "ok", data: this.#state(open.project) });
  }

  /** The Bauteil-Liste (#224): see {@link mockComponentList}. */
  componentList(): Promise<Result<ComponentEntry[], ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    return Promise.resolve({
      status: "ok",
      data: mockComponentList(open.project, open.components, this.#lockedForAi),
    });
  }

  /** An order to the AI (#217): see {@link MockAi}; whatever it asks, the next answer. */
  sendAiOrder(_order: AiOrder, _attachments?: AiOrderAttachments | null): Promise<number> {
    return Promise.resolve(this.#ai.send(this.#openFolder !== null));
  }

  cancelAiOrder(orderId: number): Promise<void> {
    this.#ai.cancel(orderId);
    return Promise.resolve();
  }

  onAiOrderEnded(listener: (ended: AiOrderEnded) => void): () => void {
    return this.#ai.onEnded(listener);
  }

  /**
   * „AI Access ändern“ (#225): the components `entityIds` of the Bauteil-Liste get `access`,
   * one Undo Step „Für KI sperren“ or „Für KI freigeben“; no ID or one the list lacks is an
   * error, like in the core.
   */
  changeAiAccess(
    entityIds: string[],
    access: AiAccess,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const known = new Set(mockComponentList(open.project, open.components).map(({ id }) => id));
    const unknown = entityIds.find((id) => !known.has(id));
    if (entityIds.length === 0 || unknown !== undefined) {
      return error(
        `Die Änderung ist ungültig: ${unknown ?? "kein Bauteil"} is no 3D Object of the project`,
      );
    }
    const before = this.#lockedForAi;
    const after = new Set(before);
    for (const id of entityIds) {
      if (access === "locked") {
        after.add(id);
      } else {
        after.delete(id);
      }
    }
    this.#lockedForAi = after;
    this.#folders.set(open.folder, { ...open, workingChanges: true });
    const entries = this.#record({
      name: access === "locked" ? "Für KI sperren" : "Für KI freigeben",
      before: open.project,
      after: open.project,
      lockedForAi: { before, after },
    });
    return accepted(this.#state(open.project), entries);
  }

  /** Konten (#218): see {@link MockAi}; the keys stay in the mock. */
  aiAccounts(): Promise<Result<AiAccount[], ErrorMessage>> {
    return Promise.resolve({ status: "ok", data: this.#ai.accounts() });
  }

  setAiKey(provider: string, key: string): Promise<Result<AiAccount, ErrorMessage>> {
    return Promise.resolve(this.#ai.setKey(provider, key));
  }

  removeAiKey(provider: string): Promise<Result<AiAccount, ErrorMessage>> {
    return Promise.resolve(this.#ai.removeKey(provider));
  }

  checkAiKey(provider: string): Promise<AiKeyCheck> {
    return Promise.resolve(this.#ai.check(provider));
  }

  /** The open AI Change Set (#223): see {@link MockAi}. */
  aiOpenSet(): Promise<AiOpenSet | null> {
    return Promise.resolve(this.#ai.openSet());
  }

  /**
   * Accepts or rejects entries of the open AI Change Set (#223), see {@link MockAi}; the
   * mock's project stays as it is.
   */
  decideAiEntries(
    numbers: number[],
    decision: AiDecision,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const message = this.#ai.decide(numbers, decision);
    if (message !== null) {
      const state = this.#state(open.project);
      return Promise.resolve({
        status: "ok",
        data: { status: "blocked", report: [], message, state, entries: [] },
      });
    }
    return accepted(this.#state(open.project));
  }

  /** Modellwahl und Chatverlauf (#220): see {@link MockAi}; they stay in the mock. */
  aiProviders(): Promise<AiProviderInfo[]> {
    return Promise.resolve(this.#ai.providers());
  }

  setDefaultModel(
    provider: string,
    model: string | null,
  ): Promise<Result<AiProviderInfo, ErrorMessage>> {
    return Promise.resolve(this.#ai.setDefaultModel(provider, model));
  }

  aiChat(): Promise<Result<AiChatRecord, ErrorMessage>> {
    return Promise.resolve(this.#ai.chat(this.#openFolder));
  }

  saveAiChat(chat: AiChatRecord): Promise<Result<null, ErrorMessage>> {
    return Promise.resolve(this.#ai.saveChat(this.#openFolder, chat));
  }

  setAiServer(provider: string, address: string, model: string): Promise<Result<AiAccount, ErrorMessage>> {
    return Promise.resolve(this.#ai.setServer(provider, address, model));
  }

  /**
   * Nachfrage bei Sperren (#226), see {@link MockAi}: the entry becomes open like in the
   * core's Approval; `unlock` frees the components like {@link changeAiAccess}, one Undo Step
   * „Für KI freigeben“. The mock's project stays as it is otherwise.
   */
  answerAiLock(number: number, answer: AiLockAnswer): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const answered = this.#ai.answerLock(number, answer);
    if (answered.status === "refused") {
      const state = this.#state(open.project);
      return Promise.resolve({
        status: "ok",
        data: { status: "blocked", report: [], message: answered.message, state, entries: [] },
      });
    }
    if (answered.unlock.length > 0) {
      return this.changeAiAccess(answered.unlock, "free");
    }
    return accepted(this.#state(open.project));
  }

  /** Verbrauch und Preise (#231): see {@link MockAi}; they stay in the mock. */
  aiUsage(): Promise<AiUsage> {
    return Promise.resolve(this.#ai.usage());
  }

  aiPrices(): Promise<AiPriceList> {
    return Promise.resolve(this.#ai.prices());
  }

  setAiPrice(
    model: string,
    input: number,
    output: number,
  ): Promise<Result<AiPriceList, ErrorMessage>> {
    return Promise.resolve(this.#ai.setPrice(model, input, output));
  }

  resetAiPrices(): Promise<Result<AiPriceList, ErrorMessage>> {
    return Promise.resolve(this.#ai.resetPrices());
  }

  /**
   * `scene` drawn with the Pen Set of its floor plan, like the core (#185): the one chosen for
   * its Storey if the mock has it, else the first; its pens are those of that Pen Set.
   */
  #withPlanPens(scene: StoreyScene): StoreyScene {
    const penSets = this.#attributes.penSet;
    const chosen = this.#planPenSets.get(scene.storeyId);
    const penSet = penSets.find((entry) => entry.id === chosen) ?? penSets[0];
    if (penSet === undefined) {
      return { ...scene, pens: [], penSetId: null };
    }
    const pens = Array.isArray(penSet.values.pens) ? penSet.values.pens : [];
    const cell = (pen: ParameterSetting[], key: string) =>
      pen.find((setting) => setting.key === key)?.value;
    return {
      ...scene,
      penSetId: penSet.id,
      pens: scene.pens.flatMap(({ number }) =>
        pens
          .filter((pen) => cell(pen, "number") === number)
          .map((pen) => ({
            number,
            color: String(cell(pen, "color")),
            width: Number(cell(pen, "width")),
          })),
      ),
    };
  }

  /**
   * Puts the Undo Step of an accepted change on top of Rückgängig, where it lets the oldest
   * fall out beyond {@link MAX_UNDO_STEPS}, and empties Wiederholen; gives the Change Entries
   * of the change.
   */
  #record(step: MockUndoStep): ChangeEntry[] {
    this.#undoSteps.push(step);
    if (this.#undoSteps.length > MAX_UNDO_STEPS) {
      this.#undoSteps.shift();
    }
    this.#redoSteps = [];
    return this.#entriesOf(step, "redo");
  }

  /**
   * The Change Entries of `step` the way `direction`: Wiederholen goes from its state before
   * to its state after, Rückgängig the other way round. Without parameters or CAD Attributes
   * of its own, the step has those the mock keeps now on both sides.
   */
  #entriesOf(step: MockUndoStep, direction: "undo" | "redo"): ChangeEntry[] {
    const side = (which: "before" | "after") =>
      mockEntities(
        step[which],
        step.parameters?.[which] ?? this.#parameters,
        step.attributes?.[which] ?? this.#attributes,
      );
    return direction === "undo"
      ? mockChangeEntries(side("after"), side("before"))
      : mockChangeEntries(side("before"), side("after"));
  }

  /**
   * Rückgängig or Wiederholen of the open project: the state before or after the next Undo
   * Step that way. Every step is accepted; the mock has no files to change outside it.
   */
  #step(direction: "undo" | "redo"): Promise<Result<ChangeResult, ErrorMessage>> {
    const open = this.#openProject();
    if (open === null) {
      return error(NO_OPEN_PROJECT);
    }
    const { folder } = open;
    const [from, to] =
      direction === "undo" ? [this.#undoSteps, this.#redoSteps] : [this.#redoSteps, this.#undoSteps];
    const step = from.pop();
    if (step === undefined) {
      return error(
        direction === "undo"
          ? "Es gibt nichts rückgängig zu machen."
          : "Es gibt nichts zu wiederholen.",
      );
    }
    to.push(step);
    const entries = this.#entriesOf(step, direction);
    const project = direction === "undo" ? step.before : step.after;
    if (step.projectInfo !== undefined) {
      this.#projectInfo = direction === "undo" ? step.projectInfo.before : step.projectInfo.after;
    }
    if (step.attributes !== undefined) {
      this.#attributes = direction === "undo" ? step.attributes.before : step.attributes.after;
    }
    if (step.parameters !== undefined) {
      this.#parameters = new Map(
        direction === "undo" ? step.parameters.before : step.parameters.after,
      );
    }
    if (step.lockedForAi !== undefined) {
      this.#lockedForAi = direction === "undo" ? step.lockedForAi.before : step.lockedForAi.after;
    }
    this.#folders.set(folder, { project, workingChanges: true, components: open.components });
    return accepted(this.#state(project), entries);
  }

  /**
   * The next wall ID in `folder` with `project` and its number, like `IdAssignment` in the
   * kernel: one more than the highest given out there or shown; the caller notes the number
   * in {@link #wallCounters} once the wall is there.
   */
  #nextWall(folder: string, project: ProjectState): { wallNumber: number; wallId: string } {
    const wallNumber =
      highestNumber(entityIdsOf(project), "wall", this.#wallCounters.get(folder) ?? 0) + 1;
    return { wallNumber, wallId: `wall-${String(wallNumber).padStart(3, "0")}` };
  }

  /** The open project; `null` without one. */
  #openProject(): OpenProject | null {
    const folder = this.#openFolder;
    const contents = folder === null ? undefined : this.#folders.get(folder);
    if (folder === null || contents === undefined || !("project" in contents)) {
      return null;
    }
    return { folder, ...contents };
  }

  /**
   * A copy of `project`, the state of the open project, with the names of its next Undo
   * Steps, the floor plan of each Storey (see {@link withMockPlan}) and the scene of all
   * Storeys made from its Storeys' scenes, for an answer. Walls on a hidden Layer are left
   * out of every scene, like in the core; the mock keeps them in `project`, so that they
   * come back when the Layer is shown again. The meshes of walls on a Layer shown as
   * wireframe are wireframe.
   */
  #state(project: ProjectState): ProjectState {
    const copy = structuredClone(project);
    const hidden = this.#wallsOnLayers(project, (layer) => layer.values.visible === false);
    const wireframe = this.#wallsOnLayers(project, (layer) => layer.values.wireframe === true);
    // Walls on a locked Layer stay, marked, like in the core (#171).
    const locked = this.#wallsOnLayers(project, (layer) => layer.values.locked === true);
    const shown = copy.scenes.map((scene) => ({
      ...scene,
      meshes: scene.meshes
        .filter((mesh) => !hidden.has(mesh.entityId))
        .map((mesh) => withLock({ ...mesh, wireframe: wireframe.has(mesh.entityId) }, locked))
        .map((mesh) => withAiAccess(mesh, this.#lockedForAi)),
      walls: scene.walls
        .filter((wall) => !hidden.has(wall.entityId))
        .map((wall) => withAiAccess(withLock(wall, locked), this.#lockedForAi)),
    }));
    return {
      ...copy,
      scenes: shown
        .map(withMockPlan)
        .map((scene) => this.#withPlanPens(this.#withLineTypes(project, scene))),
      allStoreysScene: mockAllStoreysScene(shown),
      undo: this.#undoSteps.at(-1)?.name ?? null,
      undoSteps: this.#undoSteps.map((step) => step.name).reverse(),
      redo: this.#redoSteps.at(-1)?.name ?? null,
      penSets: this.#attributes.penSet.map(({ id, values }) => ({
        id,
        name: String(values.name ?? ""),
      })),
    };
  }

  /** The IDs of the walls of `project` on a Layer for which `which` holds. */
  #wallsOnLayers(
    project: ProjectState,
    which: (layer: MockAttributeEntry) => boolean,
  ): Set<string> {
    const layers = new Set(this.#attributes.layer.filter(which).map((layer) => layer.id));
    return new Set(
      project.scenes
        .flatMap((scene) => scene.walls)
        .map((wall) => wall.entityId)
        .filter((id) => {
          const layer = this.#wallParameters(project, id)?.layerRef;
          return typeof layer === "string" && layers.has(layer);
        }),
    );
  }

  /**
   * `scene` of `project` with the Line Type of each wall's contour at its contour and view
   * lines and the Line Types they use, like the core (#178): a missing one, or one the mock
   * lacks, is solid.
   */
  #withLineTypes(project: ProjectState, scene: StoreyScene): StoreyScene {
    const known = new Map(this.#attributes.lineType.map((entry) => [entry.id, entry.values]));
    const lines = scene.lines.map((line) => {
      const id = this.#wallParameters(project, line.entityId)?.cutContourLineTypeRef;
      const contour = line.kind === "contour" || line.kind === "view";
      return contour && typeof id === "string" && known.has(id) ? { ...line, lineType: id } : line;
    });
    const used = [...new Set(lines.flatMap((line) => line.lineType ?? []))];
    const lineTypes = used.map((id) => {
      const values = known.get(id) ?? {};
      const rows = Array.isArray(values.dashes) ? values.dashes : [];
      const cell = (row: ParameterSetting[], key: string) =>
        Number(row.find((setting) => setting.key === key)?.value ?? 0);
      return {
        id,
        kind: values.kind === "dashed" ? ("dashed" as const) : ("solid" as const),
        dashes: rows.map((row) => ({ dash: cell(row, "dash"), gap: cell(row, "gap") })),
        scale: values.scale === "model" ? ("model" as const) : ("paper" as const),
      };
    });
    return { ...scene, lines, lineTypes };
  }

  /**
   * Opens `project`: it becomes the open project, without Undo Steps, and the first
   * recently used one.
   */
  #open(project: ProjectState): Promise<Result<ProjectState, ErrorMessage>> {
    this.#openFolder = project.folder;
    this.#ai.discardSet();
    this.#parameters = new Map();
    this.#projectInfo = NO_PROJECT_INFO;
    this.#attributes = this.#startAttributes;
    this.#planPenSets = new Map();
    const contents = this.#folders.get(project.folder);
    this.#lockedForAi = mockLockedForAi(
      contents !== undefined && "project" in contents ? contents.components : undefined,
    );
    this.#undoSteps = [];
    this.#redoSteps = [];
    const entry: RecentProject = {
      folder: project.folder,
      name: project.name,
      lastOpened: new Date().toISOString().replace(/\.\d+Z$/, "Z"),
    };
    this.#recentProjects = [
      entry,
      ...this.#recentProjects.filter((other) => other.folder !== project.folder),
    ].slice(0, MAX_RECENT_PROJECTS);
    return Promise.resolve({ status: "ok", data: this.#state(project) });
  }
}

/** The Reference Side after each, like the kernel's; `left` after `layer` and `free`. */
const NEXT_SIDE: Record<string, string> = { left: "center", center: "right", right: "left" };

/** The keys that together give where the reference line lies. */
const REFERENCE_LINE = ["referenceSide", "referenceLayerBoundary", "referenceOffset"];

/**
 * The mock's Reference Side of `wall` when no change gave it one: from where its reference
 * line lies, `free` if not on a face or in the middle.
 */
function sideOf(wall: SceneWall): string {
  const near = (value: number) => Math.abs(wall.referenceOffset - value) <= 1e-9;
  return near(0)
    ? "left"
    : near(wall.thickness)
      ? "right"
      : near(wall.thickness / 2)
        ? "center"
        : "free";
}

/**
 * The thicknesses of the layers of a wall with `values`, from its left face: those of its
 * mock Assembly, or one layer of its thickness (`thickness` without one in `values`).
 */
function mockLayers(values: MockWallParameters, thickness: number): number[] {
  const assembly = MOCK_ASSEMBLIES.find(({ value }) => value === values.assemblyRef);
  if (values.structure === "assembly" && assembly !== undefined) {
    return assembly.layers;
  }
  return [typeof values.thickness === "number" ? values.thickness : thickness];
}

/**
 * Where the reference line of a wall with `values` and `layers` lies, from its left face,
 * like the kernel resolves it; `null` for a layer boundary or free offset outside the wall.
 */
function mockReferenceOffset(values: MockWallParameters, layers: number[]): number | null {
  const round = (metres: number) => Math.round(metres * 1e9) / 1e9;
  const thickness = round(layers.reduce((sum, layer) => sum + layer, 0));
  switch (values.referenceSide) {
    case "left":
      return 0;
    case "right":
      return thickness;
    case "layer": {
      const boundary = values.referenceLayerBoundary;
      return typeof boundary === "number" &&
        Number.isInteger(boundary) &&
        boundary >= 1 &&
        boundary < layers.length
        ? round(layers.slice(0, boundary).reduce((sum, layer) => sum + layer, 0))
        : null;
    }
    case "free": {
      const offset = values.referenceOffset;
      return typeof offset === "number" && offset >= 0 && offset <= thickness ? offset : null;
    }
    default:
      return round(thickness / 2);
  }
}

/**
 * The kernel's Validation Error of a wall `id` with `values` whose reference line lies
 * outside it, in its wording; `null` if it lies inside.
 */
function referenceLineError(id: string, values: MockWallParameters): string | null {
  if (values.referenceSide === "layer" && values.structure !== "assembly") {
    return `wall ${id} parameters.referenceSide layer needs an Assembly (parameters.assemblyRef)`;
  }
  const layers = mockLayers(values, 0);
  if (mockReferenceOffset(values, layers) !== null) {
    return null;
  }
  if (values.referenceSide === "layer") {
    return `wall ${id} parameters.referenceLayerBoundary must be a whole number from 1 to ${layers.length - 1}, a boundary between two layers of its Assembly`;
  }
  const thickness = Math.round(layers.reduce((sum, layer) => sum + layer, 0) * 1e9) / 1e9;
  return `wall ${id} parameters.referenceOffset must be a number from 0 to ${thickness}, its total thickness`;
}

/**
 * `wall` with its axis on the reference line `offset` from its left face, so that the left
 * face stays where it is; coordinates rounded to 1e-9 m like the kernel's.
 */
function withReferenceOffset(wall: SceneWall, offset: number): SceneWall {
  const shift = wall.referenceOffset - offset;
  // Across the axis at each end; radial on an arc, which keeps its angle.
  const [leftAtStart, leftAtEnd] = leftAtEnds(wall);
  const moved = ([x, y]: readonly [number, number], left: PlanPoint): [number, number] => [
    roundCoordinate(x + left.x * shift),
    roundCoordinate(y + left.y * shift),
  ];
  return {
    ...wall,
    referenceOffset: offset,
    axis: [moved(wall.axis[0], leftAtStart), moved(wall.axis[1], leftAtEnd)],
  };
}

/**
 * The state of a valid project named `name` in `folder`, with the one Storey of a new
 * project and nothing on it, for the folders of the mock.
 */
export function mockProject(folder: string, name: string): ProjectState {
  return {
    folder,
    name,
    units: { ...MOCK_DEFAULT_UNITS },
    storeys: [{ id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 }],
    diagnostics: [],
    geometryHints: [],
    scenes: [mockStoreyScene("storey-ground")],
    allStoreysScene: { meshes: [], surfaces: [] },
    undo: null,
    undoSteps: [],
    redo: null,
  };
}

/** The value of each Project Setting of `project` with the project info `info`, by key. */
function projectSettingValues(
  project: ProjectState,
  info: MockProjectInfo,
): Record<string, ParameterValue | null> {
  const values: Record<string, ParameterValue | null> = { ...info, name: project.name };
  for (const [key, value] of Object.entries(project.units)) {
    values[`units.${key}`] = value;
  }
  return values;
}

/**
 * The scene of all Storeys with the scenes `scenes`, as the core sends it: their meshes one
 * Storey after the other, and the Surfaces they use, each once, in the order of first use.
 * The mock answers every call with it (the core orders the meshes by the project's 3D
 * Objects instead).
 */
export function mockAllStoreysScene(scenes: readonly StoreyScene[]): AllStoreysScene {
  const surfaces = new Map<string, SceneSurface>();
  for (const surface of scenes.flatMap((scene) => scene.surfaces)) {
    if (!surfaces.has(surface.id)) {
      surfaces.set(surface.id, surface);
    }
  }
  const meshes = scenes.flatMap((scene) => scene.meshes);
  const used = [...new Set(meshes.flatMap((mesh) => mesh.surfaceId ?? []))];
  return { meshes, surfaces: used.flatMap((id) => surfaces.get(id) ?? []) };
}

/** The measures of a wall for {@link mockWallMesh}, in metres. */
export interface MockWallMeasures {
  /** Default 0.24, like the wall tool. */
  thickness?: number;
  /** Default 2.80, like the wall tool. */
  height?: number;
  /** Height of the axis, the elevation of its Storey; default 0. */
  elevation?: number;
  /**
   * Where the axis, the reference line, lies, from the left long face; default in the middle,
   * like the wall tool.
   */
  referenceOffset?: number;
  /** Central angle of the arc of the axis in degrees, positive bulging left; default 0. */
  arcAngle?: number;
}

/** A straight wall of a scene of the mock, from `start` to `end`, without connections. */
export interface MockWall {
  entityId: string;
  start: { x: number; y: number };
  end: { x: number; y: number };
  measures?: MockWallMeasures;
}

/**
 * The scene of the Storey `storeyId` with `walls`, as the core sends it: the display mesh
 * (see {@link mockWallMesh}) and the wall data (see {@link mockSceneWall}) of each, and the
 * floor plan as the mock cuts it (see {@link withMockPlan}).
 */
export function mockStoreyScene(storeyId: string, walls: readonly MockWall[] = []): StoreyScene {
  return withMockPlan({
    storeyId,
    meshes: walls.map(({ entityId, start, end, measures }) =>
      mockWallMesh(entityId, start, end, measures),
    ),
    surfaces: [],
    ...MOCK_EMPTY_PLAN,
    walls: walls.map(({ entityId, start, end, measures }) =>
      mockSceneWall(entityId, start, end, measures),
    ),
  });
}

/** The data of a straight wall from `start` to `end` without connections, as the core sends it. */
export function mockSceneWall(
  entityId: string,
  start: { x: number; y: number },
  end: { x: number; y: number },
  {
    thickness = 0.24,
    height = 2.8,
    referenceOffset = thickness / 2,
    arcAngle = 0,
  }: MockWallMeasures = {},
): SceneWall {
  return {
    entityId,
    axis: [
      [start.x, start.y],
      [end.x, end.y],
    ],
    arcAngle,
    thickness,
    height,
    referenceOffset,
    connections: { start: [], end: [] },
  };
}

/**
 * The display mesh of a straight wall from `start` to `end` (project coordinates in
 * metres, seen from above), as the geometry engine sends it: a box with its own vertices
 * per face, triangles counter-clockwise seen from outside. For scenes of the mock.
 */
export function mockWallMesh(
  entityId: string,
  start: { x: number; y: number },
  end: { x: number; y: number },
  {
    thickness = 0.24,
    height = 2.8,
    elevation = 0,
    referenceOffset = thickness / 2,
    arcAngle = 0,
  }: MockWallMeasures = {},
): SceneMesh {
  // The footprint, counter-clockwise seen from above: the right long face from the start to
  // the end, then the left one back; on an arc both as polylines of the same number of corners.
  const outline = footprint({
    axis: [
      [start.x, start.y],
      [end.x, end.y],
    ],
    arcAngle,
    thickness,
    referenceOffset,
  });
  const pieces = outline.length / 2 - 1;
  const bottom = elevation;
  const top = elevation + height;
  const corner = (point: PlanPoint, z: number): [number, number, number] => [point.x, point.y, z];

  const mesh: SceneMesh = {
    entityId,
    positions: [],
    normals: [],
    indices: [],
    layerIndex: 0,
    surfaceId: null,
    wireframe: false,
    // Without names of its faces: the whole mesh shows `surfaceId`.
    groups: [],
  };
  const face = (corners: [number, number, number][], normal: [number, number, number]) => {
    const first = mesh.positions.length / 3;
    for (const corner of corners) {
      mesh.positions.push(...corner);
      mesh.normals.push(...normal);
    }
    mesh.indices.push(first, first + 1, first + 2, first, first + 2, first + 3);
  };
  // Top and bottom as one quadrilateral per piece between the long faces, each convex.
  for (let piece = 0; piece < pieces; piece++) {
    const quad = [
      outline[piece],
      outline[piece + 1],
      outline[outline.length - 2 - piece],
      outline[outline.length - 1 - piece],
    ];
    face(
      quad.map((point) => corner(point, top)),
      [0, 0, 1],
    );
    face(
      [quad[0], quad[3], quad[2], quad[1]].map((point) => corner(point, bottom)),
      [0, 0, -1],
    );
  }
  outline.forEach((from, index) => {
    const to = outline[(index + 1) % outline.length];
    const side = Math.hypot(to.x - from.x, to.y - from.y);
    face(
      [corner(from, bottom), corner(to, bottom), corner(to, top), corner(from, top)],
      [(to.y - from.y) / side, -(to.x - from.x) / side, 0],
    );
  });
  return mesh;
}

/** The floor plan of a scene without any wall. */
export const MOCK_EMPTY_PLAN = {
  cutPolygons: [],
  outlines: [],
  hatchPatterns: [],
  pens: [],
  lines: [],
  lineTypes: [],
} as const satisfies Pick<
  StoreyScene,
  "cutPolygons" | "outlines" | "hatchPatterns" | "pens" | "lines" | "lineTypes"
>;

/** Pen 1 of the Pen Set „Standard“ of a new project. */
const MOCK_CONTOUR_PEN = { number: 1, color: "#000000", width: 0.13 };

/**
 * `scene` with its floor plan as the mock cuts it: every mesh is cut, without Building
 * Material, so each shows the outline of its plan (the convex hull of its vertices seen from
 * above, which a straight wall is) in pen 1, and there are no cut polygons. Its lines are
 * the outlines as contour, each closed.
 */
export function withMockPlan(scene: StoreyScene): StoreyScene {
  const outlines = scene.meshes.map((mesh) => ({
    entityId: mesh.entityId,
    points: convexHull(mesh.positions),
    pen: MOCK_CONTOUR_PEN.number,
    kind: "cut" as const,
  }));
  return {
    ...structuredClone(scene),
    ...MOCK_EMPTY_PLAN,
    outlines,
    pens: outlines.length === 0 ? [] : [MOCK_CONTOUR_PEN],
    lines: outlines.map(({ entityId, points, pen }) => ({
      entityId,
      points: [...points, ...points.slice(0, 1)],
      pen,
      kind: "contour" as const,
      layer: null,
      lineType: null,
    })),
  };
}

/**
 * The convex hull in plan of the points `positions` (consecutive x, y, z), counter-clockwise
 * from the lowest point on the left.
 */
function convexHull(positions: readonly number[]): [number, number][] {
  const points: [number, number][] = [];
  for (let index = 0; index + 2 < positions.length; index += 3) {
    points.push([positions[index], positions[index + 1]]);
  }
  points.sort(([ax, ay], [bx, by]) => ax - bx || ay - by);
  const cross = (o: [number, number], a: [number, number], b: [number, number]) =>
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const half = (sorted: [number, number][]) => {
    const hull: [number, number][] = [];
    for (const point of sorted) {
      while (hull.length >= 2 && cross(hull.at(-2)!, hull.at(-1)!, point) <= 0) {
        hull.pop();
      }
      hull.push(point);
    }
    hull.pop();
    return hull;
  };
  return [...half(points), ...half([...points].reverse())];
}

/** A new project as the core creates it: named after its folder, with one Storey. */
function newProject(folder: string): ProjectState {
  const name = folder.split(/[\\/]/).filter((part) => part !== "").at(-1) ?? folder;
  return mockProject(folder, name);
}

/** Whether the wall end `b` is `a`: of the same wall, the same end. For `some` and `filter`. */
/**
 * `wall` after „Ecke verschieben“ to `target` (`null` if the corner stays in place, which
 * changes nothing) with the partner ends `left` staying in place, like the kernel (#208):
 * each connection of a moved end to an end that stays dissolves in both walls; where the
 * end that stays lies on the moved straight wall strictly between its new ends, it is
 * connected to its body as T instead. Arc walls, whose circle the kernel keeps when they
 * are lengthened on it, always dissolve here.
 */
function leaveStaying(
  wall: SceneWall,
  left: readonly { readonly moving: WallEndRef; readonly staying: WallEndRef }[],
  walls: readonly SceneWall[],
  target: [number, number] | null,
): SceneWall {
  const own = left.filter(
    ({ moving, staying }) => moving.wallId === wall.entityId || staying.wallId === wall.entityId,
  );
  if (target === null || own.length === 0) {
    return wall;
  }
  const connections = { ...wall.connections };
  const onBodyKey = (end: WallEnd) => (end === "start" ? "startOnBody" : "endOnBody");
  for (const { moving, staying } of own) {
    const movingWall = walls.find((other) => other.entityId === moving.wallId);
    const stayingWall = walls.find((other) => other.entityId === staying.wallId);
    if (movingWall === undefined || stayingWall === undefined) {
      continue;
    }
    const axis: SceneWall["axis"] = [...movingWall.axis];
    axis[endIndex(moving.end)] = target;
    const [[x0, y0], [x1, y1]] = axis;
    const [x, y] = axisPoint(stayingWall.axis, staying.end);
    const length = Math.hypot(x1 - x0, y1 - y0);
    const along = ((x - x0) * (x1 - x0) + (y - y0) * (y1 - y0)) / length;
    const across = ((x1 - x0) * (y - y0) - (y1 - y0) * (x - x0)) / length;
    const tee =
      movingWall.arcAngle === 0 &&
      length > 0 &&
      Math.abs(across) <= 1e-9 &&
      along > 1e-9 &&
      length - along > 1e-9;
    if (moving.wallId === wall.entityId) {
      connections[moving.end] = connections[moving.end].filter((end) => !sameEnd(staying)(end));
      if (tee) {
        connections.body = [...(connections.body ?? []), staying];
      }
    }
    if (staying.wallId === wall.entityId) {
      connections[staying.end] = connections[staying.end].filter((end) => !sameEnd(moving)(end));
      if (tee) {
        const key = onBodyKey(staying.end);
        connections[key] = [...(connections[key] ?? []), moving.wallId];
      }
    }
  }
  return { ...wall, connections };
}

function sameEnd(a: WallEndRef): (b: WallEndRef) => boolean {
  return (b) => a.wallId === b.wallId && a.end === b.end;
}

/**
 * The highest number of `prefix` given out so far, like the kernel counts it: the higher of
 * the counter `counter` and of the highest number among the IDs `ids` of the form
 * `<prefix>-<digits>`; `storey-ground` does not count. The next ID gets one more.
 */
function highestNumber(ids: readonly string[], prefix: string, counter: number): number {
  const numbered = new RegExp(`^${prefix}-(\\d+)$`);
  return Math.max(counter, ...ids.map((id) => Number(numbered.exec(id)?.[1] ?? 0)));
}

/**
 * The kernel's Validation Errors of the connections of the new wall `entityId` with `axis`,
 * in its wording: a partner that is no wall of the scenes, and a partner end that does not
 * meet its end in plan (reported by the partner, whose ID comes first).
 */
function connectionErrors(
  project: ProjectState,
  entityId: string,
  axis: SceneWall["axis"],
  connections: SceneWall["connections"],
): string[] {
  const walls = project.scenes.flatMap((scene) => scene.walls);
  const errors: string[] = [];
  for (const end of WALL_ENDS) {
    for (const partner of connections[end]) {
      const other = walls.find((wall) => wall.entityId === partner.wallId);
      if (other === undefined) {
        errors.push(`wall ${entityId} is connected at its ${end} to missing wall ${partner.wallId}`);
        continue;
      }
      const [x, y] = axisPoint(axis, end);
      const [partnerX, partnerY] = axisPoint(other.axis, partner.end);
      if (Math.hypot(partnerX - x, partnerY - y) > 1e-9) {
        errors.push(
          `wall ${partner.wallId} is connected at its ${partner.end} to the ${end} of wall ${entityId}, but they do not meet in plan`,
        );
      }
    }
  }
  return errors;
}

/**
 * The kernel's Validation Errors for the connections of `walls` whose ends do not meet in
 * plan (within 1e-9 m), like the kernel once per connection, named by the wall whose end
 * comes first by ID and end, in the order of `walls`.
 */
function unmetConnections(walls: readonly SceneWall[]): ProjectDiagnostic[] {
  const comesFirst = (a: WallEndRef, b: WallEndRef) =>
    a.wallId < b.wallId || (a.wallId === b.wallId && endIndex(a.end) < endIndex(b.end));
  const errors: ProjectDiagnostic[] = [];
  for (const wall of walls) {
    for (const end of WALL_ENDS) {
      const own: WallEndRef = { wallId: wall.entityId, end };
      for (const partner of wall.connections[end].filter((other) => comesFirst(own, other))) {
        const other = walls.find((candidate) => candidate.entityId === partner.wallId);
        if (other === undefined) {
          continue;
        }
        const [x, y] = axisPoint(wall.axis, end);
        const [partnerX, partnerY] = axisPoint(other.axis, partner.end);
        if (Math.round(Math.hypot(partnerX - x, partnerY - y) * 1e9) / 1e9 > 1e-9) {
          errors.push({
            severity: "error",
            entityId: wall.entityId,
            recordPath: `objects/${wall.entityId}/object.json`,
            message: `wall ${wall.entityId} is connected at its ${end} to the ${partner.end} of wall ${partner.wallId}, but they do not meet in plan`,
          });
        }
      }
    }
  }
  return errors;
}

/**
 * `wall` with the connections back to the new wall `added`, as far as it names `wall`: to
 * its ends, and to its body where an end of `added` lies on it (T).
 */
function connectedBack(wall: SceneWall, added: SceneWall): SceneWall {
  const back = (end: WallEnd): WallEndRef[] =>
    WALL_ENDS.filter((addedEnd) =>
      added.connections[addedEnd].some(
        (partner) => partner.wallId === wall.entityId && partner.end === end,
      ),
    ).map((addedEnd) => ({ wallId: added.entityId, end: addedEnd }));
  const onBody = {
    start: added.connections.startOnBody ?? [],
    end: added.connections.endOnBody ?? [],
  };
  const tees = WALL_ENDS.filter((addedEnd) => onBody[addedEnd].includes(wall.entityId)).map(
    (addedEnd): WallEndRef => ({ wallId: added.entityId, end: addedEnd }),
  );
  return {
    ...wall,
    connections: {
      ...wall.connections,
      start: [...wall.connections.start, ...back("start")],
      end: [...wall.connections.end, ...back("end")],
      ...(tees.length > 0 ? { body: [...(wall.connections.body ?? []), ...tees] } : {}),
    },
  };
}

/**
 * `mesh`, the mesh of a wall with the axis `from`, stretched along it to the axis `to`,
 * which lies on the same line: each vertex keeps its distance beside the axis and its z,
 * and its share of the length.
 */
function stretched(mesh: SceneMesh, from: SceneWall["axis"], to: SceneWall["axis"]): SceneMesh {
  const [[startX, startY], [endX, endY]] = from;
  const length = Math.hypot(endX - startX, endY - startY);
  const [ux, uy] = [(endX - startX) / length, (endY - startY) / length];
  const [[newStartX, newStartY], [newEndX, newEndY]] = to;
  const positions = [...mesh.positions];
  for (let index = 0; index < positions.length; index += 3) {
    const [dx, dy] = [positions[index] - startX, positions[index + 1] - startY];
    const along = dx * ux + dy * uy;
    const share = along / length;
    positions[index] = newStartX + share * (newEndX - newStartX) + dx - along * ux;
    positions[index + 1] = newStartY + share * (newEndY - newStartY) + dy - along * uy;
  }
  return { ...mesh, positions };
}

/** `wall` gone through `transformation` like the kernel does it, its connections as they are. */
function transformedWall(wall: SceneWall, transformation: Transformation): SceneWall {
  if (transformation.kind === "raise") {
    // The plan stays.
    return wall;
  }
  const point = ([x, y]: readonly number[]) => transformedPoint(transformation, x, y);
  return transformation.kind === "mirror"
    ? mirroredWall(wall, point)
    : { ...wall, axis: [point(wall.axis[0]), point(wall.axis[1])] };
}

/** The display mesh `mesh` of `wall` gone through `transformation`. */
function transformedMesh(
  mesh: SceneMesh,
  wall: SceneWall,
  transformation: Transformation,
): SceneMesh {
  if (transformation.kind === "mirror") {
    return rebuiltMesh(mesh, transformedWall(wall, transformation));
  }
  if (transformation.kind === "raise") {
    return {
      ...mesh,
      positions: mesh.positions.map((value, index) =>
        index % 3 === 2 ? roundCoordinate(value + transformation.difference) : value,
      ),
    };
  }
  const positions = [...mesh.positions];
  for (let index = 0; index + 1 < positions.length; index += 3) {
    [positions[index], positions[index + 1]] = transformedPoint(
      transformation,
      positions[index],
      positions[index + 1],
    );
  }
  return { ...mesh, positions };
}

/**
 * `wall` mirrored like the kernel does it: its axis points taken by `point`, start and end
 * swapped, and so its connections at the start and at the end; every partner left is
 * mirrored too, so each names the other end.
 */
function mirroredWall(
  wall: SceneWall,
  point: (xy: readonly number[]) => [number, number],
): SceneWall {
  const swapped = (partners: readonly WallEndRef[]): WallEndRef[] =>
    partners.map((partner) => ({ ...partner, end: partner.end === "start" ? "end" : "start" }));
  return {
    ...wall,
    axis: [point(wall.axis[1]), point(wall.axis[0])],
    connections: {
      ...wall.connections,
      start: swapped(wall.connections.end),
      end: swapped(wall.connections.start),
    },
  };
}

/** `wall` without its connections to the wall ends `dissolved` picks. */
function withoutConnections(
  wall: SceneWall,
  dissolved: (partner: WallEndRef) => boolean,
): SceneWall {
  return {
    ...wall,
    connections: {
      start: wall.connections.start.filter((partner) => !dissolved(partner)),
      end: wall.connections.end.filter((partner) => !dissolved(partner)),
    },
  };
}

/**
 * The display mesh of `wall` (see {@link mockWallMesh}), with the height and elevation of
 * `mesh`, e.g. the mesh of the wall before a change, or with the new `height`.
 */
function rebuiltMesh(mesh: SceneMesh, wall: SceneWall, height: number | null = null): SceneMesh {
  const heights = mesh.positions.filter((_, index) => index % 3 === 2);
  const elevation = Math.min(...heights);
  const [[startX, startY], [endX, endY]] = wall.axis;
  return mockWallMesh(
    wall.entityId,
    { x: startX, y: startY },
    { x: endX, y: endY },
    {
      thickness: wall.thickness,
      referenceOffset: wall.referenceOffset,
      arcAngle: wall.arcAngle,
      elevation,
      height: height ?? Math.max(...heights) - elevation,
    },
  );
}

/**
 * The parameter values `values` of a wall with `settings`, like the kernel: a thickness, or
 * `structure` `thickness`, drops the Assembly; an Assembly, or `structure` `assembly`, drops
 * thickness and Building Material; „Seiten einzeln“ on drops „Alle Seiten“, off the sides.
 */
function withSettings(
  values: MockWallParameters,
  settings: readonly ParameterSetting[],
): MockWallParameters {
  const next = { ...values };
  for (const { key, value } of settings) {
    next[key] = value;
    if (key === "thickness" || (key === "structure" && value === "thickness")) {
      next.structure = "thickness";
      next.assemblyRef = null;
    }
    if (key === "assemblyRef" || (key === "structure" && value === "assembly")) {
      next.structure = "assembly";
      next.thickness = null;
      next.materialRef = null;
      next.hatchOrientation = null;
    }
    // Like the kernel: a Top Storey brings an offset at the top of 0, none takes it away.
    if (key === "topStorey") {
      next.topOffset = value === null ? null : (next.topOffset ?? 0);
    }
    // „Seiten einzeln“ on drops „Alle Seiten“, off the sides (#196).
    if (key === "separateSides") {
      if (value === true) {
        next.surface = null;
      } else {
        for (const [side] of MOCK_WALL_SIDES) {
          next[`sideSurfaces.${side}`] = null;
        }
      }
    }
  }
  // On while a side has a Surface of its own, like the kernel.
  if (settings.some(({ key }) => key === "separateSides" || key.startsWith("sideSurfaces."))) {
    next.separateSides = MOCK_WALL_SIDES.some(([side]) => next[`sideSurfaces.${side}`] != null);
  }
  // The boundary and the offset only with their Reference Side.
  if (next.referenceSide !== "layer") {
    next.referenceLayerBoundary = null;
  }
  if (next.referenceSide !== "free") {
    next.referenceOffset = null;
  }
  return next;
}

/** The IDs of the components of `project` the mock knows: from its scenes and geometry hints. */
function entityIdsOf(project: ProjectState): string[] {
  return [
    ...project.scenes.flatMap((scene) => scene.meshes.map((mesh) => mesh.entityId)),
    ...project.geometryHints.map((hint) => hint.entityId),
  ];
}

/**
 * The Validation Errors the kernel gives `project` with the Storeys `storeys` (ascending),
 * in its order and wording: the rules for Storeys, then every wall on a Storey that is gone.
 */
function storeyErrors(project: ProjectState, storeys: readonly ProjectStorey[]): string[] {
  const errors: string[] = [];
  if (storeys.length === 0) {
    errors.push("storeys.json must contain at least one Storey");
  }
  let preceding: ProjectStorey | undefined;
  for (const storey of storeys) {
    if (storey.name.trim() === "") {
      errors.push(`Storey ${storey.id} must have a name that is not blank`);
    }
    if (!Number.isFinite(storey.elevation)) {
      errors.push(`Storey ${storey.id} elevation must be a finite number`);
      continue;
    }
    if (preceding !== undefined && storey.elevation <= preceding.elevation) {
      errors.push(
        `Storey ${storey.id} elevation ${storey.elevation} must be greater than elevation ${preceding.elevation} of the preceding Storey ${preceding.id}`,
      );
    }
    preceding = storey;
  }
  storeys.forEach((storey, index) => {
    if (!Number.isFinite(storey.height) || storey.height <= 0) {
      errors.push(`Storey ${storey.id} height must be a finite number greater than 0`);
      return;
    }
    const next = storeys[index + 1];
    const distance = next === undefined ? null : next.elevation - storey.elevation;
    if (distance !== null && distance > 0 && Math.abs(storey.height - distance) > 1e-9) {
      errors.push(
        `Storey ${storey.id} height ${storey.height} must equal the distance ${Math.round(distance * 1e9) / 1e9} to the next Storey ${next.id}`,
      );
    }
  });
  for (const scene of project.scenes) {
    if (!storeys.some((storey) => storey.id === scene.storeyId)) {
      errors.push(
        ...scene.meshes.map(() => `baseStorey references missing Storey ${scene.storeyId}`),
      );
    }
  }
  return errors;
}

/** What a criterion compares of a component, by field. */
type CriterionProperties = Record<string, string | number | null>;

/** The operators of each field of a criterion, as in the core. */
const CRITERION_OPERATORS: Record<string, readonly string[] | undefined> = {
  type: ["is", "isNot"],
  layer: ["is", "isNot"],
  assembly: ["is", "isNot"],
  buildingMaterial: ["is", "isNot"],
  storey: ["is", "isNot"],
  height: ["is", "isNot", "lessThan", "greaterThan"],
  thickness: ["is", "isNot", "lessThan", "greaterThan"],
  name: ["is", "isNot", "contains"],
};

/** Why `criterion` is invalid, in the core's words; `null` if it is valid. */
function criterionProblem({ field, operator, value }: Criterion): string | null {
  const operators = CRITERION_OPERATORS[field];
  if (operators === undefined) {
    return `unknown field "${field}"; the fields are ${Object.keys(CRITERION_OPERATORS).join(", ")}`;
  }
  if (!["is", "isNot", "lessThan", "greaterThan", "contains"].includes(operator)) {
    return `unknown operator "${operator}"; the operators are is, isNot, lessThan, greaterThan, contains`;
  }
  if (!operators.includes(operator)) {
    return `the field "${field}" has no operator "${operator}"; it has ${operators.join(", ")}`;
  }
  const shown = JSON.stringify(value);
  if (field === "height" || field === "thickness") {
    return typeof value === "number"
      ? null
      : `the value of "${field}" needs to be a number in metres, not ${shown}`;
  }
  if (field === "layer" || field === "assembly" || field === "buildingMaterial") {
    return typeof value === "string" || value === null
      ? null
      : `the value of "${field}" needs to be an ID or null, not ${shown}`;
  }
  return typeof value === "string"
    ? null
    : `the value of "${field}" needs to be a text, not ${shown}`;
}

/** Whether a component with `properties` meets the valid `criterion`, as in the core. */
function criterionHolds(
  { field, operator, value }: Criterion,
  properties: CriterionProperties,
): boolean {
  const actual = properties[field] ?? null;
  if (typeof value === "number") {
    if (typeof actual !== "number") {
      return operator === "isNot";
    }
    const equal = Math.abs(actual - value) <= 1e-9;
    switch (operator) {
      case "is":
        return equal;
      case "isNot":
        return !equal;
      case "lessThan":
        return actual < value && !equal;
      default:
        return actual > value && !equal;
    }
  }
  if (operator === "contains") {
    return (
      typeof actual === "string" &&
      typeof value === "string" &&
      actual.toLowerCase().includes(value.toLowerCase())
    );
  }
  return (actual === value) === (operator === "is");
}

/** The Project Entities of a project state in the mock, by ID: their record and contents. */
type MockEntities = Map<string, { recordPath: string; contents: string }>;

/**
 * The Project Entities of `project` with the wall parameters `parameters` and the CAD
 * Attributes `attributes`, as the kernel indexes them: each 3D Object by its scene data,
 * meshes, Geometry Hints and parameters, each Storey and each CAD Attribute entry.
 */
function mockEntities(
  project: ProjectState,
  parameters: ReadonlyMap<string, MockWallParameters>,
  attributes: MockAttributes,
): MockEntities {
  const entities: MockEntities = new Map();
  for (const entityId of entityIdsOf(project)) {
    entities.set(entityId, {
      recordPath: `objects/${entityId}/object.json`,
      contents: JSON.stringify([
        project.scenes.map((scene) => [
          scene.walls.filter((wall) => wall.entityId === entityId),
          scene.meshes.filter((mesh) => mesh.entityId === entityId),
        ]),
        project.geometryHints.filter((hint) => hint.entityId === entityId),
        parameters.get(entityId) ?? null,
      ]),
    });
  }
  for (const storey of project.storeys) {
    entities.set(storey.id, { recordPath: "storeys.json", contents: JSON.stringify(storey) });
  }
  for (const kind of Object.keys(attributes) as CadAttributeKind[]) {
    for (const entry of attributes[kind]) {
      entities.set(entry.id, { recordPath: `cad/${kind}.json`, contents: JSON.stringify(entry) });
    }
  }
  return entities;
}

/**
 * The Change Entries from the entities `before` to `after`, like the kernel's Change
 * Summary: one per entity that is new, different or gone; updated first, then created,
 * then deleted, each by record path and ID.
 */
function mockChangeEntries(before: MockEntities, after: MockEntities): ChangeEntry[] {
  const entries: ChangeEntry[] = [];
  for (const [entityId, entity] of after) {
    const old = before.get(entityId);
    if (old === undefined) {
      entries.push({ entityId, operation: "created", recordPath: entity.recordPath });
    } else if (old.recordPath !== entity.recordPath || old.contents !== entity.contents) {
      entries.push({ entityId, operation: "updated", recordPath: entity.recordPath });
    }
  }
  for (const [entityId, entity] of before) {
    if (!after.has(entityId)) {
      entries.push({ entityId, operation: "deleted", recordPath: entity.recordPath });
    }
  }
  const rank = { updated: 0, created: 1, deleted: 2 } as const;
  const order = (left: string, right: string) => (left < right ? -1 : left > right ? 1 : 0);
  return entries.sort(
    (left, right) =>
      rank[left.operation] - rank[right.operation] ||
      order(left.recordPath, right.recordPath) ||
      order(left.entityId, right.entityId),
  );
}

/**
 * The walls `walls` of a scene for one change, by ID, each with its own copy of its
 * connections, and the edits of those connections, in both walls like `RecordEdits` of the
 * kernel. `tidy` leaves out the lists without entries afterwards, like the core.
 */
function connectionEdits(walls: readonly SceneWall[]) {
  const edited = new Map(
    walls.map((wall): [string, SceneWall] => [
      wall.entityId,
      { ...wall, connections: structuredClone(wall.connections) },
    ]),
  );
  const connectionsOf = (id: string) => edited.get(id)!.connections;
  const onBodyKey = (end: WallEnd) => (end === "start" ? "startOnBody" : "endOnBody");
  const onBody = (own: WallEndRef) => (connectionsOf(own.wallId)[onBodyKey(own.end)] ??= []);
  const bodyOf = (id: string) => (connectionsOf(id).body ??= []);
  /** Connects the wall ends `a` and `b`, in both walls. */
  const connect = (a: WallEndRef, b: WallEndRef) => {
    for (const [own, partner] of [
      [a, b],
      [b, a],
    ]) {
      const at = connectionsOf(own.wallId)[own.end];
      if (!at.some(sameEnd(partner))) {
        at.push(partner);
      }
    }
  };
  /** Connects the wall end `butting` to the body of `through` (T), in both walls. */
  const tee = (butting: WallEndRef, through: string) => {
    if (!onBody(butting).includes(through)) {
      onBody(butting).push(through);
    }
    if (!bodyOf(through).some(sameEnd(butting))) {
      bodyOf(through).push(butting);
    }
  };
  /** Dissolves the T joint of the wall end `butting` and the body of `through`. */
  const untee = (butting: WallEndRef, through: string) => {
    connectionsOf(through).body = bodyOf(through).filter((end) => !sameEnd(butting)(end));
    connectionsOf(butting.wallId)[onBodyKey(butting.end)] = onBody(butting).filter(
      (other) => other !== through,
    );
  };
  /** The wall end `own` leaves every wall it was connected to, e.g. because it moves. */
  const leave = (own: WallEndRef) => {
    for (const partner of connectionsOf(own.wallId)[own.end]) {
      const at = connectionsOf(partner.wallId);
      at[partner.end] = at[partner.end].filter((other) => !sameEnd(own)(other));
    }
    connectionsOf(own.wallId)[own.end] = [];
    for (const through of [...onBody(own)]) {
      untee(own, through);
    }
  };
  /** Where the end `butting` lies along the axis `axis`, from its start. */
  const alongOf = (butting: WallEndRef, axis: SceneWall["axis"]) => {
    const [x, y] = axisPoint(edited.get(butting.wallId)!.axis, butting.end);
    const [[startX, startY], [endX, endY]] = axis;
    return ((x - startX) * (endX - startX) + (y - startY) * (endY - startY)) / axisLength(axis);
  };
  /** Dissolves the T joints on the body of `id` whose end no longer lies strictly on it. */
  const dissolveDetached = (id: string) => {
    const { axis } = edited.get(id)!;
    for (const butting of [...bodyOf(id)]) {
      const along = alongOf(butting, axis);
      if (!(along > 1e-9 && along < axisLength(axis) - 1e-9)) {
        untee(butting, id);
      }
    }
  };
  const tidy = () => {
    for (const wall of edited.values()) {
      for (const key of ["startOnBody", "endOnBody", "body"] as const) {
        if (wall.connections[key]?.length === 0) {
          delete wall.connections[key];
        }
      }
    }
  };
  return {
    walls: edited,
    connectionsOf,
    onBody,
    bodyOf,
    connect,
    tee,
    untee,
    leave,
    alongOf,
    dissolveDetached,
    tidy,
  };
}

/**
 * `part`, a wall or a mesh of a scene, marked `locked` if its ID is among `locked` (#171);
 * otherwise as it is, open.
 */
function withLock<Part extends { entityId: string; locked?: boolean }>(
  part: Part,
  locked: ReadonlySet<string>,
): Part {
  return locked.has(part.entityId) ? { ...part, locked: true } : part;
}

/**
 * The answer to a change the kernel blocks with the Validation Errors `errors`: the report
 * of the open project in the state `state` with them, and the message starting with
 * `notDone`, e.g. „Die Wand wurde nicht angelegt: …“.
 */
function blocked(
  state: ProjectState,
  notDone: string,
  errors: readonly ProjectDiagnostic[],
): Promise<Result<ChangeResult, ErrorMessage>> {
  return Promise.resolve({
    status: "ok",
    data: {
      status: "blocked",
      report: [...structuredClone(state.diagnostics), ...errors],
      message: `${notDone}: ${errors.map((diagnostic) => diagnostic.message).join("; ")}.`,
      state,
      entries: [],
    },
  });
}

/**
 * The answer to an accepted change with the Change Entries `entries`, none if it changed
 * nothing, after which the open project has the state `state`.
 */
function accepted(
  state: ProjectState,
  entries: ChangeEntry[] = [],
  notice: string | null = null,
): Promise<Result<ChangeResult, ErrorMessage>> {
  return Promise.resolve({
    status: "ok",
    data: {
      status: "accepted",
      report: structuredClone(state.diagnostics),
      message: null,
      // Like the core, left out without one.
      ...(notice === null ? {} : { notice }),
      state,
      entries,
    },
  });
}

function error<T>(message: string): Promise<Result<T, ErrorMessage>> {
  return Promise.resolve({ status: "error", error: { message } });
}
