import type { ComponentEntry, ProjectStorey } from "../backend/BackendClient";
import { hostTree, type Hosted } from "./HostTree";

/** The title of the group at the top of the Bauteil-Liste that holds the selected components. */
export const SELECTION_GROUP_TITLE = "Auswahl";

/** The title of the group of the components that stand on no Storey of the project. */
export const NO_STOREY_GROUP_TITLE = "Ohne Geschoss";

/** A component of the list with the Subblocks it hosts, each with its own, in project order. */
export type ComponentRow = Hosted<ComponentEntry>;

/** A part of the list under one heading. */
export interface ComponentGroup {
  /** Identifies the group: `"selection"`, or the ID of the Storey, or `"no-storey"`. */
  readonly key: string;
  readonly title: string;
  readonly rows: readonly ComponentRow[];
}

/**
 * The Bauteil-Liste as the panel shows it: without a selection the components by Storey in
 * the order of `storeys`, each with its Subblocks at every depth ({@link hostTree}); with one,
 * the selected components with their Subblocks first in the group „Auswahl“, the others after
 * them by Storey. The Block on top gives the Storey of its whole chain, and moves up with it when
 * it or anything in it is selected. A Subblock whose host the list lacks counts as a component
 * of its own. Components on no Storey of the project come last; a Storey without components has
 * no group.
 */
export function groupComponents(
  entries: readonly ComponentEntry[],
  storeys: readonly ProjectStorey[],
  selected: ReadonlySet<string>,
): ComponentGroup[] {
  const rows = hostTree(
    entries,
    ({ id }) => id,
    ({ hostId }) => hostId,
  );
  const isSelected = ({ entry, subblocks }: ComponentRow): boolean =>
    selected.has(entry.id) || subblocks.some(isSelected);

  const groups: ComponentGroup[] = [];
  const top = rows.filter(isSelected);
  if (top.length > 0) {
    groups.push({ key: "selection", title: SELECTION_GROUP_TITLE, rows: top });
  }
  const others = rows.filter((row) => !isSelected(row));
  for (const storey of storeys) {
    const onStorey = others.filter((row) => row.entry.storeyId === storey.id);
    if (onStorey.length > 0) {
      groups.push({ key: storey.id, title: storey.name, rows: onStorey });
    }
  }
  const known = new Set(storeys.map((storey) => storey.id));
  const elsewhere = others.filter(
    (row) => row.entry.storeyId == null || !known.has(row.entry.storeyId),
  );
  if (elsewhere.length > 0) {
    groups.push({ key: "no-storey", title: NO_STOREY_GROUP_TITLE, rows: elsewhere });
  }
  return groups;
}

/** What a row shows for `entry`: its name, else its ID. */
export function componentLabel(entry: ComponentEntry): string {
  return entry.name == null || entry.name === "" ? entry.id : entry.name;
}
