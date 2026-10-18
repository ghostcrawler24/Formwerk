import type { ProjectStorey, StoreyEntry } from "../backend/BackendClient";

/** Storey height of a new Storey without a neighbour on the side it is inserted at, in m. */
const STOREY_HEIGHT = 3;

/** Name of a new Storey. */
export const NEW_STOREY_NAME = "Neues Geschoss";

/**
 * A row of the popup „Geschosse“: a Storey of the project, with its ID, or a new one
 * (`id: null`), with the name and elevation it gets with OK.
 */
export interface StoreyRow {
  /** Identifies the row while the popup is open, also a new one without ID. */
  readonly key: string;
  /** ID of an existing Storey; `null` for a new one. */
  readonly id: string | null;
  readonly name: string;
  /**
   * The elevation in metres as its field shows it, e.g. `"3.000"`; while it is typed it
   * may be no number. See {@link elevationOf}.
   */
  readonly elevationText: string;
}

/**
 * The list of the popup „Geschosse“: what OK hands to the backend, from the bottom to the
 * top, and which row is marked. Every change gives a new list; the Storeys of the project
 * change only with OK.
 */
export interface StoreyList {
  /** From the lowest Storey to the highest, as in `ProjectState.storeys`. */
  readonly rows: readonly StoreyRow[];
  /** Key of the marked row. */
  readonly marked: string;
  /** How many new rows were inserted, for their keys. */
  readonly inserted: number;
}

/** The list of `storeys` (in ascending order) as the popup opens: the top row is marked. */
export function storeyList(storeys: readonly ProjectStorey[]): StoreyList {
  const rows = storeys.map(
    (storey): StoreyRow => ({
      key: `storey:${storey.id}`,
      id: storey.id,
      name: storey.name,
      elevationText: formatElevation(storey.elevation),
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

/** `list` with `text` typed into the field „Höhenlage“ of the row `key`, number or not. */
export function typeElevation(list: StoreyList, key: string, text: string): StoreyList {
  return updateRow(list, key, (row) => ({ ...row, elevationText: text }));
}

/**
 * `list` with the field „Höhenlage“ of the row `key` showing its elevation with three
 * decimals, as it goes to the core, e.g. `"3.246"` for `"3.2456"`; left as it is if it is
 * no number. For when the user leaves the field.
 */
export function settleElevation(list: StoreyList, key: string): StoreyList {
  return updateRow(list, key, (row) => {
    const elevation = elevationOf(row);
    return elevation === null ? row : { ...row, elevationText: formatElevation(elevation) };
  });
}

/**
 * The elevation of `row` in metres, rounded to millimetres; `null` if its field holds no
 * number. A number is written with a point, e.g. `3`, `-3.5` or `.25`.
 */
export function elevationOf(row: StoreyRow): number | null {
  const text = row.elevationText.trim();
  return /^[+-]?(\d+(\.\d*)?|\.\d+)$/.test(text) ? roundToMillimetres(Number(text)) : null;
}

/**
 * „Darüber einfügen“, as in ArchiCAD: a new row „Neues Geschoss“ directly above the marked
 * one, at its elevation plus h. h is the distance to the Storey above, or 3.00 m without
 * one; every Storey above moves up by h. The new row is marked. While an elevation is no
 * number, the list stays as it is.
 */
export function insertAbove(list: StoreyList): StoreyList {
  return insert(list, "above");
}

/** „Darunter einfügen“: like {@link insertAbove}, downwards. */
export function insertBelow(list: StoreyList): StoreyList {
  return insert(list, "below");
}

function insert(list: StoreyList, side: "above" | "below"): StoreyList {
  const index = list.rows.findIndex((row) => row.key === list.marked);
  // It computes with the elevations, so it waits until each one is a number.
  const elevations = storeyEntries(list)?.map((entry) => entry.elevation);
  if (index === -1 || elevations === undefined) {
    return list;
  }
  const neighbour = elevations[side === "above" ? index + 1 : index - 1];
  const height =
    neighbour === undefined ? STOREY_HEIGHT : Math.abs(neighbour - elevations[index]);
  const offset = side === "above" ? height : -height;
  const inserted = list.inserted + 1;
  const row: StoreyRow = {
    key: `new:${inserted}`,
    id: null,
    name: NEW_STOREY_NAME,
    elevationText: formatElevation(elevations[index] + offset),
  };
  const moved = list.rows.map(
    (other, at): StoreyRow => ({
      ...other,
      elevationText: formatElevation(elevations[at] + offset),
    }),
  );
  const rows =
    side === "above"
      ? [...list.rows.slice(0, index + 1), row, ...moved.slice(index + 1)]
      : [...moved.slice(0, index), row, ...list.rows.slice(index)];
  return { rows, marked: row.key, inserted };
}

/**
 * „Löschen“: `list` without the marked row; the row below it is marked, or the one above if
 * it was the lowest. The last row stays (see {@link canDelete}).
 */
export function deleteRow(list: StoreyList): StoreyList {
  const index = list.rows.findIndex((row) => row.key === list.marked);
  if (index === -1 || !canDelete(list)) {
    return list;
  }
  const rows = list.rows.filter((_, at) => at !== index);
  return { ...list, rows, marked: rows[Math.max(index - 1, 0)].key };
}

/** Whether „Löschen“ removes a row: not the last one, a project always has a Storey. */
export function canDelete(list: StoreyList): boolean {
  return list.rows.length > 1;
}

/**
 * The entries of `list` for `changeStoreys`, from the bottom to the top, with the
 * elevations rounded to millimetres; `null` while an elevation is no number.
 */
export function storeyEntries(list: StoreyList): StoreyEntry[] | null {
  const entries: StoreyEntry[] = [];
  for (const row of list.rows) {
    const elevation = elevationOf(row);
    if (elevation === null) {
      return null;
    }
    entries.push({ id: row.id, name: row.name, elevation });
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
        entry.elevation !== storey.elevation
      );
    })
  );
}

/** `list` with `update` applied to the row `key`. */
function updateRow(
  list: StoreyList,
  key: string,
  update: (row: StoreyRow) => StoreyRow,
): StoreyList {
  return { ...list, rows: list.rows.map((row) => (row.key === key ? update(row) : row)) };
}

/** `metres` as the field „Höhenlage“ shows it, rounded to millimetres with three decimals. */
function formatElevation(metres: number): string {
  return roundToMillimetres(metres).toFixed(3);
}

/** `metres` rounded to millimetres, without −0. */
function roundToMillimetres(metres: number): number {
  return Math.round(metres * 1000) / 1000 + 0;
}
