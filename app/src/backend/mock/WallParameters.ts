/*
 * The parameters of the walls in the mock: the parameter list of the wall as the kernel
 * describes it, the presets, the values of a wall (from its scene data and mesh and what the
 * changes gave it), where its reference line lies, and the checks of them in the kernel's
 * wording.
 */

import type {
  ParameterDefinition,
  ParameterSetting,
  ParameterValue,
  ProjectDiagnostic,
  SceneWall,
} from "../BackendClient";
import { PLANE_TOLERANCE, type Point } from "../../plan/Plane";
import { leftAtEnds, roundCoordinate } from "../../plan/WallPlan";
import {
  MOCK_ASSEMBLIES,
  MOCK_HATCH_ORIENTATIONS,
  MOCK_LAYERS,
  MOCK_LINE_TYPES,
  MOCK_MATERIALS,
  isMockUsedWith,
  type MockAttributeEntry,
  type MockAttributes,
} from "./Attributes";
import type { MockProjectState } from "./MockProject";
import { MOCK_RENOVATION_STATUS, MOCK_RENOVATION_STATUSES } from "./RenovationStatus";
import { slabContour } from "./SlabParameters";

/** The parameter values of a wall in the mock, by key of {@link MOCK_WALL_PARAMETERS}. */
export type MockWallParameters = Record<string, ParameterValue | null>;

/** The key of the description of a component (#283), a free text beside its name. */
export const MOCK_DESCRIPTION = "description";

/** The most characters a description may have, as in the kernel. */
const MAX_DESCRIPTION = 500;

/** The sides of a wall with a Surface of their own (#187) and their labels, as in the core. */
export const MOCK_WALL_SIDES = [
  ["left", "Links"],
  ["right", "Rechts"],
  ["start", "Anfang"],
  ["end", "Ende"],
  ["top", "Oben"],
  ["bottom", "Unten"],
] as const;

/** The parameter list of the wall, as the kernel describes it, with the mock's attributes. */
export const MOCK_WALL_PARAMETERS: ParameterDefinition[] = (() => {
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
    // The options are the Storeys of the open project (see `parameterList`).
    parameter("baseStorey", "Bezugsgeschoss", "storeys", "storey"),
    parameter("baseOffset", "Versatz", "storeys", "length"),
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
    // Every kind has them, after the list of its own: the Renovation Status (#319), then the
    // description (#283).
    parameter(MOCK_RENOVATION_STATUS, "Umbau-Status", "general", "choice", {
      options: MOCK_RENOVATION_STATUSES,
    }),
    parameter(MOCK_DESCRIPTION, "Beschreibung", "general", "text", { optional: true }),
  ];
})();

/**
 * The parameters of the Werkzeug-Voreinstellungen of the wall, as in the core: those of
 * {@link MOCK_WALL_PARAMETERS} without the description, which belongs to one wall (#283).
 */
export const MOCK_WALL_PRESET_PARAMETERS: ParameterDefinition[] = MOCK_WALL_PARAMETERS.filter(
  ({ key }) => key !== MOCK_DESCRIPTION && key !== "baseStorey",
);

/**
 * The kernel's check of the description of the wall `id` with `values`: no more than 500
 * characters, in its wording; `null` if it fits.
 */
export function descriptionError(id: string, values: MockWallParameters): string | null {
  const description = values[MOCK_DESCRIPTION];
  return typeof description === "string" && [...description].length > MAX_DESCRIPTION
    ? `wall ${id} description must be a text of at most ${MAX_DESCRIPTION} characters`
    : null;
}

/** The standard values of the Werkzeug-Voreinstellungen of the wall, as in the core. */
export const MOCK_WALL_PRESETS: MockWallParameters = {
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
  renovationStatus: "new",
};

/**
 * The values of a new wall from `parameters`, like the core: a Layer missing among `layers`
 * (the Layers of the mock) falls back to the first of them, an Assembly or Building Material
 * the mock lacks falls back too, and `notice` says so in the core's words.
 */
export function newWallValues(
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

/** The Reference Side after each, like the kernel's; `left` after `layer` and `free`. */
export const NEXT_SIDE: Record<string, string> = { left: "center", center: "right", right: "left" };

/** The keys that together give where the reference line lies. */
export const REFERENCE_LINE = ["referenceSide", "referenceLayerBoundary", "referenceOffset"];

/**
 * The mock's Reference Side of `wall` when no change gave it one: from where its reference
 * line lies, `free` if not on a face or in the middle.
 */
function sideOf(wall: SceneWall): string {
  const near = (value: number) => Math.abs(wall.referenceOffset - value) <= PLANE_TOLERANCE;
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
export function mockLayers(values: MockWallParameters, thickness: number): number[] {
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
export function mockReferenceOffset(values: MockWallParameters, layers: number[]): number | null {
  const thickness = roundCoordinate(layers.reduce((sum, layer) => sum + layer, 0));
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
        ? roundCoordinate(layers.slice(0, boundary).reduce((sum, layer) => sum + layer, 0))
        : null;
    }
    case "free": {
      const offset = values.referenceOffset;
      return typeof offset === "number" && offset >= 0 && offset <= thickness ? offset : null;
    }
    default:
      return roundCoordinate(thickness / 2);
  }
}

/**
 * The kernel's Validation Error of a wall `id` with `values` whose reference line lies
 * outside it, in its wording; `null` if it lies inside.
 */
export function referenceLineError(id: string, values: MockWallParameters): string | null {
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
  const thickness = roundCoordinate(layers.reduce((sum, layer) => sum + layer, 0));
  return `wall ${id} parameters.referenceOffset must be a number from 0 to ${thickness}, its total thickness`;
}

/**
 * `wall` with its axis on the reference line `offset` from its left face, so that the left
 * face stays where it is; coordinates rounded to 1e-9 m like the kernel's.
 */
export function withReferenceOffset(wall: SceneWall, offset: number): SceneWall {
  const shift = wall.referenceOffset - offset;
  // Across the axis at each end; radial on an arc, which keeps its angle.
  const [leftAtStart, leftAtEnd] = leftAtEnds(wall);
  const moved = ([x, y]: readonly [number, number], left: Point): [number, number] => [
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
 * The parameter values `values` of a wall with `settings`, like the kernel: a thickness, or
 * `structure` `thickness`, drops the Assembly; an Assembly, or `structure` `assembly`, drops
 * thickness and Building Material; „Seiten einzeln“ on drops „Alle Seiten“, off the sides.
 */
export function withSettings(
  values: MockWallParameters,
  settings: readonly ParameterSetting[],
): MockWallParameters {
  const next = { ...values };
  // Like the kernel (#323): a new Top Storey takes both offsets back to 0, unless the same
  // change names them.
  const binding = settings.find(({ key }) => key === "topStorey")?.value;
  if (typeof binding === "string" && binding !== (values.topStorey ?? null)) {
    for (const key of ["baseOffset", "topOffset"]) {
      if (!settings.some((setting) => setting.key === key) && Number(values[key] ?? 0) !== 0) {
        next[key] = 0;
      }
    }
  }
  for (const { key, value } of settings) {
    // An empty description is left out, like the kernel.
    next[key] = key === MOCK_DESCRIPTION && value === "" ? null : value;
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

/**
 * The parameter values of the wall `wallId` of the open project in `state`: thickness,
 * Reference Side and height from its scene data and mesh, the rest from the values the changes
 * gave it; `null` if the scenes have no such wall.
 */
export function wallParameters(state: MockProjectState, wallId: string): MockWallParameters | null {
  const scene = state.project.scenes.find((candidate) =>
    candidate.walls.some((wall) => wall.entityId === wallId),
  );
  const wall = scene?.walls.find((candidate) => candidate.entityId === wallId);
  if (scene === undefined || wall === undefined) {
    return null;
  }
  const mesh = scene.meshes.find((candidate) => candidate.entityId === wallId);
  const heights = (mesh?.positions ?? []).filter((_, index) => index % 3 === 2);
  const height = heights.length === 0 ? 2.8 : Math.max(...heights) - Math.min(...heights);
  const given = state.parameters.get(wallId);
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
    renovationStatus: "new",
    description: null,
    ...given,
    baseStorey: scene.storeyId,
    height: roundCoordinate(height),
    arcAngle: wall.arcAngle,
    thickness: given?.structure === "assembly" ? null : wall.thickness,
    // At a wall with Assembly a field counts for nothing, its layers have their own (#195).
    hatchOrientation:
      given?.structure === "assembly" ? "global" : (given?.hatchOrientation ?? "global"),
  };
}

/** The IDs of the walls of the open project in `state` on a Layer for which `which` holds. */
export function wallsOnLayers(
  state: MockProjectState,
  which: (layer: MockAttributeEntry) => boolean,
): Set<string> {
  const layers = new Set(state.attributes.layer.filter(which).map((layer) => layer.id));
  return new Set(
    state.project.scenes
      .flatMap((scene) => scene.walls)
      .map((wall) => wall.entityId)
      .filter((id) => {
        const layer = wallParameters(state, id)?.layerRef;
        return typeof layer === "string" && layers.has(layer);
      }),
  );
}

/**
 * The walls of the scenes of the open project in `state` on each Layer and with each Line
 * Type of their contour or of their boundaries (#180), by its ID, then the slabs with each
 * Line Type of their contour (#471).
 */
export function attributeUsages(state: MockProjectState): Map<string, string[]> {
  const usages = new Map<string, string[]>();
  for (const wall of state.project.scenes.flatMap((scene) => scene.walls)) {
    const values = wallParameters(state, wall.entityId);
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
  for (const { entityId } of state.project.scenes.flatMap((scene) => scene.slabs ?? [])) {
    const { lineType } = slabContour(state, entityId);
    if (lineType !== null) {
      usages.set(lineType, [...(usages.get(lineType) ?? []), entityId]);
    }
  }
  return usages;
}

/** The errors of the walls in `state` whose Assembly in `attributes` is not for walls. */
export function wallAssemblyErrors(
  state: MockProjectState,
  attributes: MockAttributes,
): ProjectDiagnostic[] {
  return state.project.scenes
    .flatMap((scene) => scene.walls)
    .flatMap(({ entityId }) => {
      const assembly = wallParameters(state, entityId)?.assemblyRef;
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

/** The Layers of `attributes`, as options; a missing Layer falls back to the first (#177). */
export function layerOptions(attributes: MockAttributes): { value: string; label: string }[] {
  return attributes.layer.map(({ id, values }) => ({
    value: id,
    label: String(values.name),
  }));
}

/**
 * The parameter list of the wall like the kernel's, with the CAD Attributes `attributes` (its
 * Layers and Surfaces, only the Assemblies for walls, #181) and `storeys` as options.
 */
export function wallParameterList(
  attributes: MockAttributes,
  storeys: readonly { value: string; label: string }[],
): ParameterDefinition[] {
  const notForWalls = (id: string) =>
    attributes.assembly.some((entry) => entry.id === id && !isMockUsedWith(entry, "wall"));
  const surfaces = attributes.surface.map(({ id, values }) => ({
    value: id,
    label: String(values.name),
  }));
  return structuredClone(MOCK_WALL_PARAMETERS).map((parameter) => {
    if (parameter.kind === "storey") {
      return { ...parameter, options: [...storeys] };
    }
    if (parameter.key === "assemblyRef") {
      return {
        ...parameter,
        options: parameter.options.filter(({ value }) => !notForWalls(value)),
      };
    }
    if (parameter.attributeKind === "surface") {
      return { ...parameter, options: surfaces };
    }
    if (parameter.key === "layerRef") {
      return { ...parameter, options: layerOptions(attributes) };
    }
    return parameter;
  });
}

/**
 * The notice of „Wand anlegen“ and „Wände anlegen“ like the core's: `fallback`, the notice
 * of the values that fell back, then, for the new walls on `layers` that lie on a hidden
 * Layer of `attributes` (#177), „Die neue Wand liegt auf dem ausgeblendeten Layer „Möbel“ und
 * ist nicht zu sehen.“ (for several „Die neuen Wände liegen … und sind …“); `null` without
 * either.
 */
export function newWallsNotice(
  attributes: MockAttributes,
  fallback: string | null,
  layers: readonly (ParameterValue | null | undefined)[],
): string | null {
  const hidden = layers.flatMap((layerRef) =>
    attributes.layer.filter((layer) => layer.id === layerRef && layer.values.visible === false),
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

/**
 * Gesperrter Layer (#171) like the kernel: for the first pair of a wall ID and a Layer of
 * `attributes` it is or will be on that is locked, the error „Die Wand wall-002 liegt auf dem
 * gesperrten Layer „Tragwerk““; none if no Layer is locked.
 */
export function lockErrors(
  attributes: MockAttributes,
  walls: readonly (readonly [string, ParameterValue | null | undefined])[],
): ProjectDiagnostic[] {
  for (const [wallId, layerRef] of walls) {
    const layer = attributes.layer.find(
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
