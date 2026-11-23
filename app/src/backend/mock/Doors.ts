/*
 * The doors of the mock (#335): the parameter list and the presets of the door as the kernel
 * describes them (single-leaf hinged door, plain leaf, block frame), and the values it computes
 * from them, never stored: the clear size (lichtes Maß) and the direction of rotation after DIN.
 * Where a door sits in its wall, its threshold height and its sides stand in `scene.openings`
 * like those of a window (`Openings.ts`).
 */

import type { ParameterDefinition, ParameterValue, ProjectDiagnostic, SceneOpening } from "../BackendClient";
import { roundCoordinate } from "../../plan/WallPlan";
import { MOCK_LAYERS, MOCK_MATERIALS } from "./Attributes";
import { inOrderOf, openingRecordPath, type MockWindowParameters } from "./Openings";
import { MOCK_RENOVATION_STATUS, MOCK_RENOVATION_STATUSES } from "./RenovationStatus";
import { MOCK_REVEAL_PARAMETERS } from "./Reveal";

/** The parameter values of a door in the mock, by key of {@link MOCK_DOOR_PARAMETERS}. */
export type MockDoorParameters = MockWindowParameters;

/** The value of `leaf.kind` of a leaf with panels (#444). */
const PANELLED = "panelled";

/** The value of `slidingKind` of a sliding door on the face of its wall (#442). */
const SURFACE = "surface";

/** The value of `slidingKind` of a sliding door into its wall (#443). */
const POCKET = "pocket";

/** The kind of the door with the values `values` (`doorKind`), like the kernel: single without one. */
export function doorKind(values: MockDoorParameters | null | undefined): "single" | "double" | "sliding" {
  const kind = values?.doorKind;
  return kind === "double" || kind === "sliding" ? kind : "single";
}

/**
 * How the door with the values `values` slides (`slidingKind`), like the kernel: on the face of its
 * wall without a value; `null` for a door that does not slide.
 */
export function slidingKind(values: MockDoorParameters | null | undefined): "surface" | "pocket" | null {
  if (doorKind(values) !== "sliding") {
    return null;
  }
  return values?.slidingKind === POCKET ? POCKET : SURFACE;
}

/** The parameter list of the door, as the kernel describes it, with the mock's Layers. */
export const MOCK_DOOR_PARAMETERS: ParameterDefinition[] = (() => {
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
  const greaterThanZero = { min: { value: 0, inclusive: false } };
  const sides = [
    { value: "left", label: "Links" },
    { value: "right", label: "Rechts" },
  ];
  const material = (
    key: string,
    label: string,
    group: ParameterDefinition["group"],
    more: Partial<ParameterDefinition> = {},
  ) =>
    parameter(key, label, group, "cadAttribute", {
      attributeKind: "buildingMaterial",
      options: MOCK_MATERIALS,
      optional: true,
      ...more,
    });
  const onlyWith = (key: string, value: string) => ({
    condition: { key, values: [value], negated: false },
  });
  const options = (...pairs: [string, string][]) => ({
    options: pairs.map(([value, label]) => ({ value, label })),
  });
  const glazedCutout = onlyWith("leaf.kind", "glazedCutout");
  const panelled = onlyWith("leaf.kind", "panelled");
  const atLeastOne = { min: { value: 1, inclusive: true } };
  // What applies only to a sliding door (#442), and what only to a door that is none.
  const sliding = onlyWith("doorKind", "sliding");
  const hinged = { condition: { key: "doorKind", values: ["sliding"], negated: true } };
  // A door into the wall (#443) opens to neither side of it.
  const notIntoWall = { condition: { key: "slidingKind", values: [POCKET], negated: true } };
  return [
    parameter("width", "Breite", "dimensions", "length", greaterThanZero),
    parameter("height", "Höhe", "dimensions", "length", greaterThanZero),
    parameter("installationGap", "Einbaufuge", "dimensions", "length", {
      min: { value: 0, inclusive: true },
    }),
    parameter("clearWidth", "Lichte Breite", "dimensions", "length", { readOnly: true }),
    parameter("clearHeight", "Lichte Höhe", "dimensions", "length", { readOnly: true }),
    parameter("heightReference", "Bezug der Höhe", "height", "choice", {
      options: [
        { value: "wallBase", label: "Wandunterkante" },
        { value: "storey", label: "Geschoss" },
        { value: "projectZero", label: "Projektnull" },
        { value: "slabTop", label: "Oberkante der Decke" },
      ],
    }),
    parameter("heightAnchor", "Anker der Höhe", "height", "choice", {
      options: [
        { value: "bottom", label: "Unterkante fest" },
        { value: "top", label: "Oberkante fest" },
      ],
    }),
    parameter("thresholdHeight", "Schwellenhöhe", "height", "length", {
      condition: { key: "heightAnchor", values: ["top"], negated: true },
    }),
    parameter("headHeight", "Sturzhöhe", "height", "length", {
      condition: { key: "heightAnchor", values: ["top"], negated: false },
    }),
    // #442: the kind of the door comes first, so that what applies only to a hinged or only to a
    // sliding door is written after it.
    parameter("doorKind", "Art der Tür", "leaf", "choice", {
      ...options(["single", "Einflügelig"], ["double", "Zweiflügelig"], ["sliding", "Schiebetür"]),
    }),
    parameter("slidingKind", "Laufart", "leaf", "choice", {
      ...options([SURFACE, "Vor der Wand"], [POCKET, "In die Wand"]),
      ...sliding,
    }),
    parameter("slideTo", "Schieberichtung", "swing", "choice", {
      ...options(["left", "Zum Anfang"], ["right", "Zum Ende"]),
      ...sliding,
    }),
    parameter("overlap", "Überdeckung", "leaf", "length", {
      min: { value: 0, inclusive: true },
      ...sliding,
    }),
    parameter("hingeSide", "Bandseite", "swing", "choice", { options: sides, ...hinged }),
    parameter("swingSide", "Aufschlagseite", "swing", "choice", { options: sides, ...notIntoWall }),
    parameter("handing", "Drehrichtung", "swing", "choice", {
      options: [
        { value: "dinLeft", label: "DIN links" },
        { value: "dinRight", label: "DIN rechts" },
      ],
      readOnly: true,
      ...hinged,
    }),
    parameter("insetReference", "Einbauposition", "placement", "choice", {
      options: [
        { value: "exterior", label: "Außen" },
        { value: "interior", label: "Innen" },
        { value: "center", label: "Mitte" },
        { value: "core", label: "Kernschicht" },
      ],
    }),
    parameter("insetOffset", "Abstand zur Einbauposition", "placement", "length"),
    // #336: one or two leaves, the kind of the leaf with its cutout, undercut, handle, the
    // kind of the frame and the swing symbol.
    parameter("activeLeafShare", "Anteil Gangflügel", "leaf", "number", {
      ...greaterThanZero,
      max: { value: 1, inclusive: false },
      ...onlyWith("doorKind", "double"),
    }),
    parameter("leaf.kind", "Blattart", "leaf", "choice", {
      ...options(
        ["plain", "Glatt"],
        ["glazedCutout", "Mit Glasausschnitt"],
        ["allGlass", "Ganzglas"],
        [PANELLED, "Kassetten"],
      ),
    }),
    parameter("leaf.thickness", "Blattdicke", "leaf", "length", greaterThanZero),
    material("leaf.materialRef", "Baustoff Türblatt", "leaf"),
    parameter("leaf.cutout.x", "Ausschnitt ab Bandkante", "leaf", "length", glazedCutout),
    parameter("leaf.cutout.y", "Ausschnitt ab Blattunterkante", "leaf", "length", glazedCutout),
    parameter("leaf.cutout.width", "Breite Ausschnitt", "leaf", "length", {
      ...greaterThanZero,
      ...glazedCutout,
    }),
    parameter("leaf.cutout.height", "Höhe Ausschnitt", "leaf", "length", {
      ...greaterThanZero,
      ...glazedCutout,
    }),
    material("leaf.cutout.glazing", "Verglasung Ausschnitt", "leaf", glazedCutout),
    // #444: the panels of a panelled leaf.
    parameter("leaf.panels.rows", "Kassettenzeilen", "leaf", "integer", { ...atLeastOne, ...panelled }),
    parameter("leaf.panels.columns", "Kassettenspalten", "leaf", "integer", { ...atLeastOne, ...panelled }),
    parameter("leaf.panels.stileWidth", "Friesbreite", "leaf", "length", { ...greaterThanZero, ...panelled }),
    parameter("leaf.panels.depth", "Kassettentiefe", "leaf", "length", { ...greaterThanZero, ...panelled }),
    parameter("undercut", "Bodenluft", "leaf", "length", { min: { value: 0, inclusive: true } }),
    parameter("handle", "Griff", "leaf", "switch"),
    parameter("doorFrame.kind", "Zargenart", "doorFrame", "choice", {
      ...options(["block", "Blockzarge"], ["wraparound", "Umfassungszarge"]),
    }),
    parameter("doorFrame.width", "Ansichtsbreite", "doorFrame", "length", greaterThanZero),
    parameter("doorFrame.depth", "Zargentiefe", "doorFrame", "length", {
      ...greaterThanZero,
      ...onlyWith("doorFrame.kind", "block"),
    }),
    material("doorFrame.materialRef", "Baustoff Zarge", "doorFrame"),
    parameter("swingSymbol.angle", "Öffnungswinkel", "swing", "angle", {
      ...greaterThanZero,
      max: { value: 180, inclusive: true },
      ...hinged,
    }),
    parameter("swingSymbol.arc", "Aufschlagbogen", "swing", "choice", {
      ...options(["solid", "Voll"], ["dashed", "Gestrichelt"], ["none", "Aus"]),
      ...hinged,
    }),
    parameter("swingSymbol.pen", "Stift des Symbols", "swing", "pen", {
      optional: true,
      min: { value: 1, inclusive: true },
      max: { value: 255, inclusive: true },
      ...hinged,
    }),
    ...MOCK_REVEAL_PARAMETERS,
    parameter("layerRef", "Layer", "display", "cadAttribute", {
      attributeKind: "layer",
      options: MOCK_LAYERS,
    }),
    // The Door Type (#344).
    parameter("typeRef", "Typ", "structure", "cadAttribute", {
      attributeKind: "doorType",
      optional: true,
    }),
    parameter(MOCK_RENOVATION_STATUS, "Umbau-Status", "general", "choice", {
      options: MOCK_RENOVATION_STATUSES,
    }),
    parameter("description", "Beschreibung", "general", "text", { optional: true }),
  ];
})();

/**
 * The parameters of the Werkzeug-Voreinstellungen of the door: without the description and
 * the computed values.
 */
export const MOCK_DOOR_PRESET_PARAMETERS: ParameterDefinition[] = MOCK_DOOR_PARAMETERS.filter(
  ({ key, readOnly }) => key !== "description" && readOnly !== true,
);

/** The code of the hint „schmale Tür“, as the kernel gives it (#347). */
export const NARROW_DOOR = "narrowDoor";

/** The code of the error that the panels of a panelled leaf do not fit in it (#444). */
export const PANELS_DO_NOT_FIT = "panelsDoNotFit";

/** The code of the warning „Schiebetür läuft über das Wandende“ (#442). */
export const SLIDE_BEYOND_WALL = "slideBeyondWall";

/**
 * How far the leaf of a sliding door runs for a rough opening `width` wide and an `overlap`, like
 * the kernel (`sliding::travel`): the width and the overlap.
 */
export function slideTravel(width: number, overlap: number): number {
  return roundCoordinate(width + overlap);
}

/** The standard values of the Werkzeug-Voreinstellungen of the door, as in the core. */
export const MOCK_DOOR_PRESETS: MockDoorParameters = {
  width: 1,
  height: 2.1,
  installationGap: 0.01,
  // A new door measures its threshold from the top of the slab below it (#348).
  heightReference: "slabTop",
  heightAnchor: "bottom",
  // The straight reveal a new opening reads without one; the dialog needs a value (#446).
  interiorAngle: 0,
  exteriorAngle: 0,
  headAngle: 0,
  sillAngle: 0,
  rebateDepth: 0,
  thresholdHeight: 0,
  headHeight: null,
  hingeSide: "left",
  swingSide: "left",
  insetReference: "center",
  insetOffset: 0,
  doorKind: "single",
  slidingKind: "surface",
  slideTo: "left",
  overlap: 0.05,
  activeLeafShare: 0.5,
  "leaf.kind": "plain",
  "leaf.thickness": 0.04,
  "leaf.materialRef": null,
  "leaf.cutout.x": 0.2,
  "leaf.cutout.y": 1,
  "leaf.cutout.width": 0.4,
  "leaf.cutout.height": 0.8,
  "leaf.cutout.glazing": null,
  "leaf.panels.rows": 2,
  "leaf.panels.columns": 1,
  "leaf.panels.stileWidth": 0.12,
  "leaf.panels.depth": 0.01,
  undercut: 0.01,
  handle: true,
  "doorFrame.kind": "block",
  "doorFrame.width": 0.05,
  "doorFrame.depth": 0.1,
  "doorFrame.materialRef": null,
  "swingSymbol.angle": 90,
  "swingSymbol.arc": "solid",
  "swingSymbol.pen": null,
  layerRef: MOCK_LAYERS[0].value,
  typeRef: null,
  [MOCK_RENOVATION_STATUS]: "new",
};

/**
 * The widths of the leaves of a door with `values` between the jambs, like the core (#336): one,
 * or of a double door the active leaf with its share, then the standing leaf with the rest.
 */
function leafWidths(values: MockDoorParameters): number[] {
  const border = Number(values.installationGap ?? 0.01) + Number(values["doorFrame.width"] ?? 0.05);
  const between = roundCoordinate(Number(values.width) - 2 * border);
  if (doorKind(values) !== "double") {
    return [between];
  }
  const active = roundCoordinate(between * Number(values.activeLeafShare ?? 0.5));
  return [active, roundCoordinate(between - active)];
}

/**
 * The values of a door as the core reads them: those of `values` and the computed ones, the
 * clear size (the rough opening less the installation gap and the frame on either side and at
 * the head; of a double door the width of its active leaf, #336) and the direction of rotation
 * after DIN (DIN links where hinge side and swing side differ).
 */
export function doorValues(values: MockDoorParameters): MockDoorParameters {
  const border = Number(values.installationGap ?? 0.01) + Number(values["doorFrame.width"] ?? 0.05);
  return {
    ...values,
    heightReference: values.heightReference ?? "wallBase",
    heightAnchor: values.heightAnchor ?? "bottom",
    // The top edge as the core reads it: its value, else the bottom edge plus the height (#334).
    headHeight:
      values.headHeight ?? roundCoordinate(Number(values.thresholdHeight) + Number(values.height)),
    clearWidth: leafWidths(values)[0],
    clearHeight: roundCoordinate(Number(values.height) - border),
    handing: (values.hingeSide ?? "left") === (values.swingSide ?? "left") ? "dinRight" : "dinLeft",
  };
}

/**
 * `values` with `key` set to `value` as the core writes it into the record of a door: not a
 * computed value, nor one whose condition does not hold in `values` (#336).
 */
export function withDoorValue(
  values: MockDoorParameters,
  key: string,
  value: ParameterValue | null,
): MockDoorParameters {
  const parameter = MOCK_DOOR_PARAMETERS.find((candidate) => candidate.key === key);
  if (parameter?.readOnly) {
    return values;
  }
  const condition = parameter?.condition ?? null;
  if (condition !== null && condition.values.includes(values[condition.key] ?? null) === condition.negated) {
    return values;
  }
  return { ...values, [key]: value };
}

/**
 * `settings` in the order of the parameters of the door, those of no parameter at the end, as the
 * core writes them: a value after the one its condition reads (#336).
 */
export function inDoorFieldOrder<Setting extends { key: string }>(settings: readonly Setting[]): Setting[] {
  return inOrderOf(MOCK_DOOR_PARAMETERS, settings);
}

/** The bounds of `parameter` for a message, like `ParameterDefinition::bounds_text` of the core. */
function boundsText({ min, max }: ParameterDefinition): string {
  if (min !== null && max !== null && min.inclusive && max.inclusive) {
    return `from ${min.value} to ${max.value}`;
  }
  const lower =
    min === null
      ? []
      : [min.inclusive ? `of at least ${min.value}` : min.value === 0 ? "greater than zero" : `greater than ${min.value}`];
  const upper = max === null ? [] : [max.inclusive ? `of at most ${max.value}` : `less than ${max.value}`];
  return [...lower, ...upper].join(" and ");
}

/**
 * The kernel's Validation Errors of the door `opening` with the values `values`: each number of
 * a field with bounds outside them, but the rough opening, which has its own; then a glazed
 * cutout that does not lie inside each leaf, away from all its edges (#336).
 */
export function doorBoundErrors(
  opening: SceneOpening,
  values: MockDoorParameters,
): ProjectDiagnostic[] {
  const error = (message: string): ProjectDiagnostic => ({
    severity: "error",
    entityId: opening.entityId,
    recordPath: openingRecordPath(opening),
    message: `door opening ${opening.entityId} ${message}`,
  });
  const errors = MOCK_DOOR_PARAMETERS.flatMap((parameter) => {
    const { key, min, max } = parameter;
    const value = values[key];
    if (["width", "height"].includes(key) || (min === null && max === null) || typeof value !== "number") {
      return [];
    }
    const above = min === null || value > min.value || (min.inclusive && value === min.value);
    const below = max === null || value < max.value || (max.inclusive && value === max.value);
    return above && below ? [] : [error(`${key} must be ${boundsText(parameter)}`)];
  });
  const leafWidth = Math.min(...leafWidths(values));
  const border = Number(values.installationGap ?? 0.01) + Number(values["doorFrame.width"] ?? 0.05);
  const leafHeight = roundCoordinate(Number(values.height) - border - Number(values.undercut ?? 0));
  if (values["leaf.kind"] === PANELLED && !panelsFit(values, leafWidth, leafHeight)) {
    const thickness = Number(values["leaf.thickness"] ?? 0.04);
    errors.push({
      ...error(`leaf.panels do not fit in the leaf ${leafWidth} × ${leafHeight} × ${thickness}`),
      code: PANELS_DO_NOT_FIT,
    });
  }
  if (values["leaf.kind"] !== "glazedCutout") {
    return errors;
  }
  const [x, y, width, height] = ["x", "y", "width", "height"].map((key) =>
    Number(values[`leaf.cutout.${key}`] ?? 0),
  );
  if (width > 0 && height > 0 && !(x > 0 && y > 0 && x + width < leafWidth && y + height < leafHeight)) {
    errors.push(error(`leaf.cutout must lie inside the leaf ${leafWidth} × ${leafHeight}`));
  }
  return errors;
}

/**
 * Whether the panels of a panelled leaf with `values` fit in its leaf `leafWidth` × `leafHeight`
 * (of a double door the narrower one), like the core (#444): each panel wider and higher than 0
 * between the stiles, and twice their depth less than the thickness of the leaf. Rows or columns
 * below 1 are an error of their bounds, not this one.
 */
function panelsFit(values: MockDoorParameters, leafWidth: number, leafHeight: number): boolean {
  const [rows, columns, stile, depth] = ["rows", "columns", "stileWidth", "depth"].map((key) =>
    Number(values[`leaf.panels.${key}`] ?? 0),
  );
  if (rows < 1 || columns < 1) {
    return true;
  }
  const thickness = Number(values["leaf.thickness"] ?? 0.04);
  const panelWidth = roundCoordinate((leafWidth - (columns + 1) * stile) / columns);
  const panelHeight = roundCoordinate((leafHeight - (rows + 1) * stile) / rows);
  return panelWidth > 0 && panelHeight > 0 && 2 * depth < thickness;
}
