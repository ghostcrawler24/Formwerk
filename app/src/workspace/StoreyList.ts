import type { ProjectStorey, ProjectUnits, StoreyEntry } from "../backend/BackendClient";
import { roundToMillimetres } from "./Millimetres";
import { DEFAULT_UNITS, lengthText, parseLength } from "./Units";

/** Storey height of a new Storey below the lowest one, which has no Storey below, in m. */
const STOREY_HEIGHT = 3;

/** Name of a new Storey. */
export const NEW_STOREY_NAME = "Neues Geschoss";

/**
 * A row of the popup „Geschosse“: a Storey of the project, with its ID, or a new one
 * (`id: null`), with the name, elevation and Storey height it gets with OK.
 */
export interface StoreyRow {
  /** Identifies the row while the popup is open, also a new one without ID. */
  readonly key: string;
  /** ID of an existing Storey; `null` for a new one. */
  readonly id: string | null;
  readonly name: string;
  /**
   * The elevation as its field shows it, in the length unit of `units`, e.g. `"3.00"` in m;
   * while it is typed it may be no number. See {@link elevationOf}.
   */
  readonly elevationText: string;
  /**
   * The Storey height as its field shows it, like the elevation; while it is typed it may be
   * no number. See {@link heightOf}.
   */
  readonly heightText: string;
  /** The units of the project, in which the fields show and take lengths. */
  readonly units: ProjectUnits;
}

/**
 * The list of the popup „Geschosse“: what OK hands to the backend, from the bottom to the
 * top, and which row is marked. Every change gives a new list; the Storeys of the project
 * change only with OK.
 *
 * As in ArchiCAD, the height of a Storey is the distance to the next one above, free only
 * for the top one; every change below keeps it so.
 */
export interface StoreyList {
  /** From the lowest Storey to the highest, as in `ProjectState.storeys`. */
  readonly rows: readonly StoreyRow[];
  /** Key of the marked row. */
  readonly marked: string;
  /** How many new rows were inserted, for their keys. */
  readonly inserted: number;
}

/**
 * The list of `storeys` (in ascending order) as the popup opens, with lengths in `units`:
 * the top row is marked.
 */
export function storeyList(
  storeys: readonly ProjectStorey[],
  units: ProjectUnits = DEFAULT_UNITS,
): StoreyList {
  const rows = storeys.map(
    (storey): StoreyRow => ({
      key: `storey:${storey.id}`,
      id: storey.id,
      name: storey.name,
      elevationText: formatMetres(storey.elevation, units),
      heightText: formatMetres(storey.height, units),
      units,
    }),
  );
  return { rows, marked: rows.at(-1)?.key ?? "", inserted: 0 };
}

/** `list` with the row `key` marked. */
export function markRow(list: StoreyList, key: string): StoreyList {
  return list.rows.some((row) => row.key === key) ? { ...list, marked: key } : list;
}

/** `list` with the row `key` named `name`, as typed; the core checks it with OK. */
export function renameRow(list: StoreyList, key: string, name: string): StoreyList {
  return updateRow(list, key, (row) => ({ ...row, name }));
}

/**
 * `list` with `text` typed into the field „Höhenlage“ of the row `key`, number or not. Is it
 * a number, the Storey below gets the distance to it as its height, and the Storeys above
 * move with it, keeping their heights.
 */
export function typeElevation(list: StoreyList, key: string, text: string): StoreyList {
  const typed = updateRow(list, key, (row) => ({ ...row, elevationText: text }));
  const index = typed.rows.findIndex((row) => row.key === key);
  const elevation = index === -1 ? null : elevationOf(typed.rows[index]);
  if (elevation === null) {
    return typed;
  }
  const rows = [...typed.rows];
  const below = rows[index - 1];
  const belowElevation = below === undefined ? null : elevationOf(below);
  if (belowElevation !== null) {
    rows[index - 1] = {
      ...below,
      heightText: formatMetres(elevation - belowElevation, below.units),
    };
  }
  return { ...typed, rows: stackAbove(rows, index) };
}

/**
 * `list` with the field „Höhenlage“ of the row `key` showing its elevation with the decimals
 * of the length unit, e.g. `"3.25"` for `"3.2456"` in m (to the core it goes rounded to
 * millimetres, 3.246); left as it is if it is no number. For when the user leaves the field.
 */
export function settleElevation(list: StoreyList, key: string): StoreyList {
  return updateRow(list, key, (row) => {
    const elevation = elevationOf(row);
    return elevation === null ? row : { ...row, elevationText: formatMetres(elevation, row.units) };
  });
}

/**
 * `list` with `text` typed into the field „Geschosshöhe“ of the row `key`, number or not. Is
 * it a height (see {@link heightOf}), every Storey above moves by the difference.
 */
export function typeHeight(list: StoreyList, key: string, text: string): StoreyList {
  const typed = updateRow(list, key, (row) => ({ ...row, heightText: text }));
  const index = typed.rows.findIndex((row) => row.key === key);
  if (index === -1 || heightOf(typed.rows[index]) === null) {
    return typed;
  }
  return { ...typed, rows: stackAbove(typed.rows, index) };
}

/** Like {@link settleElevation}, for the field „Geschosshöhe“. */
export function settleHeight(list: StoreyList, key: string): StoreyList {
  return updateRow(list, key, (row) => {
    const height = heightOf(row);
    return height === null ? row : { ...row, heightText: formatMetres(height, row.units) };
  });
}

/**
 * The elevation of `row` in metres, rounded to millimetres; `null` if its field holds no
 * number. A number is written with a point or, as in German, with a comma, e.g. `3`,
 * `-3.5`, `3,25` or `.25`.
 */
export function elevationOf(row: StoreyRow): number | null {
  return metresOf(row.elevationText, row.units);
}

/**
 * The Storey height of `row` in metres, rounded to millimetres; `null` if its field holds
 * no number (written like an elevation) or one that is not greater than 0.
 */
export function heightOf(row: StoreyRow): number | null {
  const height = metresOf(row.heightText, row.units);
  return height !== null && height > 0 ? height : null;
}

/**
 * „Darüber einfügen“, as in ArchiCAD: a new row „Neues Geschoss“ directly above the marked
 * one, at its elevation plus its height h, and with the height h; every Storey above moves
 * up by h. The new row is marked. While an elevation or a height is no number, the list
 * stays as it is.
 */
export function insertAbove(list: StoreyList): StoreyList {
  const index = list.rows.findIndex((row) => row.key === list.marked);
  const entries = storeyEntries(list);
  if (index === -1 || entries === null) {
    return list;
  }
  const { elevation, height } = entries[index];
  const row = newRow(list, elevation + height, height);
  const rows = [...list.rows.slice(0, index + 1), row, ...list.rows.slice(index + 1)];
  return { rows: stackAbove(rows, index + 1), marked: row.key, inserted: list.inserted + 1 };
}

/**
 * „Darunter einfügen“, the other way round: a new row directly below the marked one with the
 * height h of the Storey below, or 3.00 m without one, at the marked one's elevation minus
 * h; every Storey below moves down by h.
 */
export function insertBelow(list: StoreyList): StoreyList {
  const index = list.rows.findIndex((row) => row.key === list.marked);
  const entries = storeyEntries(list);
  if (index === -1 || entries === null) {
    return list;
  }
  const height = entries[index - 1]?.height ?? STOREY_HEIGHT;
  const row = newRow(list, entries[index].elevation - height, height);
  const moved = list.rows.slice(0, index).map(
    (other, at): StoreyRow => ({
      ...other,
      elevationText: formatMetres(entries[at].elevation - height, other.units),
    }),
  );
  const rows = [...moved, row, ...list.rows.slice(index)];
  return { rows, marked: row.key, inserted: list.inserted + 1 };
}

/**
 * „Löschen“: `list` without the marked row; the row below it is marked, or the one above if
 * it was the lowest. The Storeys stay where they are, the one below gets the distance to the
 * one above as its height. The last row stays (see {@link canDelete}).
 */
export function deleteRow(list: StoreyList): StoreyList {
  const index = list.rows.findIndex((row) => row.key === list.marked);
  if (index === -1 || !canDelete(list)) {
    return list;
  }
  const rows = list.rows.filter((_, at) => at !== index);
  const below = rows[index - 1];
  const above = rows[index];
  if (below !== undefined && above !== undefined) {
    const belowElevation = elevationOf(below);
    const aboveElevation = elevationOf(above);
    if (belowElevation !== null && aboveElevation !== null) {
      rows[index - 1] = {
        ...below,
        heightText: formatMetres(aboveElevation - belowElevation, below.units),
      };
    }
  }
  return { ...list, rows, marked: rows[Math.max(index - 1, 0)].key };
}

/** Whether „Löschen“ removes a row: not the last one, a project always has a Storey. */
export function canDelete(list: StoreyList): boolean {
  return list.rows.length > 1;
}

/**
 * The entries of `list` for `changeStoreys`, from the bottom to the top, with elevations and
 * heights rounded to millimetres; `null` while an elevation or a height is no number.
 */
export function storeyEntries(list: StoreyList): StoreyEntry[] | null {
  const entries: StoreyEntry[] = [];
  for (const row of list.rows) {
    const elevation = elevationOf(row);
    const height = heightOf(row);
    if (elevation === null || height === null) {
      return null;
    }
    entries.push({ id: row.id, name: row.name, elevation, height });
  }
  return entries;
}

/** Whether OK with `entries` would change the Storeys `storeys` of the project. */
export function changesStoreys(
  entries: readonly StoreyEntry[],
  storeys: readonly ProjectStorey[],
): boolean {
  return (
    entries.length !== storeys.length ||
    entries.some((entry, index) => {
      const storey = storeys[index];
      return (
        entry.id !== storey.id ||
        entry.name !== storey.name ||
        entry.elevation !== storey.elevation ||
        entry.height !== storey.height
      );
    })
  );
}

/** A new row „Neues Geschoss“ of `list` at `elevation` with the height `height`. */
function newRow(list: StoreyList, elevation: number, height: number): StoreyRow {
  const units = list.rows[0]?.units ?? DEFAULT_UNITS;
  return {
    key: `new:${list.inserted + 1}`,
    id: null,
    name: NEW_STOREY_NAME,
    elevationText: formatMetres(elevation, units),
    heightText: formatMetres(height, units),
    units,
  };
}

/**
 * `rows` with each row above the one at `index` on top of the row below it: at its
 * elevation plus its height, rounded to millimetres. Left as they are while one of these
 * is no number.
 */
function stackAbove(rows: readonly StoreyRow[], index: number): StoreyRow[] {
  let elevation = elevationOf(rows[index]);
  const stacked = [...rows];
  for (let at = index + 1; at < rows.length; at += 1) {
    const height = heightOf(rows[at - 1]);
    if (elevation === null || height === null) {
      return [...rows];
    }
    elevation = roundToMillimetres(elevation + height);
    stacked[at] = { ...rows[at], elevationText: formatMetres(elevation, rows[at].units) };
  }
  return stacked;
}

/** `list` with `update` applied to the row `key`. */
function updateRow(
  list: StoreyList,
  key: string,
  update: (row: StoreyRow) => StoreyRow,
): StoreyList {
  return { ...list, rows: list.rows.map((row) => (row.key === key ? update(row) : row)) };
}

/**
 * The metres in `text`, typed in the length unit of `units`, rounded to millimetres; `null`
 * if it is no number.
 */
function metresOf(text: string, units: ProjectUnits): number | null {
  const trimmed = text.trim();
  const metres = /^[+-]?(\d+([.,]\d*)?|[.,]\d+)$/.test(trimmed)
    ? parseLength(trimmed, units)
    : null;
  return metres === null ? null : roundToMillimetres(metres);
}

/**
 * `metres` as a field of the popup shows it: rounded to millimetres, in the length unit of
 * `units` with its decimals.
 */
function formatMetres(metres: number, units: ProjectUnits): string {
  return lengthText(roundToMillimetres(metres), units);
}
