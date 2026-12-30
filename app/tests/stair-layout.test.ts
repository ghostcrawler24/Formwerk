import { expect, test } from "vitest";

import { signedArea } from "../src/plan/Polygon";
import {
  StairLayoutError,
  builtWalkingLine,
  runOutline,
  stairEdges,
  stairLayout,
  stairOutlines,
  type StairLayout,
  type StairShape,
} from "../src/plan/StairLayout";

// Die Aufteilung der Lauflinie in der UI (#609), gleich wie im Kern: die Werte stehen auch in
// crates/project-kernel/tests/stair_layout.rs.

/** A stair 1 m wide and 2.8 m high along `walkingLine` with a target riser of 0.175 m. */
function shape(walkingLine: [number, number][], more: Partial<StairShape> = {}): StairShape {
  return {
    form: "landing",
    walkingLine,
    walkingLineSide: "center",
    width: 1,
    base: 0,
    top: 2.8,
    landingLength: null,
    rise: { kind: "targetRiser", length: 0.175 },
    riserCount: null,
    going: null,
    ...more,
  };
}

function layout(of: StairShape): StairLayout {
  const made = stairLayout(of);
  if (made instanceof StairLayoutError) {
    throw made;
  }
  return made;
}

test("a straight line is one run with its steps", () => {
  const made = layout(shape([[1, 2], [5.2, 2]]));

  expect(made).toMatchObject({ riserCount: 16, riserHeight: 0.175, going: 0.28, runLength: 4.2 });
  expect(made.landings).toEqual([]);
  const [run] = made.runs;
  expect(run.steps).toHaveLength(15);
  expect(run.steps[0]).toEqual({
    number: 1,
    elevation: 0.175,
    outline: [[1, 1.5], [1.28, 1.5], [1.28, 2.5], [1, 2.5]],
  });
  expect(runOutline(run)).toEqual([[1, 1.5], [5.2, 1.5], [5.2, 2.5], [1, 2.5]]);
  expect(builtWalkingLine(made)).toEqual([[1, 2], [5.2, 2]]);
});

test("a corner gets a landing between its two runs", () => {
  const made = layout(shape([[0, 0], [2.6, 0], [2.6, 2.6]]));

  expect(made.runs.map(({ steps }) => steps.map(({ number }) => number))).toEqual([
    [1, 2, 3, 4, 5, 6, 7],
    [9, 10, 11, 12, 13, 14, 15],
  ]);
  expect(made.landings).toEqual([
    {
      number: 8,
      elevation: 1.4,
      path: [[2.1, 0], [2.6, 0], [2.6, 0.5]],
      sides: [
        [[2.1, -0.5], [3.1, -0.5], [3.1, 0.5]],
        [[2.1, 0.5], [2.1, 0.5], [2.1, 0.5]],
      ],
      outline: [[2.1, -0.5], [3.1, -0.5], [3.1, 0.5], [2.1, 0.5]],
    },
  ]);
  expect(made.runs[1].steps[0].outline).toEqual([[3.1, 0.5], [3.1, 0.8], [2.1, 0.8], [2.1, 0.5]]);
});

test("the Walking Line on an edge puts the stair beside it", () => {
  const right: [number, number][] = [[0, 0], [3, 0], [3, -3]];
  const landing = (walkingLineSide: string) =>
    layout(shape(right, { walkingLineSide })).landings[0].outline;

  expect(landing("left")).toEqual([[2, -1], [3, -1], [3, 0], [2, 0]]);
  expect(landing("right")).toEqual([[3, 0], [4, 0], [4, 1], [3, 1]]);
});

test("a narrow U has one half landing, a wide one a run between its landings", () => {
  const narrow = layout(shape([[0, 0], [2.6, 0], [2.6, 1.1], [0, 1.1]]));
  expect(narrow.landings.map(({ outline }) => outline)).toEqual([
    [[2.1, -0.5], [3.1, -0.5], [3.1, 1.6], [2.1, 1.6], [2.1, 0.6], [2.1, 0.5]],
  ]);

  const wide = layout(shape([[0, 0], [2, 0], [2, 2.2], [0, 2.2]]));
  expect(wide.landings.map(({ number }) => number)).toEqual([6, 10]);
  expect(wide.runs[2].end).toEqual([0, 2.2]);
});

test("with a going of its own the last run ends where its treads end", () => {
  const made = layout(shape([[0, 0], [2.6, 0], [2.6, 2.6]], { going: 0.25 }));

  expect(made.landings[0].path[0]).toEqual([1.75, 0]);
  expect(builtWalkingLine(made)).toEqual([[0, 0], [2.6, 0], [2.6, 2.25]]);
});

test("without room for its landings there is no stair, with the reason", () => {
  const refused = stairLayout(shape([[0, 0], [0.4, 0], [0.4, 4]]));

  expect(refused).toBeInstanceOf(StairLayoutError);
  expect(refused).toMatchObject({
    reason: "pieceTooShort",
    message: "placement.walkingLine is too short after point 1 for the landings of its width",
  });
});

test("the edges run beside the Walking Line along runs and landings, and none lies on the line (#610)", () => {
  expect(stairEdges(layout(shape([[1, 2], [5.2, 2]])))).toEqual([
    { side: "right", from: [1, 1.5], to: [5.2, 1.5], outwards: [0, -1] },
    { side: "left", from: [1, 2.5], to: [5.2, 2.5], outwards: [-0, 1] },
  ]);
  // With the line on the left edge only the right one is beside it.
  expect(stairEdges(layout(shape([[1, 2], [5.2, 2]], { walkingLineSide: "left" })))).toEqual([
    { side: "right", from: [1, 1], to: [5.2, 1], outwards: [0, -1] },
  ]);
  // Around a corner to the left the right edge goes on over the landing.
  const right = stairEdges(layout(shape([[0, 0], [2.6, 0], [2.6, 2.6]]))).filter(
    ({ side }) => side === "right",
  );
  const directions = right.map(({ outwards: [x, y] }) => [Math.round(x), Math.round(y) + 0]);
  expect(directions).toHaveLength(4);
  const outside = right.every(
    ({ from, to }) => from[1] === -0.5 || from[0] === 3.1 || to[0] === 3.1,
  );
  expect(outside).toBe(true);
});

/** The going of every step along a side of `made`: `offset` to the left of its Walking Line. */
function goings(made: StairLayout, offset: number): number[] {
  const edge = made.flight?.edge(offset);
  return Array.from({ length: edge?.steps ?? 0 }, (_, step) =>
    Number(edge?.going(step).toFixed(6)),
  );
}

/** The areas of the steps of `made` together. */
function area(made: StairLayout): number {
  return (made.flight?.steps ?? []).reduce(
    (sum, { outline }) => sum + signedArea(outline.map((point) => ({ point, bulge: 0 }))),
    0,
  );
}

test("winders take the corner instead of a landing, with one going along the Walking Line (#611)", () => {
  const made = layout(shape([[0, 0], [2.5, 0], [2.5, 2.5]], { form: "winder" }));

  // 15 treads on 5 m; at the inner side 0.1 m are left of 0.333 m over a fan of 3 to 5 steps.
  expect(made).toMatchObject({
    riserCount: 16,
    going: 0.333333333,
    runLength: 5,
    runs: [],
    landings: [],
  });
  expect(made.flight?.steps.map(({ number }) => number)).toEqual(
    Array.from({ length: 15 }, (_, step) => step + 1),
  );
  expect(goings(made, 0)).toEqual(Array(15).fill(0.333333));
  const straight = Array(5).fill(0.333333);
  expect(goings(made, 0.5)).toEqual([
    ...straight,
    0.183333,
    0.1,
    0.1,
    0.1,
    0.183333,
    ...straight,
  ]);
  // The riser of the step in the corner and the next one lie the same way off the diagonal.
  expect(made.flight?.steps[7].outline).toEqual([
    [2.716666667, -0.5],
    [3, -0.5],
    [3, -0.216666667],
    [2, 0.55],
    [2, 0.5],
    [1.95, 0.5],
  ]);
  expect(area(made)).toBeCloseTo(5, 6);
  expect(builtWalkingLine(made)).toEqual([[0, 0], [2.5, 0], [2.5, 2.5]]);
});

test("the winders of a U are one fan, also where its two parts touch (#611)", () => {
  for (const [between, whole] of [[1, 6], [1.2, 6.2], [3, 8]]) {
    const line: [number, number][] = [[0, 0], [2.5, 0], [2.5, between], [0, between]];
    const made = layout(shape(line, { form: "winder" }));

    expect(area(made)).toBeCloseTo(whole, 6);
    expect(Math.min(...goings(made, 0.5))).toBeCloseTo(0.1, 6);
    expect(goings(made, 0)).toEqual(Array(15).fill(Number((whole / 15).toFixed(6))));
  }
});

test("without a turn winders are the same straight stair (#611)", () => {
  const line: [number, number][] = [[1, 2], [5.2, 2]];
  expect(stairLayout(shape(line, { form: "winder" }))).toEqual(stairLayout(shape(line)));
});

test("without room for its winders there is no stair, with the reason (#611)", () => {
  const refused = (line: [number, number][], more: Partial<StairShape> = {}) => {
    const made = stairLayout(shape(line, { form: "winder", ...more }));
    return made instanceof StairLayoutError ? [made.reason, made.message] : made;
  };

  expect(refused([[0, 0], [0.7, 0], [0.7, 4]])).toEqual([
    "winderRoom",
    "placement.walkingLine must be at least 0.735 m long after point 1 for the winders at its turns",
  ]);
  expect(refused([[0, 0], [0.7, 0], [0.7, 0.7]])).toEqual([
    "winderGoing",
    "must have a going of more than 0.1 m, which its winders keep on their narrow side, but has 0.093333333 m",
  ]);
  expect(refused([[0, 0], [2.5, 0], [2.5, 2.5]], { riserCount: 1 })).toContain("tooFewRisers");
  // The two parts would overlap.
  expect(refused([[0, 0], [3, 0], [3, 0.8], [0, 0.8]])).toEqual([
    "winderRoom",
    "placement.walkingLine must be at least 1 m long after point 2 for the winders at its turns",
  ]);
});

test("the edges of a wound stair run on over its steps (#611)", () => {
  const edges = stairEdges(layout(shape([[0, 0], [2.5, 0], [2.5, 2.5]], { form: "winder" })));

  expect(edges).toEqual([
    { side: "right", from: [0, -0.5], to: [3, -0.5], outwards: [0, -1] },
    { side: "right", from: [3, -0.5], to: [3, 2.5], outwards: [1, -0] },
    { side: "left", from: [0, 0.5], to: [2, 0.5], outwards: [-0, 1] },
    { side: "left", from: [2, 0.5], to: [2, 2.5], outwards: [-1, 0] },
  ]);
});

/** A spiral stair 1 m wide round a column of 0.2 m, 16 risers from 0 to 2.8 m. */
function spiral(more: Partial<StairShape> = {}): StairShape {
  return shape([[0, 0], [0, 0.7]], {
    form: "spiral",
    spiral: { turn: "left", angle: 360 },
    ...more,
  });
}

test("a spiral stair climbs round its column from the Antritt, the going on its Walking Line (#611)", () => {
  const made = layout(spiral());

  // The arc 2 * pi * 0.7 on 15 treads.
  expect(made).toMatchObject({
    riserCount: 16,
    going: 0.293215314,
    runLength: 4.398229715,
    runs: [],
    landings: [],
  });
  // Between two polygons of 24 corners: 12 * sin 15 deg * (1.2^2 - 0.2^2).
  expect(area(made)).toBeCloseTo(4.34816, 5);
  const column = made.flight?.column;
  expect(column?.radius).toBeCloseTo(0.2, 9);
  expect(column?.outline).toHaveLength(24);
  expect(column?.outline[0]).toEqual([0, 0.5]);
  expect(stairOutlines(made)).toHaveLength(16);
  // Once round: it ends where it began, a corner every 15 degrees.
  const line = builtWalkingLine(made);
  expect(line).toHaveLength(25);
  expect(line[6]).toEqual([0.7, 0.7]);
  expect(line[24]).toEqual([0, 0]);
});

test("turn and angle of a spiral stair say where it ends, a going of its own wins (#611)", () => {
  const end = (more: Partial<StairShape>) => builtWalkingLine(layout(spiral(more))).at(-1);

  expect(end({ spiral: { turn: "left", angle: 90 } })).toEqual([0.7, 0.7]);
  expect(end({ spiral: { turn: "right", angle: 90 } })).toEqual([-0.7, 0.7]);
  expect(end({ spiral: { turn: "left", angle: 450 } })).toEqual([0.7, 0.7]);
  // 15 treads a sixtieth of a turn each: a quarter.
  const made = layout(spiral({ going: (2 * Math.PI * 0.7) / 60 }));
  expect(builtWalkingLine(made).at(-1)).toEqual([0.7, 0.7]);
});

test("a spiral stair that cannot be built says what it needs (#611)", () => {
  const refused = (more: Partial<StairShape>) => {
    const made = stairLayout(spiral(more));
    return made instanceof StairLayoutError ? [made.reason, made.needed] : made;
  };

  expect(refused({ walkingLine: [[0, 0], [1, 0], [1, 1]] })).toEqual(["spiralPoints", null]);
  expect(refused({ walkingLine: [[0, 0], [0, 0.5]] })).toEqual(["spiralRadius", 0.55]);
  expect(refused({ walkingLine: [[0, 0], [0, 0]] })).toEqual(["samePoint", null]);
  expect(refused({ riserCount: 3 })).toEqual(["spiralSteps", 4]);
  expect(refused({ going: 2.2 })).toEqual(["spiralGoing", 2.199]);
  expect(refused({ spiral: { turn: "left", angle: 20 } })).toEqual(["spiralAngle", 21.5]);
  expect(refused({ spiral: { turn: "left", angle: 0 } })).toEqual(["notPositive", null]);
});
