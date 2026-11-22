/*
 * The Project Settings of the mock's projects: their parameter list as the kernel describes
 * it, the units of a project that names none, and the project info the project state does
 * not hold.
 */

import type {
  ParameterDefinition,
  ParameterValue,
  ProjectState,
  ProjectUnits,
} from "../BackendClient";

/**
 * The Project Settings the project state does not hold (name and units it does), by key of
 * {@link MOCK_PROJECT_SETTINGS_PARAMETERS}.
 */
export type MockProjectInfo = Readonly<Record<string, ParameterValue | null>>;

/** The least slope of a flat roof in per cent of a project that names none, as in the core (#314). */
export const MOCK_MINIMUM_SLOPE = 1.5;

/** The least clear width of a door in metres of a project that names none, as in the core (#347). */
export const MOCK_MINIMUM_DOOR_CLEAR_WIDTH = 0.8;

/** The clearance of a wall pocket on either side of its leaf in metres of a project that names none, as in the core (#443). */
export const MOCK_POCKET_CLEARANCE = 0.01;

/**
 * The project info of a project the mock was given: no address, no client, ±0.00 at 0 m, the
 * standard minimum slope of a flat roof.
 */
export const NO_PROJECT_INFO: MockProjectInfo = {
  "projectInfo.address": null,
  "projectInfo.client": null,
  referenceElevation: 0,
  minimumSlope: MOCK_MINIMUM_SLOPE,
  minimumDoorClearWidth: MOCK_MINIMUM_DOOR_CLEAR_WIDTH,
  pocketClearance: MOCK_POCKET_CLEARANCE,
};

/** The parameter list of the Project Settings, as the kernel describes it. */
export const MOCK_PROJECT_SETTINGS_PARAMETERS: ParameterDefinition[] = (() => {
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
    parameter("minimumSlope", "Mindestgefälle Flachdach (%)", "slope", "number", {
      min: { value: 0, inclusive: true },
    }),
    parameter("minimumDoorClearWidth", "Mindestbreite Tür, lichtes Maß", "general", "length", {
      min: { value: 0, inclusive: true },
    }),
    parameter("pocketClearance", "Spiel Wandtasche je Seite", "general", "length", {
      min: { value: 0, inclusive: true },
    }),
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

/** The value of each Project Setting of `project` with the project info `info`, by key. */
export function projectSettingValues(
  project: ProjectState,
  info: MockProjectInfo,
): Record<string, ParameterValue | null> {
  const values: Record<string, ParameterValue | null> = { ...info, name: project.name };
  for (const [key, value] of Object.entries(project.units)) {
    values[`units.${key}`] = value;
  }
  return values;
}
