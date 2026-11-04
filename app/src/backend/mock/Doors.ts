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
import { openingRecordPath, type MockWindowParameters } from "./Openings";
import { MOCK_RENOVATION_STATUS, MOCK_RENOVATION_STATUSES } from "./RenovationStatus";
import { MOCK_REVEAL_PARAMETERS } from "./Reveal";

/** The parameter values of a door in the mock, by key of {@link MOCK_DOOR_PARAMETERS}. */
export type MockDoorParameters = MockWindowParameters;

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
  const material = (key: string, label: string, group: ParameterDefinition["group"]) =>
    parameter(key, label, group, "cadAttribute", {
      attributeKind: "buildingMaterial",
      options: MOCK_MATERIALS,
      optional: true,
    });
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
    parameter("hingeSide", "Bandseite", "swing", "choice", { options: sides }),
    parameter("swingSide", "Aufschlagseite", "swing", "choice", { options: sides }),
    parameter("handing", "Drehrichtung", "swing", "choice", {
      options: [
        { value: "dinLeft", label: "DIN links" },
        { value: "dinRight", label: "DIN rechts" },
      ],
      readOnly: true,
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
    parameter("leaf.thickness", "Blattdicke", "leaf", "length", greaterThanZero),
    material("leaf.materialRef", "Baustoff Türblatt", "leaf"),
    parameter("doorFrame.width", "Ansichtsbreite", "doorFrame", "length", greaterThanZero),
    parameter("doorFrame.depth", "Zargentiefe", "doorFrame", "length", greaterThanZero),
    material("doorFrame.materialRef", "Baustoff Zarge", "doorFrame"),
    ...MOCK_REVEAL_PARAMETERS,
    parameter("layerRef", "Layer", "display", "cadAttribute", {
      attributeKind: "layer",
      options: MOCK_LAYERS,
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

/** The standard values of the Werkzeug-Voreinstellungen of the door, as in the core. */
export const MOCK_DOOR_PRESETS: MockDoorParameters = {
  width: 1,
  height: 2.1,
  installationGap: 0.01,
  heightReference: null,
  heightAnchor: null,
  thresholdHeight: 0,
  headHeight: null,
  hingeSide: "left",
  swingSide: "left",
  insetReference: "center",
  insetOffset: 0,
  "leaf.thickness": 0.04,
  "leaf.materialRef": null,
  "doorFrame.width": 0.05,
  "doorFrame.depth": 0.1,
  "doorFrame.materialRef": null,
  layerRef: MOCK_LAYERS[0].value,
  [MOCK_RENOVATION_STATUS]: "new",
};

/**
 * The values of a door as the core reads them: those of `values` and the computed ones, the
 * clear size (the rough opening less the installation gap and the frame on either side and at
 * the head) and the direction of rotation after DIN (DIN links where hinge side and swing side
 * differ).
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
    clearWidth: roundCoordinate(Number(values.width) - 2 * border),
    clearHeight: roundCoordinate(Number(values.height) - border),
    handing: (values.hingeSide ?? "left") === (values.swingSide ?? "left") ? "dinRight" : "dinLeft",
  };
}

/** `values` with `key` set to `value` as the core writes it into the record of a door. */
export function withDoorValue(
  values: MockDoorParameters,
  key: string,
  value: ParameterValue | null,
): MockDoorParameters {
  if (MOCK_DOOR_PARAMETERS.some((parameter) => parameter.key === key && parameter.readOnly)) {
    return values;
  }
  return { ...values, [key]: value };
}

/**
 * The kernel's Validation Errors of the door `opening` with the values `values`: each number of
 * a field with bounds outside them, but the rough opening, which has its own.
 */
export function doorBoundErrors(
  opening: SceneOpening,
  values: MockDoorParameters,
): ProjectDiagnostic[] {
  const slabTop: ProjectDiagnostic[] =
    values.heightReference === "slabTop"
      ? [
          {
            severity: "error",
            entityId: opening.entityId,
            recordPath: openingRecordPath(opening),
            message: `door opening ${opening.entityId} heightReference slabTop is not available yet`,
          },
        ]
      : [];
  return slabTop.concat(MOCK_DOOR_PARAMETERS.flatMap(({ key, min }) => {
    const value = values[key];
    if (["width", "height"].includes(key) || min === null || typeof value !== "number") {
      return [];
    }
    const fits = value > min.value || (min.inclusive && value === min.value);
    const bounds =
      min.inclusive ? `of at least ${min.value}` : min.value === 0 ? "greater than zero" : `greater than ${min.value}`;
    return fits
      ? []
      : [
          {
            severity: "error",
            entityId: opening.entityId,
            recordPath: openingRecordPath(opening),
            message: `door opening ${opening.entityId} ${key} must be ${bounds}`,
          },
        ];
  }));
}
