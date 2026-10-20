import { createContext, useContext, type ReactNode } from "react";

import type { ProjectUnits } from "../backend/BackendClient";

/**
 * The units of the Project Settings while `project.json` names none: m, m², m³ with two
 * decimals, degrees with one. The core sends the project's in `ProjectState.units`.
 */
export const DEFAULT_UNITS: ProjectUnits = {
  length: "m",
  lengthDecimals: 2,
  area: "m2",
  areaDecimals: 2,
  volume: "m3",
  volumeDecimals: 2,
  angle: "deg",
  angleDecimals: 1,
};

/** How many of the length unit make a metre. */
const PER_METRE: Readonly<Record<ProjectUnits["length"], number>> = { m: 1, cm: 100, mm: 1000 };

/** The symbol of the length unit of `units`, e.g. „cm“. */
export function lengthSymbol(units: ProjectUnits): string {
  return units.length;
}

/**
 * `metres` in the length unit of `units`, with its decimals and without the symbol, e.g.
 * `"24.0"` for 0.24 in cm with one decimal; without −0.
 */
export function lengthText(metres: number, units: ProjectUnits): string {
  return fixed(metres * PER_METRE[units.length], units.lengthDecimals);
}

/** `degrees` with the decimals of the angle unit of `units`, without the symbol. */
export function angleText(degrees: number, units: ProjectUnits): string {
  return fixed(degrees, units.angleDecimals);
}

/**
 * `value` with `decimals` decimals, rounded half away from zero as written in decimal (0.365
 * gives „0.37“, which `toFixed` makes „0.36“), without −0.
 */
function fixed(value: number, decimals: number): string {
  const shifted = Number(`${Math.abs(value)}e${decimals}`);
  const rounded = Number.isFinite(shifted)
    ? Math.sign(value) * Number(`${Math.round(shifted)}e-${decimals}`)
    : value;
  return (rounded + 0).toFixed(decimals);
}

/**
 * The length typed as `text` in the length unit of `units`, in metres (to 1e-9 m); `null`
 * if it is no number. A number is written with a point or, as in German, with a comma.
 */
export function parseLength(text: string, units: ProjectUnits): number | null {
  const number = parseNumber(text);
  return number === null ? null : Math.round((number / PER_METRE[units.length]) * 1e9) / 1e9 + 0;
}

/** The number typed as `text`, with a point or a comma; `null` if it is none. */
export function parseNumber(text: string): number | null {
  const trimmed = text.trim();
  if (trimmed === "") {
    return null;
  }
  const number = Number(trimmed.replace(",", "."));
  return Number.isFinite(number) ? number : null;
}

const UnitsContext = createContext<ProjectUnits>(DEFAULT_UNITS);

/**
 * Gives the components inside the units of the open project, in which dialogs and the
 * status bar show and take lengths and angles; outside one they are {@link DEFAULT_UNITS}.
 */
export function UnitsProvider({ units, children }: { units: ProjectUnits; children: ReactNode }) {
  return <UnitsContext.Provider value={units}>{children}</UnitsContext.Provider>;
}

/** The units of the open project. */
export function useUnits(): ProjectUnits {
  return useContext(UnitsContext);
}
