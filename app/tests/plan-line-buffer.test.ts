import { fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { Viewport, viewportContent, viewportDrawCount, type ViewportScene } from "../src/viewport";
import { dashSegments, polylineSegments, type PlanSegment } from "../src/viewport/PlanGeometry";
import { cornerOf, inDash } from "../src/viewport/plan2d/LineMaterials";
import { drawnPieces, lineMesh, planOrigin } from "./planLines";

/*
 * Alle Linien eines Geschosses in einem Puffer, Breite und Striche im Shader (#660, Seam C). Was
 * der Shader rechnet, führt Vitest nicht aus: Seine Formeln stehen in TypeScript daneben und werden
 * hier gegen die Geometrie gehalten, die der Grundriss vorher baute.
 */

const opened: { viewport: Viewport; host: HTMLElement }[] = [];

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  for (const { viewport, host } of opened.splice(0)) {
    viewport.dispose();
    host.remove();
  }
  vi.useRealTimers();
});

/** A viewport of 800 × 600 px at 50 px per metre with `shown`. */
function openPlan(shown: ViewportScene) {
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = new Viewport(host, { renderer: "none", geometryOf: () => undefined });
  opened.push({ viewport, host });
  viewport.setScene(shown);
  return { viewport, host, count: viewportDrawCount(host)! };
}

/** A component with one polyline: from (x, y) `length` along x in `pieces` pieces. */
interface TestLine {
  readonly id: string;
  readonly x?: number;
  readonly y?: number;
  readonly length?: number;
  readonly pieces?: number;
  readonly pen?: number;
  readonly dashed?: boolean;
}

function sceneOf(lines: readonly TestLine[]): ViewportScene {
  return {
    meshes: [],
    cutPolygons: [],
    outlines: lines.map(({ id, x = 0, y = 0 }) => ({
      entityId: id,
      points: [
        [x, y],
        [x + 1, y],
        [x + 1, y + 1],
      ],
      pen: 1,
      kind: "cut",
    })),
    lines: lines.map(({ id, x = 0, y = 0, length = 4, pieces = 1, pen = 1, dashed = false }) => ({
      entityId: id,
      points: Array.from({ length: pieces + 1 }, (_, index): [number, number] => [
        x + (length * index) / pieces,
        y,
      ]),
      pen,
      kind: "contour",
      layer: null,
      lineType: dashed ? "dashed" : null,
    })),
    hatchPatterns: [],
    pens: [
      { number: 1, color: "#101010", width: 0.5 },
      { number: 2, color: "#336699", width: 0.001 },
    ],
    lineTypes: [
      { id: "dashed", kind: "dashed", dashes: [{ dash: 3, gap: 2 }], scale: "paper" },
    ],
    planKeys: lines.map((line) => ({ entityId: line.id, planKey: JSON.stringify(line) })),
  };
}

const uniform = (host: Element, name: string) => lineMesh(host).material.uniforms[name].value;

test("all lines of a storey are one draw call", () => {
  const { count } = openPlan(
    sceneOf(Array.from({ length: 20 }, (_, y) => ({ id: `c-${y}`, y, dashed: y % 2 === 0 }))),
  );

  expect(count.read().roles.line).toMatchObject({ parts: 1, calls: 1 });
});

test("zooming, thin lines and another paper scale only set values: they neither build nor write a line", () => {
  const { viewport, host, count } = openPlan(sceneOf([{ id: "a", dashed: true }, { id: "b", pen: 2 }]));
  const before = drawnPieces(host);
  count.reset();

  fireEvent.wheel(host, { deltaY: -100, clientX: 400, clientY: 300 });
  vi.advanceTimersToNextFrame();
  const { pixelsPerMetre } = viewportContent(host)!;
  expect(pixelsPerMetre).toBeGreaterThan(50);
  expect(uniform(host, "pixel")).toBe(1 / pixelsPerMetre);

  viewport.setLineWeight("thin");
  expect(uniform(host, "thin")).toBe(true);

  viewport.setPaperScale(50);
  expect(uniform(host, "paper")).toBe(0.05);

  expect(count.read().sources.storey).toMatchObject({ built: 0, written: 0, painted: 0 });
  expect(drawnPieces(host)).toEqual(before);
});

test("a changed component writes its range and leaves all others as they are", () => {
  const lines: TestLine[] = [{ id: "a" }, { id: "b", y: 1, pieces: 3 }, { id: "c", y: 2 }];
  const { viewport, host, count } = openPlan(sceneOf(lines));
  const { geometry } = lineMesh(host);
  const { position } = geometry.attributes;
  const before = Array.from(position.array);
  Object.values(geometry.attributes).forEach((attribute) => attribute.clearUpdateRanges());
  count.reset();

  viewport.setScene(sceneOf([lines[0], { id: "b", y: 1, pieces: 3, length: 5 }, lines[2]]));

  expect(count.read().roles.line).toMatchObject({ built: 0, written: 1, painted: 0 });
  // Four vertices of three numbers per piece, after the one piece of "a".
  expect(position.updateRanges).toEqual([{ start: 12, count: 36 }]);
  const changed = Array.from(position.array).flatMap((value, index) =>
    value === before[index] ? [] : [index],
  );
  expect(changed.length).toBeGreaterThan(0);
  expect(Math.min(...changed)).toBeGreaterThanOrEqual(12);
  expect(Math.max(...changed)).toBeLessThan(48);
});

test("another colour writes the look of the components it changes, not where they lie", () => {
  const { viewport, host, count } = openPlan(sceneOf([{ id: "a" }, { id: "b", y: 1 }]));
  const colours = { unchanged: "#888888", deleted: "#aa0000", added: "#00aa00", changed: "#0000aa" };
  const compare = (entityId: string) =>
    viewport.setComparison({
      colours,
      changedAsOverlay: true,
      marks: [{ entityId, change: "added" }],
      baseMeshes: [],
      baseOutlines: [],
    });
  compare("a");
  expect(drawnPieces(host).map(({ color }) => color)).toEqual(["#00aa00", "#888888"]);
  count.reset();

  compare("a");
  expect(count.read().roles.line).toMatchObject({ painted: 0 });
  compare("b");

  expect(drawnPieces(host).map(({ color }) => color)).toEqual(["#888888", "#00aa00"]);
  expect(count.read().roles.line).toMatchObject({ built: 0, written: 0, painted: 2 });
});

test("the order of the scene is in the index: a component that grew or moved in the scene writes no other", () => {
  const { viewport, host, count } = openPlan(
    sceneOf([{ id: "a" }, { id: "b", y: 1 }, { id: "c", y: 2 }]),
  );
  const order = () => drawnPieces(host).map(({ from }) => from[1]);
  count.reset();

  viewport.setScene(sceneOf([{ id: "a", pieces: 2 }, { id: "b", y: 1 }, { id: "c", y: 2 }]));
  expect(order()).toEqual([0, 0, 1, 2]);
  expect(count.read().roles.line).toMatchObject({ built: 0, written: 1 });

  viewport.setScene(sceneOf([{ id: "c", y: 2 }, { id: "a", pieces: 2 }, { id: "b", y: 1 }]));
  expect(order()).toEqual([2, 0, 0, 1]);
  expect(count.read().roles.line).toMatchObject({ built: 0, written: 1 });
});

test("highlighted lines are drawn again over the plan and under the preview, from the same vertices", () => {
  const { viewport, host, count } = openPlan(
    sceneOf([{ id: "a" }, { id: "b", y: 1, dashed: true }, { id: "c", y: 2 }]),
  );
  const before = drawnPieces(host);
  count.reset();

  viewport.setHighlighted(new Set(["b"]));

  const [lines, highlighted] = [lineMesh(host), lineMesh(host, "highlightedLines")];
  expect(drawnPieces(host, "highlightedLines")).toEqual([before[1]]);
  expect(drawnPieces(host)).toEqual(before);
  expect(highlighted.geometry.attributes.position).toBe(lines.geometry.attributes.position);
  // The tint of a highlighted component lies at 1.5, the preview from 2 on.
  expect(lines.renderOrder).toBe(0.75);
  expect(highlighted.renderOrder).toBe(1.75);
  const { roles, sources } = count.read();
  expect(roles.highlight).toMatchObject({ parts: 1, calls: 1 });
  expect(sources.storey).toMatchObject({ built: 0, written: 0, painted: 0 });

  // It follows a later scene.
  viewport.setScene(sceneOf([{ id: "b", y: 3 }, { id: "a" }]));
  expect(drawnPieces(host, "highlightedLines").map(({ from }) => from[1])).toEqual([3]);
  viewport.setHighlighted(new Set());
  expect(lineMesh(host, "highlightedLines").visible).toBe(false);
  expect(count.read().roles.highlight?.parts ?? 0).toBe(0);
});

test("the buffer grows with room to spare, and gaps do not pile up", () => {
  const { viewport, host, count } = openPlan(sceneOf([{ id: "a" }]));
  const freed = vi.fn();
  lineMesh(host).geometry.addEventListener("dispose", freed);
  const room = () => lineMesh(host).geometry.attributes.position.array.length / 12;
  const many = (pieces: number) =>
    sceneOf([{ id: "a" }, ...[1, 2, 3].map((y) => ({ id: `c-${y}`, y, pieces }))]);

  viewport.setScene(many(1000));
  expect(freed).toHaveBeenCalledTimes(1);
  expect(drawnPieces(host)).toHaveLength(3001);
  expect(room()).toBe(4502);

  // Every state other lengths, so that a range fits its gap or not.
  count.reset();
  for (let state = 1; state <= 40; state += 1) {
    viewport.setScene(many(1000 + ((state * 37) % 90)));
  }
  expect(count.read().roles.line!.built).toBeLessThan(20);
  expect(room()).toBeLessThan(6000);

  viewport.setScene(sceneOf([{ id: "a" }]));
  expect(drawnPieces(host)).toHaveLength(1);
  viewport.setScene({ ...sceneOf([]), outlines: undefined });
  expect(drawnPieces(host)).toEqual([]);
});

test("far from the project origin the lines stay exact to a hundredth of a millimetre", () => {
  // Coordinates as of a national grid, where f32 knows only every 25 cm.
  const [x, y] = [2_600_123.456, 1_200_654.321];
  const { viewport, host } = openPlan(sceneOf([{ id: "a", x, y }, { id: "b", x, y: y + 200 }]));
  const expectExact = (ends: [number, number][]) =>
    drawnPieces(host).forEach(({ from: [fromX, fromY] }, index) => {
      expect(Math.abs(fromX - ends[index][0])).toBeLessThan(1e-5);
      expect(Math.abs(fromY - ends[index][1])).toBeLessThan(1e-5);
    });
  expectExact([
    [x, y],
    [x, y + 200],
  ]);
  const origin = planOrigin(host);
  expect(origin.every(Number.isInteger)).toBe(true);

  // A component more moves the middle a little: the origin and what is written stay.
  const count = viewportDrawCount(host)!;
  count.reset();
  viewport.setScene(sceneOf([{ id: "a", x, y }, { id: "b", x, y: y + 200 }, { id: "c", x: x + 90, y }]));
  expect(planOrigin(host)).toEqual(origin);
  expect(count.read().roles.line).toMatchObject({ written: 1 });

  // The plan is somewhere else now: the origin follows.
  viewport.setScene(sceneOf([{ id: "a", x: 1000.001, y: 5 }]));
  expectExact([[1000.001, 5]]);
  expect(Math.hypot(planOrigin(host)[0] - 1000, planOrigin(host)[1] - 5)).toBeLessThan(10);
});

test("a new Line Type leaves the dashes of the components that stay", () => {
  const { viewport, host } = openPlan(sceneOf([{ id: "a", dashed: true }]));
  const [{ pattern }] = drawnPieces(host);
  // Lengths on paper; 5 mm long, a dash from 0 to 3.
  expect(pattern).toEqual([1, 5, 0, 3]);

  const next = sceneOf([{ id: "b", y: 1, dashed: true }, { id: "a", dashed: true }]);
  viewport.setScene({
    ...next,
    lines: next.lines!.map((line) => (line.entityId === "b" ? { ...line, lineType: "dots" } : line)),
    lineTypes: [
      {
        id: "dots",
        kind: "dashed",
        dashes: [
          { dash: 0.5, gap: 0.25 },
          { dash: 0.125, gap: 0.25 },
        ],
        scale: "model",
      },
      ...next.lineTypes!,
    ],
  });

  expect(drawnPieces(host).map((piece) => piece.pattern)).toEqual([
    [0, 1.125, 0, 0.5, 0.75, 0.875],
    pattern,
  ]);
});

/** A fixed sequence of numbers from 0 to below 1. */
function randomFrom(seed: number): () => number {
  let state = seed;
  return () => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 8) / 2 ** 24;
  };
}

/** The rectangle the floor plan drew for a piece before #660, as four corners. */
function rectangleOf([[startX, startY], [endX, endY]]: PlanSegment, width: number) {
  const length = Math.hypot(endX - startX, endY - startY);
  const half = width / 2;
  const [alongX, alongY] = [((endX - startX) / length) * half, ((endY - startY) / length) * half];
  const [acrossX, acrossY] = [-alongY, alongX];
  return [
    [startX - alongX - acrossX, startY - alongY - acrossY],
    [endX + alongX - acrossX, endY + alongY - acrossY],
    [endX + alongX + acrossX, endY + alongY + acrossY],
    [startX - alongX + acrossX, startY - alongY + acrossY],
  ];
}

test("the shader widens each piece to the rectangle that was built before", () => {
  const random = randomFrom(7);
  for (let round = 0; round < 50; round += 1) {
    const [a, b] = [0, 1].map((): [number, number] => [random() * 10, random() * 10]);
    const shown = sceneOf([{ id: "a" }]);
    const { host } = openPlan({
      ...shown,
      lines: [{ ...shown.lines![0], points: [a, b] }],
    });
    const { position, direction } = lineMesh(host).geometry.attributes;
    const [originX, originY] = planOrigin(host);
    const width = 0.001 + random() * 0.2;

    const corners = [0, 1, 2, 3].map((vertex) => {
      const [x, y] = [position.array[vertex * 3], position.array[vertex * 3 + 1]];
      const along = [0, 1, 2, 3].map((item) => direction.array[vertex * 4 + item]);
      return cornerOf([x + originX, y + originY], along as [number, number, number, number], width);
    });

    rectangleOf([a, b], width).forEach(([x, y], corner) => {
      expect(corners[corner][0]).toBeCloseTo(x, 5);
      expect(corners[corner][1]).toBeCloseTo(y, 5);
    });
  }
});

/** Whether a dash of `dashes`, longer by half of `width` at both ends, covers `along` a piece. */
const coveredBy = (dashes: readonly PlanSegment[], from: number, to: number, along: number, half: number) =>
  dashes.some(
    ([[start], [end]]) => start >= from - 1e-9 && end <= to + 1e-9 &&
      along >= start - from - half && along <= end - from + half,
  );

/** Places along each piece where the shader and the dashes built before differ. */
function differences(
  lengths: readonly number[],
  pattern: readonly { dash: number; gap: number }[],
  width: number,
): string[] {
  const ends = lengths.reduce<number[]>((all, length) => [...all, all[all.length - 1] + length], [0]);
  // Straight along x, so that a place on the line is its run length.
  const dashes = dashSegments(
    polylineSegments(ends.map((end): [number, number] => [end, 0])),
    pattern.flatMap(({ dash, gap }) => [dash, gap]),
  );
  const half = width / 2;
  return lengths.flatMap((length, piece) =>
    Array.from({ length: 400 }, (_, step) => -half + ((length + width) * (step + 0.5)) / 400)
      .filter((along) => {
        const near = [-1e-3, 1e-3].map((by) =>
          coveredBy(dashes, ends[piece], ends[piece + 1], along + by, half),
        );
        const drawn = inDash(along, Math.fround(ends[piece]), Math.fround(length), width, pattern);
        // At the very end of a dash either is right.
        return near[0] === near[1] && drawn !== near[0];
      })
      .map((along) => `piece ${piece} at ${along}`),
  );
}

test("the shader draws the dashes that were built before, also across corners and with gaps shorter than the width", () => {
  const random = randomFrom(3);
  for (let round = 0; round < 60; round += 1) {
    const lengths = Array.from({ length: 1 + Math.floor(random() * 5) }, () => 0.02 + random() * 2);
    const pattern = Array.from({ length: 1 + Math.floor(random() * 3) }, () => ({
      dash: 0.01 + random() * 0.4,
      gap: 0.01 + random() * 0.3,
    }));
    expect(differences(lengths, pattern, 0.001 + random() * 0.2), `round ${round}`).toEqual([]);
  }
});

test("a dash or a gap that ends exactly at a corner leaves no dot on the other side", () => {
  // 3 mm and 2 mm at 1:100: a period of 0.5 m, so every corner meets the start of a dash.
  const pattern = [{ dash: 0.3, gap: 0.2 }];
  expect(differences([4, 0.5, 2.5], pattern, 0.05)).toEqual([]);
  // Every second corner the end of one.
  expect(differences([0.3, 0.2, 0.3, 0.2, 100.3, 0.2], pattern, 0.05)).toEqual([]);
});
