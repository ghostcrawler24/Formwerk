import { expect, test } from "vitest";

import {
  StairLayoutError,
  builtWalkingLine,
  runOutline,
  stairEdges,
  stairLayout,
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
