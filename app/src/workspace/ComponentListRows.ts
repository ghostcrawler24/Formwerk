import type { ComponentEntry } from "../backend/BackendClient";
import type { ComponentGroup, ComponentRow } from "./ComponentOrder";

/*
 * The Bauteil-Liste as the flat lines it scrolls through (#626): only some are in the DOM,
 * nested again under their hosts.
 */

/** A line of the list: the heading of a group, or a component. */
export type ListRow =
  | { readonly kind: "heading"; readonly key: string; readonly group: ComponentGroup }
  | ComponentLine;

/**
 * A component with the index of the heading of its group and of its direct host (`null` for
 * one without), how many hosts it lies under, and its position in the `count` of its list.
 */
export interface ComponentLine {
  readonly kind: "component";
  readonly key: string;
  readonly entry: ComponentEntry;
  readonly heading: number;
  readonly host: number | null;
  readonly depth: number;
  readonly position: number;
  readonly count: number;
}

/** The lines of `groups` in the order they are shown: the Subblocks of each after it. */
export function listRows(groups: readonly ComponentGroup[]): ListRow[] {
  const rows: ListRow[] = [];
  for (const group of groups) {
    const heading = rows.length;
    rows.push({ kind: "heading", key: group.key, group });
    const add = (list: readonly ComponentRow[], host: number | null, depth: number) => {
      list.forEach(({ entry, subblocks }, at) => {
        const index = rows.length;
        rows.push({
          kind: "component",
          key: `${group.key}/${entry.id}`,
          entry,
          heading,
          host,
          depth,
          position: at + 1,
          count: list.length,
        });
        add(subblocks, index, depth + 1);
      });
    };
    add(group.rows, null, 0);
  }
  return rows;
}

/**
 * The indices of `shown`, in order, with those the lines among them stand in: the heading of
 * their group and all their hosts.
 */
export function withHosts(shown: Iterable<number>, rows: readonly ListRow[]): number[] {
  const all = new Set(shown);
  // A set is walked with what is added meanwhile, so the hosts of a host follow.
  for (const index of all) {
    const row = rows[index];
    if (row?.kind === "component") {
      all.add(row.heading);
      if (row.host !== null) {
        all.add(row.host);
      }
    }
  }
  return [...all].sort((a, b) => a - b);
}

/**
 * `lines`, in the order of the list and each after all its hosts, as a tree: every line with
 * those under it in `subblocks`.
 */
export function nestRows<Line extends { readonly depth: number }>(
  lines: readonly Line[],
): Nested<Line>[] {
  const top: Nested<Line>[] = [];
  // The list each depth goes into: that of the last line one above.
  const lists: Nested<Line>[][] = [top];
  for (const line of lines) {
    const nested: Nested<Line> = { ...line, subblocks: [] };
    lists[line.depth].push(nested);
    lists[line.depth + 1] = nested.subblocks;
  }
  return top;
}

/** A line with those nested under it. */
export type Nested<Line> = Line & { readonly subblocks: Nested<Line>[] };
