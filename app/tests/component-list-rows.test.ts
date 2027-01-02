import { expect, test } from "vitest";

import { listRows, nestRows, withHosts } from "../src/workspace/ComponentListRows";
import type { ComponentGroup, ComponentRow } from "../src/workspace/ComponentOrder";

/*
 * Die Zeilen der Bauteil-Liste (#626): flach mit Tiefe und direktem Host, beliebig tief.
 */

const row = (id: string, ...subblocks: ComponentRow[]): ComponentRow => ({
  entry: { id, objectType: "wall" },
  subblocks,
});

/** A wall with a window that has a frame with a fitting, then another wall. */
const GROUPS: ComponentGroup[] = [
  {
    key: "storey-ground",
    title: "Erdgeschoss",
    rows: [row("wall", row("window", row("frame", row("fitting")), row("sill"))), row("other")],
  },
];

test("each line says its depth, its direct host and its position among those of that host", () => {
  const rows = listRows(GROUPS);

  expect(
    rows.map((line) =>
      line.kind === "heading"
        ? "heading"
        : [line.entry.id, line.depth, line.host, `${line.position}/${line.count}`],
    ),
  ).toEqual([
    "heading",
    ["wall", 0, null, "1/2"],
    ["window", 1, 1, "1/1"],
    ["frame", 2, 2, "1/2"],
    ["fitting", 3, 3, "1/1"],
    ["sill", 2, 2, "2/2"],
    ["other", 0, null, "2/2"],
  ]);
});

test("a visible line keeps the heading and all its hosts, and the lines nest under them again", () => {
  const rows = listRows(GROUPS);

  const shown = withHosts([4, 6], rows);

  expect(shown).toEqual([0, 1, 2, 3, 4, 6]);
  const lines = shown.flatMap((index) => {
    const line = rows[index];
    return line.kind === "component" ? [{ id: line.entry.id, depth: line.depth }] : [];
  });
  type Nested = { id: string; subblocks: Nested[] };
  const names = (items: Nested[]): unknown[] => items.map((item) => [item.id, names(item.subblocks)]);
  expect(names(nestRows(lines))).toEqual([
    ["wall", [["window", [["frame", [["fitting", []]]]]]]],
    ["other", []],
  ]);
});
