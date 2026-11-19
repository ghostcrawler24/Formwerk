import { expect, test } from "vitest";

import { historyLanes } from "../src/workspace/HistoryLanes";

/** A commit as the history lists it, newest first: its ID and the IDs of its parents. */
const commit = (id: string, ...parents: string[]) => ({ id, parents });

test("a linear history stays in one lane with a line between neighbours", () => {
  const { rows, laneCount } = historyLanes([commit("c3", "c2"), commit("c2", "c1"), commit("c1")]);

  expect(laneCount).toBe(1);
  expect(rows).toEqual([
    { id: "c3", lane: 0, incoming: false, passing: [], joining: [], outgoing: [0] },
    { id: "c2", lane: 0, incoming: true, passing: [], joining: [], outgoing: [0] },
    { id: "c1", lane: 0, incoming: true, passing: [], joining: [], outgoing: [] },
  ]);
});

test("an empty history has no rows and no lane", () => {
  expect(historyLanes([])).toEqual({ rows: [], laneCount: 0 });
});

test("a fork gives the second branch a lane of its own that joins at the common parent", () => {
  const { rows, laneCount } = historyLanes([
    commit("main-tip", "base"),
    commit("variante-tip", "base"),
    commit("base"),
  ]);

  expect(laneCount).toBe(2);
  expect(rows).toEqual([
    { id: "main-tip", lane: 0, incoming: false, passing: [], joining: [], outgoing: [0] },
    { id: "variante-tip", lane: 1, incoming: false, passing: [0], joining: [], outgoing: [1] },
    { id: "base", lane: 0, incoming: true, passing: [], joining: [1], outgoing: [] },
  ]);
});

test("a merge commit with two parents leads a line into each lane", () => {
  const { rows, laneCount } = historyLanes([
    commit("merge", "a", "b"),
    commit("a", "base"),
    commit("b", "base"),
    commit("base"),
  ]);

  expect(laneCount).toBe(2);
  expect(rows).toEqual([
    { id: "merge", lane: 0, incoming: false, passing: [], joining: [], outgoing: [0, 1] },
    { id: "a", lane: 0, incoming: true, passing: [1], joining: [], outgoing: [0] },
    { id: "b", lane: 1, incoming: true, passing: [0], joining: [], outgoing: [1] },
    { id: "base", lane: 0, incoming: true, passing: [], joining: [1], outgoing: [] },
  ]);
});

test("a second parent that has a lane already is joined there, not in a new lane", () => {
  const { rows, laneCount } = historyLanes([
    commit("tip", "x"),
    commit("merge", "a", "x"),
    commit("a", "x"),
    commit("x"),
  ]);

  expect(laneCount).toBe(2);
  expect(rows[1]).toEqual({
    id: "merge",
    lane: 1,
    incoming: false,
    passing: [0],
    joining: [],
    outgoing: [1, 0],
  });
  expect(rows[3]).toEqual({
    id: "x",
    lane: 0,
    incoming: true,
    passing: [],
    joining: [1],
    outgoing: [],
  });
});

test("several branches use as many lanes as they run side by side and reuse a freed one", () => {
  const { rows, laneCount } = historyLanes([
    commit("m2", "m1"),
    commit("v1", "base"),
    commit("w1", "base"),
    commit("m1", "base"),
    commit("base", "root"),
    commit("late", "root"),
    commit("root"),
  ]);

  expect(laneCount).toBe(3);
  expect(rows.map(({ id, lane }) => [id, lane])).toEqual([
    ["m2", 0],
    ["v1", 1],
    ["w1", 2],
    ["m1", 0],
    ["base", 0],
    // The lanes 1 and 2 ended at `base`; `late` takes the first free one.
    ["late", 1],
    ["root", 0],
  ]);
  expect(rows[4]?.joining).toEqual([1, 2]);
  expect(rows[6]?.joining).toEqual([1]);
});

test("a parent outside the list keeps its lane open to the end", () => {
  const { rows } = historyLanes([commit("c2", "c1"), commit("c3", "c1")]);

  expect(rows[0]?.outgoing).toEqual([0]);
  expect(rows[1]).toEqual({
    id: "c3",
    lane: 1,
    incoming: false,
    passing: [0],
    joining: [],
    outgoing: [1],
  });
});
