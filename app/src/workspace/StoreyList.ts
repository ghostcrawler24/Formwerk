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
  /** In metres, rounded to millimetres. */
  readonly elevation: number;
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
      elevation: storey.elevation,
    }),
  );
  return { rows, marked: rows.at(-1)?.key ?? "", inserted: 0 };
}

/** `list` with the row `key` marked. */
export function markRow(list: StoreyList, key: string): StoreyList {
  return list.rows.some((row) => row.key === key) ? { ...list, marked: key } : list;
}

/**
 * „Darüber einfügen“, as in ArchiCAD: a new row „Neues Geschoss“ directly above the marked
 * one, at its elevation plus h. h is the distance to the Storey above, or 3.00 m without
 * one; every Storey above moves up by h. The new row is marked.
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
  if (index === -1) {
    return list;
  }
  const marked = list.rows[index];
  const neighbour = list.rows[side === "above" ? index + 1 : index - 1];
  const height =
    neighbour === undefined ? STOREY_HEIGHT : Math.abs(neighbour.elevation - marked.elevation);
  const offset = side === "above" ? height : -height;
  const inserted = list.inserted + 1;
  const row: StoreyRow = {
    key: `new:${inserted}`,
    id: null,
    name: NEW_STOREY_NAME,
    elevation: roundToMillimetres(marked.elevation + offset),
  };
  const moved = (other: StoreyRow): StoreyRow => ({
    ...other,
    elevation: roundToMillimetres(other.elevation + offset),
  });
  const rows =
    side === "above"
      ? [...list.rows.slice(0, index + 1), row, ...list.rows.slice(index + 1).map(moved)]
      : [...list.rows.slice(0, index).map(moved), row, ...list.rows.slice(index)];
  return { rows, marked: row.key, inserted };
}

/** The entries of `list` for `changeStoreys`, from the bottom to the top. */
export function storeyEntries(list: StoreyList): StoreyEntry[] {
  return list.rows.map((row) => ({ id: row.id, name: row.name, elevation: row.elevation }));
}

/** Whether OK with `list` would change the Storeys `storeys` of the project. */
export function changesStoreys(list: StoreyList, storeys: readonly ProjectStorey[]): boolean {
  return (
    list.rows.length !== storeys.length ||
    list.rows.some((row, index) => {
      const storey = storeys[index];
      return (
        row.id !== storey.id || row.name !== storey.name || row.elevation !== storey.elevation
      );
    })
  );
}

/** `metres` rounded to millimetres, without −0. */
function roundToMillimetres(metres: number): number {
  return Math.round(metres * 1000) / 1000 + 0;
}
