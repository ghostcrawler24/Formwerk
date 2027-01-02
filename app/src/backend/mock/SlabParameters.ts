/*
 * The parameters of the slabs in the mock (#305): the parameter list of the slab as the kernel
 * describes it, the presets, the values of a slab (from its scene data and what the changes
 * gave it), where its reference line lies below its top, and the checks of them in the
 * kernel's wording. The slab has no axis: a new Reference Side keeps the body and moves the
 * `baseOffset`.
 */

import type {
  ParameterDefinition,
  ParameterSetting,
  ParameterValue,
  ProjectDiagnostic,
  SceneSlab,
} from "../BackendClient";
import { roundCoordinate } from "../../plan/WallPlan";
import type { MockAttributes } from "./Attributes";
import {
  MOCK_ASSEMBLIES,
  MOCK_LAYERS,
  MOCK_LINE_TYPES,
  MOCK_MATERIALS,
  assemblyLayers,
} from "./Attributes";
import { conditionError } from "./Conditions";
import { firstSolidLineType } from "./Contour";
import type { MockContent } from "./Meshes";
import type { MockChange, MockProjectState } from "./MockProject";
import { blockedBy, changedTo, invalid, noChange } from "./MockProject";
import { newParameters } from "./PresetFallbacks";
import { MOCK_RENOVATION_STATUS, MOCK_RENOVATION_STATUSES, renovationStatusError } from "./RenovationStatus";
import {
  hasSeparateSides,
  MOCK_SLAB_SIDES,
  sideSurfaceParameters,
  sprayedSettings,
  switchSides,
} from "./SideSurfaces";
import { slopeErrors } from "./SlabSlopes";
import { slabMesh } from "./Slabs";

/** The parameter values of a slab in the mock, by key of {@link MOCK_SLAB_PARAMETERS}. */
export type MockSlabParameters = Record<string, ParameterValue | null>;

/** Thickness of a new slab without Werkzeug-Voreinstellungen, as in the core (metres). */
export const MOCK_SLAB_THICKNESS = 0.25;

/** The keys that together give which line of the slab lies on its height. */
const REFERENCE_LINE = ["referenceSide", "referenceLayerBoundary", "referenceOffset"];

/** The parameter list of the slab, as the kernel describes it, with the mock's attributes. */
export const MOCK_SLAB_PARAMETERS: ParameterDefinition[] = (() => {
  const onlyWith = (key: string, value: string) => ({ key, values: [value], negated: false });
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
    parameter("referenceSide", "Bezugsseite", "geometry", "choice", {
      options: [
        { value: "top", label: "Oben" },
        { value: "bottom", label: "Unten" },
        { value: "center", label: "Mitte" },
        { value: "layer", label: "Schicht" },
        { value: "free", label: "Frei" },
      ],
    }),
    parameter("referenceLayerBoundary", "Schichtgrenze", "geometry", "integer", {
      min: { value: 1, inclusive: true },
      condition: onlyWith("referenceSide", "layer"),
    }),
    parameter("referenceOffset", "Abstand ab Oberkante", "geometry", "length", {
      min: { value: 0, inclusive: true },
      condition: onlyWith("referenceSide", "free"),
    }),
    // The options are the Storeys of the open project (see `toolParameterList`).
    parameter("baseStorey", "Bezugsgeschoss", "storeys", "storey"),
    parameter("baseOffset", "Versatz", "storeys", "length"),
    parameter("function", "Funktion", "general", "choice", {
      options: [
        { value: "floor", label: "Boden" },
        { value: "ceiling", label: "Decke" },
        { value: "baseSlab", label: "Bodenplatte" },
        { value: "flatRoof", label: "Flachdach" },
      ],
    }),
    parameter("structure", "Dicke oder Aufbau", "structure", "choice", {
      options: [
        { value: "thickness", label: "Dicke" },
        { value: "assembly", label: "Aufbau" },
      ],
    }),
    parameter("thickness", "Dicke", "structure", "length", {
      min: { value: 0, inclusive: false },
      condition: onlyWith("structure", "thickness"),
    }),
    parameter("materialRef", "Baustoff", "structure", "cadAttribute", {
      attributeKind: "buildingMaterial",
      options: MOCK_MATERIALS,
      optional: true,
      condition: onlyWith("structure", "thickness"),
    }),
    parameter("assemblyRef", "Aufbau", "structure", "cadAttribute", {
      attributeKind: "assembly",
      options: MOCK_ASSEMBLIES.map(({ value, label }) => ({ value, label })),
      condition: onlyWith("structure", "assembly"),
    }),
    parameter("layerRef", "Layer", "display", "cadAttribute", {
      attributeKind: "layer",
      options: MOCK_LAYERS,
    }),
    // The cover hatch (#320): its pattern is one used with `cover`, none without a pattern.
    parameter("coverHatchRef", "Deckschraffur", "display", "cadAttribute", {
      attributeKind: "hatchPattern",
      options: [],
      optional: true,
    }),
    parameter("coverForegroundPen", "Vordergrundstift", "display", "pen", {
      min: { value: 1, inclusive: true },
      max: { value: 255, inclusive: true },
    }),
    parameter("coverBackgroundPen", "Hintergrundstift", "display", "pen", {
      optional: true,
      min: { value: 1, inclusive: true },
      max: { value: 255, inclusive: true },
    }),
    parameter("coverHatchOrientation", "Ausrichtung der Deckschraffur", "display", "choice", {
      options: [
        { value: "global", label: "Global" },
        { value: "element", label: "Am Element" },
        { value: "distorted", label: "Verzerrt" },
      ],
    }),
    // None is pen 1 and solid, as in the record, like the wall's (#471).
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
    // Like the wall's, with the sides of the slab (#478).
    ...sideSurfaceParameters(MOCK_SLAB_SIDES),
    parameter(MOCK_RENOVATION_STATUS, "Umbau-Status", "general", "choice", {
      options: MOCK_RENOVATION_STATUSES,
    }),
    parameter("description", "Beschreibung", "general", "text", { optional: true }),
  ];
})();

/** The parameters of the Werkzeug-Voreinstellungen of the slab: without the description. */
export const MOCK_SLAB_PRESET_PARAMETERS: ParameterDefinition[] = MOCK_SLAB_PARAMETERS.filter(
  ({ key }) => key !== "description" && key !== "baseStorey",
);

/** The standard values of the Werkzeug-Voreinstellungen of the slab, as in the core. */
export const MOCK_SLAB_PRESETS: MockSlabParameters = {
  referenceSide: "top",
  referenceLayerBoundary: null,
  referenceOffset: null,
  baseOffset: 0,
  function: "floor",
  structure: "thickness",
  thickness: MOCK_SLAB_THICKNESS,
  materialRef: null,
  assemblyRef: null,
  layerRef: MOCK_LAYERS[0].value,
  coverHatchRef: null,
  coverForegroundPen: 1,
  coverBackgroundPen: null,
  coverHatchOrientation: "global",
  cutContourPen: 1,
  cutContourLineTypeRef: MOCK_LINE_TYPES[0].value,
  surface: null,
  separateSides: false,
  ...Object.fromEntries(MOCK_SLAB_SIDES.map(([side]) => [`sideSurfaces.${side}`, null])),
  renovationStatus: "new",
};

/**
 * The thicknesses of the layers of a slab with `values`, from the top down: those of its
 * Assembly in `attributes`, or one layer of its thickness.
 */
export function slabLayers(values: MockSlabParameters, attributes: MockAttributes): number[] {
  const layers =
    values.structure === "assembly" ? assemblyLayers(attributes, values.assemblyRef) : null;
  return layers ?? [typeof values.thickness === "number" ? values.thickness : MOCK_SLAB_THICKNESS];
}

const sum = (numbers: readonly number[]) => roundCoordinate(numbers.reduce((a, b) => a + b, 0));

/**
 * How far the reference line of a slab with `values` lies below its top, like the kernel;
 * `null` for a Reference Side the slab cannot have.
 */
export function slabReferenceOffset(
  values: MockSlabParameters,
  attributes: MockAttributes,
): number | null {
  const layers = slabLayers(values, attributes);
  const total = sum(layers);
  switch (values.referenceSide ?? "top") {
    case "top":
      return 0;
    case "bottom":
      return total;
    case "center":
      return roundCoordinate(total / 2);
    case "layer": {
      const boundary = values.referenceLayerBoundary;
      return typeof boundary === "number" &&
        Number.isInteger(boundary) &&
        boundary >= 1 &&
        boundary < layers.length
        ? sum(layers.slice(0, boundary))
        : null;
    }
    case "free": {
      const offset = values.referenceOffset;
      return typeof offset === "number" && offset >= 0 && offset <= total ? offset : null;
    }
    default:
      return null;
  }
}

/** The kernel's Validation Error of the Reference Side of the slab `id`, `null` if it fits. */
export function slabReferenceError(
  id: string,
  values: MockSlabParameters,
  attributes: MockAttributes,
): string | null {
  if (values.referenceSide === "layer" && values.structure !== "assembly") {
    return `slab ${id} parameters.referenceSide layer needs an Assembly (parameters.assemblyRef)`;
  }
  if (slabReferenceOffset(values, attributes) !== null) {
    return null;
  }
  if (values.referenceSide === "layer") {
    return `slab ${id} parameters.referenceLayerBoundary must be a whole number from 1 to ${slabLayers(values, attributes).length - 1}, a boundary between two layers of its Assembly`;
  }
  return `slab ${id} parameters.referenceOffset must be a number from 0 to ${sum(slabLayers(values, attributes))}, its total thickness`;
}

/** The elevation of the Storey whose scene holds the slab `slabId`, and the slab. */
function findSlab(
  state: MockProjectState,
  slabId: string,
): { slab: SceneSlab; elevation: number; storeyId: string } | null {
  for (const scene of state.project.scenes) {
    const slab = scene.slabs?.find((candidate) => candidate.entityId === slabId);
    if (slab !== undefined) {
      const storey = state.project.storeys.find((candidate) => candidate.id === scene.storeyId);
      return { slab, elevation: storey?.elevation ?? 0, storeyId: scene.storeyId };
    }
  }
  return null;
}

/** Whether the mock has the slab `slabId`. */
export function isSlab(state: MockProjectState, slabId: string): boolean {
  return findSlab(state, slabId) !== null;
}

/** The values of the slab `slabId`: the scene data, then what the changes gave it. */
export function slabParameters(state: MockProjectState, slabId: string): MockSlabParameters | null {
  const found = findSlab(state, slabId);
  if (found === null) {
    return null;
  }
  const given = state.parameters.get(slabId);
  const values: MockSlabParameters = {
    ...MOCK_SLAB_PRESETS,
    // Solid without the field; only a new slab gets the first solid Line Type (#471).
    cutContourLineTypeRef: null,
    description: null,
    ...given,
    baseStorey: found.storeyId,
  };
  if (values.structure !== "assembly") {
    values.thickness = given?.thickness ?? found.slab.thickness;
  }
  return values;
}

/**
 * What the contour of the slab `slabId` is drawn with (#471): its pen, 1 without one, and its
 * Line Type, `null` for a solid line, also for one the project lacks.
 */
export function slabContour(
  state: MockProjectState,
  slabId: string,
): { pen: number; lineType: string | null } {
  const values = slabParameters(state, slabId);
  const lineType = state.attributes.lineType.find(({ id }) => id === values?.cutContourLineTypeRef);
  return { pen: Number(values?.cutContourPen ?? 1), lineType: lineType?.id ?? null };
}

/** The keys of the Surfaces of a slab: all sides, then each side (#478). */
const SURFACE_KEYS = ["surface", ...MOCK_SLAB_SIDES.map(([side]) => `sideSurfaces.${side}`)];

/** The IDs of the Surfaces the slab `slabId` names for its sides (#478), each once. */
export function slabSurfaces(state: MockProjectState, slabId: string): string[] {
  const values = slabParameters(state, slabId);
  const ids = SURFACE_KEYS.map((key) => values?.[key]);
  return [...new Set(ids.filter((id): id is string => typeof id === "string"))];
}

/**
 * The Building Material of the layer `layer` (from the top, from 0) of a slab with `values`:
 * its own of a slab with a thickness, that of the row of its Assembly in `attributes` else.
 */
function layerMaterial(
  attributes: MockAttributes,
  values: MockSlabParameters,
  layer: number,
): ParameterValue | null {
  if (values.structure !== "assembly") {
    return values.materialRef ?? null;
  }
  const rows = attributes.assembly.find(({ id }) => id === values.assemblyRef)?.values.layers;
  const row = Array.isArray(rows) ? rows[layer] : undefined;
  return row?.find(({ key }) => key === "materialRef")?.value ?? null;
}

/**
 * The Surface the faces named `face` of the layer `layer` (from the top, from 0) of the slab
 * `slabId` show, like the core (#478): that of their side (`edge-<n>` and `cutout-<k>-edge-<n>`
 * are on the side `edge`), else that of all sides, else that of the layer's Building Material,
 * which alone holds without a `face` and for the faces between two layers; `null` for none. A
 * Surface the project lacks counts for none.
 */
export function slabSurface(
  state: MockProjectState,
  slabId: string,
  layer: number,
  face?: string,
): string | null {
  const values = slabParameters(state, slabId) ?? {};
  const materialRef = layerMaterial(state.attributes, values, layer);
  const material = state.attributes.buildingMaterial.find(({ id }) => id === materialRef);
  const side = face !== undefined && /^(cutout-\d+-)?edge-/.test(face) ? "edge" : face;
  const named = MOCK_SLAB_SIDES.some(([name]) => name === side)
    ? [values[`sideSurfaces.${side}`], values.surface]
    : [];
  const known = [...named, material?.values.surfaceRef].find((id) =>
    state.attributes.surface.some((entry) => entry.id === id),
  );
  return typeof known === "string" ? known : null;
}

/**
 * The kernel's errors of a slab `id` whose Line Type of the contour or a Surface of whose
 * sides (#478) `attributes` lack.
 */
function referenceErrors(
  id: string,
  values: MockSlabParameters | null,
  attributes: MockAttributes,
): ProjectDiagnostic[] {
  const missing = (key: string, label: string, entries: readonly { id: string }[]) => {
    const target = values?.[key];
    return typeof target !== "string" || entries.some((entry) => entry.id === target)
      ? []
      : [
          {
            severity: "error" as const,
            entityId: id,
            recordPath: `objects/${id}/object.json`,
            message: `slab ${id} parameters.${key} references missing ${label} ${target}`,
          },
        ];
  };
  return [
    ...missing("cutContourLineTypeRef", "Line Type", attributes.lineType),
    ...SURFACE_KEYS.flatMap((key) => missing(key, "Surface", attributes.surface)),
  ];
}

/**
 * The errors of the slabs in `state` whose Line Type of the contour or a Surface of whose
 * sides `attributes` lack.
 */
export function slabReferenceErrors(
  state: MockProjectState,
  attributes: MockAttributes,
): ProjectDiagnostic[] {
  return state.project.scenes
    .flatMap((scene) => scene.slabs ?? [])
    .flatMap(({ entityId }) => referenceErrors(entityId, slabParameters(state, entityId), attributes));
}

/**
 * The values of a new slab from `parameters`; pen and Line Type of the contour they leave out
 * are pen 1 and the first solid Line Type of the project in `state`, like the core (#471). What
 * the project lacks falls back, and `notice` says so (see {@link newParameters}).
 */
export function newSlabValues(
  parameters: readonly ParameterSetting[],
  state: MockProjectState,
): { values: MockSlabParameters; notice: string | null } {
  const { settings, notice } = newParameters("slab", MOCK_SLAB_PARAMETERS, parameters, state);
  const values: MockSlabParameters = {
    cutContourPen: 1,
    cutContourLineTypeRef: firstSolidLineType(state.attributes),
    ...Object.fromEntries(settings.map(({ key, value }) => [key, value])),
  };
  if (values.structure === "assembly") {
    values.thickness = null;
  }
  // „Seiten einzeln“ follows from the sides.
  values.separateSides = hasSeparateSides(values, MOCK_SLAB_SIDES);
  return { values, notice };
}

/**
 * `values` with `settings` like the kernel: thickness drops the Assembly and the reverse,
 * „Seiten einzeln“ on drops „Alle Seiten“, off the sides (#478).
 */
export function withSlabSettings(
  values: MockSlabParameters,
  settings: readonly ParameterSetting[],
): MockSlabParameters {
  const next = { ...values };
  for (const { key, value } of settings) {
    next[key] = key === "description" && value === "" ? null : value;
    if (key === "thickness" || (key === "structure" && value === "thickness")) {
      next.structure = "thickness";
      next.assemblyRef = null;
    }
    if (key === "assemblyRef" || (key === "structure" && value === "assembly")) {
      next.structure = "assembly";
      next.thickness = null;
      next.materialRef = null;
    }
    if (key === "separateSides") {
      switchSides(next, MOCK_SLAB_SIDES, value === true);
    }
  }
  next.separateSides = hasSeparateSides(next, MOCK_SLAB_SIDES);
  return next;
}

/** The kernel's error for a setting that is none of the slab's, or `null`. */
function settingError(setting: ParameterSetting): string | null {
  if (setting.key === MOCK_RENOVATION_STATUS) {
    return renovationStatusError(setting);
  }
  const parameter = MOCK_SLAB_PARAMETERS.find(({ key }) => key === setting.key);
  if (parameter === undefined) {
    return `invalid change: ${setting.key} is no parameter of a slab`;
  }
  if (parameter.kind === "choice" && setting.value !== null) {
    const values = parameter.options.map(({ value }) => value);
    if (!values.includes(String(setting.value))) {
      return `invalid change: ${setting.key} takes one of ${values.join(", ")}`;
    }
  }
  if (setting.value === null && !parameter.optional && setting.key !== "referenceLayerBoundary" && setting.key !== "referenceOffset") {
    return `invalid change: ${setting.key} cannot be empty`;
  }
  if (parameter.kind === "integer" && typeof setting.value === "number" && !Number.isInteger(setting.value)) {
    return `invalid change: ${setting.key} takes a number`;
  }
  return null;
}

/**
 * „Einstellungen ändern“ of the slabs `entityIds` like the core: a new Reference Side, layer
 * boundary or free offset keeps the body and moves `baseOffset` (unless the change sets it),
 * thickness and top follow into the scene; a boundary or offset outside the slab, a
 * thickness of zero or less, or a slope arrow on a layer the slab no longer has (#314), is
 * blocked.
 */
export function changeSlabs(entityIds: string[], settings: ParameterSetting[]): MockChange {
  return (state) => {
    for (const setting of settings) {
      const message = settingError(setting);
      if (message !== null) {
        return invalid(message);
      }
    }
    const moves = settings.some(({ key }) => REFERENCE_LINE.includes(key));
    const sets = settings.some(({ key }) => key === "baseOffset");
    const after = new Map(state.parameters);
    const errors: ProjectDiagnostic[] = [];
    for (const id of entityIds) {
      const values = slabParameters(state, id);
      if (values === null) {
        return invalid(`invalid change: ${id} is no 3D Object of the project`);
      }
      let next = withSlabSettings(values, settings);
      // Also a side together with „Seiten einzeln“ off, which takes it away again (#478).
      const inapplicable = conditionError(MOCK_SLAB_PARAMETERS, next, id, settings);
      if (inapplicable !== null) {
        return invalid(inapplicable);
      }
      if (moves) {
        if (next.referenceSide === "layer" && typeof next.referenceLayerBoundary !== "number") {
          return invalid("invalid change: referenceSide layer needs a referenceLayerBoundary from 1");
        }
        if (next.referenceSide === "free" && typeof next.referenceOffset !== "number") {
          return invalid("invalid change: referenceSide free needs a referenceOffset");
        }
        next = {
          ...next,
          referenceLayerBoundary: next.referenceSide === "layer" ? next.referenceLayerBoundary : null,
          referenceOffset: next.referenceSide === "free" ? next.referenceOffset : null,
        };
        const before = slabReferenceOffset(values, state.attributes);
        const now = slabReferenceOffset(next, state.attributes);
        if (!sets && before !== null && now !== null) {
          next.baseOffset = roundCoordinate(Number(values.baseOffset ?? 0) + before - now);
        }
      }
      after.set(id, next);
      const message = slabReferenceError(id, next, state.attributes);
      if (message !== null) {
        errors.push({
          severity: "error",
          entityId: id,
          recordPath: `objects/${id}/object.json`,
          message,
        });
      }
      if (typeof next.thickness === "number" && !(next.thickness > 0)) {
        errors.push({
          severity: "error",
          entityId: id,
          recordPath: `objects/${id}/object.json`,
          message: `slab ${id} parameters.thickness must be greater than zero`,
        });
      }
      errors.push(...referenceErrors(id, next, state.attributes));
      // A slope arrow may name a layer the new structure lacks (#314).
      const slab = findSlab(state, id)?.slab;
      if (slab !== undefined) {
        errors.push(...slopeErrors(slab, slabLayers(next, state.attributes).length));
      }
    }
    if (errors.length > 0) {
      return blockedBy(errors);
    }
    const project = withSlabValues(state, entityIds, after);
    const unchanged = entityIds.every((id) => {
      const before = slabParameters(state, id);
      const now = after.get(id);
      return before !== null && now !== undefined && JSON.stringify(before) === JSON.stringify(now);
    });
    return unchanged ? noChange() : changedTo({ ...state, project, parameters: after });
  };
}

/**
 * The open project in `state` with the thickness, the top and the mesh of the slabs
 * `entityIds` as their values in `after` and the Assemblies of the project give them.
 */
export function withSlabValues(
  { project, attributes }: MockProjectState,
  entityIds: readonly string[],
  after: ReadonlyMap<string, MockSlabParameters>,
): MockContent {
  return {
    ...project,
    scenes: project.scenes.map((scene) => {
      const storey = project.storeys.find((candidate) => candidate.id === scene.storeyId);
      const elevation = storey?.elevation ?? 0;
      const changed = new Set<string>();
      const slabs = scene.slabs?.map((slab) => {
        const values = after.get(slab.entityId);
        if (values === undefined || !entityIds.includes(slab.entityId)) {
          return slab;
        }
        changed.add(slab.entityId);
        const thickness = sum(slabLayers(values, attributes));
        const top = roundCoordinate(
          elevation + Number(values.baseOffset ?? 0) + (slabReferenceOffset(values, attributes) ?? 0),
        );
        return { ...slab, thickness, top };
      });
      if (slabs === undefined || changed.size === 0) {
        return scene;
      }
      return {
        ...scene,
        slabs,
        meshes: scene.meshes.map((mesh) => {
          const slab = slabs.find((candidate) => candidate.entityId === mesh.entityId);
          return slab !== undefined && changed.has(slab.entityId)
            ? slabMesh(slab)
            : mesh;
        }),
      };
    }),
  };
}

/**
 * „Spritze“ of the slab `entityId` like the core: the presets `saved` of the slab (the
 * standard ones where it saved none) without the offset from the Storey, those that apply to
 * the slab as it then is and differ from its values, as {@link changeSlabs}.
 */
export function spraySlab(
  entityId: string,
  saved: Readonly<Record<string, ParameterValue | null>>,
): MockChange {
  return (state, numbers) => {
    const values = slabParameters(state, entityId);
    if (values === null) {
      return invalid(`invalid change: ${entityId} is no 3D Object of the project`);
    }
    const transferred = MOCK_SLAB_PRESET_PARAMETERS.filter(({ group }) => group !== "storeys");
    const after: MockSlabParameters = { ...values };
    for (const { key } of transferred) {
      after[key] = key in saved ? (saved[key] ?? null) : (MOCK_SLAB_PRESETS[key] ?? null);
    }
    const applicable = transferred
      .filter(
        ({ key, optional, condition }) =>
          (after[key] != null || optional) &&
          (condition === null ||
            condition.values.includes(after[condition.key] ?? null) !== condition.negated),
      )
      .map(({ key }) => ({ key, value: after[key] ?? null }));
    const settings = sprayedSettings(applicable, values, MOCK_SLAB_SIDES);
    if (settings.length === 0) {
      return noChange();
    }
    return changeSlabs([entityId], settings)(state, numbers);
  };
}

