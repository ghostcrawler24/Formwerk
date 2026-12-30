import { expect, test } from "vitest";

import { builtTable, countsTable, timesTable } from "../../tools/performance/plan-table";
import type { DrawCounts, DrawTally } from "../src/viewport";

/*
 * Die Tabellen der Messstrecke im Grundriss (#658): Zeiten als Median mit Spanne, Draw Calls je
 * Geschoss und neu gebaute Geometrien je Wechsel.
 */

const tally = (parts = 0, calls = 0, built = 0): DrawTally => ({
  parts,
  calls,
  built,
  written: 0,
  painted: 0,
});

const COUNTS: DrawCounts = {
  sources: {
    storey: tally(10, 20, 7),
    grid: tally(2, 2, 2),
    underlay: tally(5, 5, 0),
    overlays: tally(),
    proposed: tally(),
    marks: tally(),
    comparison: tally(1, 1, 1),
    referenceLines: tally(),
    preview: tally(),
  },
  roles: { fill: tally(3, 6, 1), pick: tally(2, 4, 2), line: tally(5, 10, 4) },
  callsInView: 28,
  rendererCalls: 28,
};

test("the times stand as the median with the range and how many there are", () => {
  expect(
    timesTable([
      { label: "Stiftset", values: [400, 1500, 200] },
      { label: "Umbau-Filter", values: [120] },
      { label: "Vergleich", values: [] },
    ]),
  ).toBe(
    [
      "| Wechsel | Median | Spanne | Werte |",
      "| --- | --- | --- | --- |",
      "| Stiftset | 400 ms | 200 ms – 1,5 s | 3 |",
      "| Umbau-Filter | 120 ms | 120 ms – 120 ms | 1 |",
      "| Vergleich | fehlt | fehlt | 0 |",
    ].join("\n"),
  );
});

test("the draw calls of a storey stand apart from those of the rest, beside what the renderer counts", () => {
  expect(countsTable([{ label: "Erdgeschoss", counts: COUNTS }]).split("\n").at(-1)).toBe(
    // Storey, parts, calls of fills, picks and lines, underlay, grid, other, in view, renderer.
    "| Erdgeschoss | 20 | 10 | 6 | 4 | 10 | 5 | 2 | 1 | 28 | 28 |",
  );
});

test("the geometries built stand by role", () => {
  expect(builtTable([{ label: "Zoom", counts: COUNTS }]).split("\n").at(-1)).toBe(
    // Storey, fills, picks, lines, underlay, comparison.
    "| Zoom | 7 | 1 | 2 | 4 | 0 | 1 |",
  );
});
