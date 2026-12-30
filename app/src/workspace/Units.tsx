import { createContext, useContext, useState, type ReactNode } from "react";

import type { ProjectUnits } from "../backend/BackendClient";
import { roundCoordinate } from "../plan/WallPlan";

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

/**
 * `metres` in the length unit of `units` with its decimals and its symbol, e.g. „3.50 m“
 * (see {@link lengthText}).
 */
export function lengthWithSymbol(metres: number, units: ProjectUnits): string {
  return `${lengthText(metres, units)} ${lengthSymbol(units)}`;
}

/** The symbol of the area unit of `units`, e.g. „m²“. */
export function areaSymbol(units: ProjectUnits): string {
  return { m2: "m²" }[units.area];
}

/** `squareMetres` with the decimals of the area unit of `units`, without the symbol. */
export function areaText(squareMetres: number, units: ProjectUnits): string {
  return fixed(squareMetres, units.areaDecimals);
}

/** `degrees` with the decimals of the angle unit of `units`, without the symbol. */
export function angleText(degrees: number, units: ProjectUnits): string {
  return fixed(degrees, units.angleDecimals);
}

/**
 * The direction (`dx`, `dy`) in degrees, counter-clockwise from +x in [0°, 360°); 0° for no
 * direction.
 */
export function directionDegrees(dx: number, dy: number): number {
  return dx === 0 && dy === 0 ? 0 : ((((Math.atan2(dy, dx) * 180) / Math.PI) % 360) + 360) % 360;
}

/**
 * The direction `degrees`, in [0°, 360°), with the decimals of the angle unit of `units`,
 * without the symbol; one just below 360° that is written as 360 is written as 0, the start
 * of the circle.
 */
export function directionText(degrees: number, units: ProjectUnits): string {
  const written = angleText(degrees, units);
  return Number(written) >= 360 ? angleText(0, units) : written;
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
 * if it is no number. A number is written with a point or, as in German, with a comma, and
 * may be a sum in that unit, e.g. „2400 + 100“ in mm (see {@link parseNumber}).
 */
export function parseLength(text: string, units: ProjectUnits): number | null {
  const number = parseNumber(text);
  return number === null ? null : roundCoordinate(number / PER_METRE[units.length]);
}

/**
 * The number typed as `text`, which may be a simple sum: numbers with a point or a comma,
 * `+ - * /` (also `− × ÷`), brackets and signs, with point before line, e.g.
 * „(5 − 0,24) / 2“; `null` if it is none (text, an incomplete sum, a division by 0).
 */
export function parseNumber(text: string): number | null {
  const tokens = tokensOf(text);
  if (tokens === null || tokens.length === 0) {
    return null;
  }
  const reader = { tokens, at: 0 };
  const number = sum(reader);
  if (number === null || reader.at !== tokens.length || !Number.isFinite(number)) {
    return null;
  }
  // A sum to 1e-9, so that „0,1 + 0,2“ gives 0.3; a single number stays as typed.
  return tokens.length === 1 ? number : Math.round(number * 1e9) / 1e9 + 0;
}

/** A piece of a typed sum: a number or one of `+ - * / ( )`. */
type Token = number | "+" | "-" | "*" | "/" | "(" | ")";

/** The tokens being read and where reading stands. */
interface Reader {
  tokens: readonly Token[];
  at: number;
}

/** The operators as typed, with the signs of a German keyboard. */
const OPERATORS: Readonly<Record<string, Token>> = {
  "+": "+",
  "-": "-",
  "−": "-",
  "*": "*",
  "×": "*",
  "/": "/",
  "÷": "/",
  "(": "(",
  ")": ")",
};

/** `text` cut into tokens; `null` if it holds anything else, e.g. a letter. */
function tokensOf(text: string): Token[] | null {
  const tokens: Token[] = [];
  const number = /^(\d+([.,]\d*)?|[.,]\d+)/;
  let rest = text.trim();
  while (rest !== "") {
    const digits = number.exec(rest);
    if (digits !== null) {
      tokens.push(Number(digits[0].replace(",", ".")));
      rest = rest.slice(digits[0].length);
    } else if (rest[0] in OPERATORS) {
      tokens.push(OPERATORS[rest[0]]);
      rest = rest.slice(1);
    } else {
      return null;
    }
    rest = rest.trimStart();
  }
  return tokens;
}

/** Terms joined by `+` and `-`, from left to right. */
function sum(reader: Reader): number | null {
  let value = product(reader);
  while (value !== null && (next(reader) === "+" || next(reader) === "-")) {
    const operator = reader.tokens[reader.at++];
    const term = product(reader);
    value = term === null ? null : operator === "+" ? value + term : value - term;
  }
  return value;
}

/** Factors joined by `*` and `/`, from left to right; a division by 0 gives `null`. */
function product(reader: Reader): number | null {
  let value = factor(reader);
  while (value !== null && (next(reader) === "*" || next(reader) === "/")) {
    const operator = reader.tokens[reader.at++];
    const divisor = factor(reader);
    if (divisor === null || (operator === "/" && divisor === 0)) {
      return null;
    }
    value = operator === "*" ? value * divisor : value / divisor;
  }
  return value;
}

/** A number, a signed factor or a sum in brackets. */
function factor(reader: Reader): number | null {
  const token = reader.tokens[reader.at++];
  if (typeof token === "number") {
    return token;
  }
  if (token === "+" || token === "-") {
    const value = factor(reader);
    return value === null ? null : token === "-" ? -value : value;
  }
  if (token === "(") {
    const value = sum(reader);
    return value !== null && reader.tokens[reader.at++] === ")" ? value : null;
  }
  return null;
}

/** The token reading stands at, `undefined` at the end. */
function next(reader: Reader): Token | undefined {
  return reader.tokens[reader.at];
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

/**
 * Gives the components inside the units of the open project as they were when it was mounted: a
 * dialog holds what is typed as text in them until OK, so another state of the project meanwhile
 * must neither read its fields anew nor give their numbers another unit.
 */
export function HeldUnits({ children }: { children: ReactNode }) {
  const [units] = useState(useUnits());
  return <UnitsProvider units={units}>{children}</UnitsProvider>;
}
