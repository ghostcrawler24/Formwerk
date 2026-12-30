import { fireEvent } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { mockSceneWall, mockWallMesh } from "../src/backend/MockBackendClient";
import {
  Viewport,
  viewportContent,
  type ViewportOptions,
  type ViewportScene,
} from "../src/viewport";
import type { PlanSegment } from "../src/viewport/PlanGeometry";
import { showingMocks } from "./meshSupport";
import { drawnHatchLines } from "./planAreas";
import { clientPoint } from "./planSupport";

const opened: { viewport: Viewport; host: HTMLElement }[] = [];

afterEach(() => {
  for (const { viewport, host } of opened.splice(0)) {
    viewport.dispose();
    host.remove();
  }
});

/**
 * A viewport of 800 × 600 px without renderer, as in viewport.test.ts: the point (x, y)
 * lies at (400 + 50·x, 300 − 50·y) px before anyone zooms.
 */
function openViewport(options: Omit<ViewportOptions, "renderer" | "geometryOf"> = {}): {
  viewport: Viewport;
  host: HTMLElement;
} {
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = showingMocks(
    (geometryOf) => new Viewport(host, { ...options, renderer: "none", geometryOf }),
  );
  opened.push({ viewport, host });
  return { viewport, host };
}

/** The rectangle along x from 0 to 4 between `bottom` and `top`. */
function strip(bottom: number, top: number): [number, number][] {
  return [
    [0, bottom],
    [4, bottom],
    [4, top],
    [0, top],
  ];
}

/**
 * wall-001 along x from 0 to 4 with two cut areas: concrete from y = −0.15 to 0.05, lines at
 * 0° every 0.1 m in the model on a white background, and plaster from 0.05 to 0.1, a solid
 * light grey at 50 %; both outlined with pen 3. wall-002 on y = 3 lies above the cut plane:
 * it has a mesh, but nothing in plan.
 */
const scene: ViewportScene = {
  meshes: [
    mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 }),
    mockWallMesh("wall-002", { x: 0, y: 3 }, { x: 4, y: 3 }),
  ],
  walls: [
    mockSceneWall("wall-001", { x: 0, y: -0.025 }, { x: 4, y: -0.025 }, { thickness: 0.25 }),
    mockSceneWall("wall-002", { x: 0, y: 3 }, { x: 4, y: 3 }),
  ],
  cutPolygons: [
    {
      entityId: "wall-001",
      layers: [0],
      points: strip(-0.15, 0.05),
      hatchPatternId: "hatch-lines",
      foregroundPen: 1,
      backgroundPen: 9,
    },
    {
      entityId: "wall-001",
      layers: [1],
      points: strip(0.05, 0.1),
      hatchPatternId: "hatch-light",
      foregroundPen: 10,
      backgroundPen: null,
    },
  ],
  outlines: [
    { entityId: "wall-001", points: strip(-0.15, 0.05), pen: 3, kind: "cut" },
    { entityId: "wall-001", points: strip(0.05, 0.1), pen: 3, kind: "cut" },
  ],
  hatchPatterns: [
    {
      id: "hatch-lines",
      kind: "lines",
      lines: [{ angle: 0, spacing: 0.1, offset: 0 }],
      scale: "model",
      opacity: 100,
    },
    { id: "hatch-light", kind: "solid", lines: [], scale: "paper", opacity: 50 },
  ],
  pens: [
    { number: 1, color: "#000000", width: 0.13 },
    { number: 3, color: "#000000", width: 0.25 },
    { number: 9, color: "#ffffff", width: 0.1 },
    { number: 10, color: "#d9d9d9", width: 0.1 },
  ],
};

test("the floor plan draws each cut polygon with its hatch pattern and pens, and the outlines in their pen at 1:100", () => {
  const { viewport, host } = openViewport();

  viewport.setScene(scene);

  const content = viewportContent(host);
  expect(content?.objectIds).toEqual(["wall-001"]);
  expect(content?.plan?.areas).toEqual([
    {
      entityId: "wall-001",
      hatchPatternId: "hatch-lines",
      background: "#ffffff",
      foreground: "#000000",
      opacity: 1,
      spacings: [0.1],
      // Pen 1, 0.13 mm, would be 0.65 px at 50 px per metre: its lines draw 1 px wide.
      width: 1 / 50,
    },
    {
      entityId: "wall-001",
      hatchPatternId: "hatch-light",
      background: null,
      foreground: "#d9d9d9",
      opacity: 0.5,
      spacings: [],
      width: null,
    },
  ]);
  // Lines on y = −0.1 and y = 0 inside the area.
  expectLines(drawnHatchLines(host, scene.cutPolygons![0].points), [
    [
      [0, -0.1],
      [4, -0.1],
    ],
    [
      [0, 0],
      [4, 0],
    ],
  ]);
  // Pen 3 is 0.25 mm on paper, at 1:100 0.025 m in the model.
  expect(content?.plan?.lines).toEqual([
    { entityId: "wall-001", kind: "cut", color: "#000000", width: 0.025 },
    { entityId: "wall-001", kind: "cut", color: "#000000", width: 0.025 },
  ]);
});

/** Expects the lines `drawn` where `expected` are, as exact as the buffer: to 0.01 mm. */
function expectLines(drawn: readonly PlanSegment[], expected: readonly PlanSegment[]) {
  const close = (value: number) => expect.closeTo(value, 5);
  expect(drawn).toEqual(expected.map((line) => line.map(([x, y]) => [close(x), close(y)])));
}

test("thin lines draw every line of the plan 1 px wide, the outlines, the view lines and the lines of the hatches, keep backgrounds and solid fills, and the pens draw them in their widths again", () => {
  const { viewport, host } = openViewport();
  // wall-002 lies below the cut plane here: only its view line in pen 3.
  viewport.setScene({
    ...scene,
    outlines: [
      ...scene.outlines!,
      { entityId: "wall-002", points: strip(2.88, 3.12), pen: 3, kind: "view" },
    ],
  });
  // Close enough that pen 1, 0.13 mm, is wider than 1 px.
  viewport.showAll();
  const pens = viewportContent(host)!.plan!;
  // At 1:100 pen 3 is 0.025 m in the model, pen 1 of the hatch lines 0.013 m; the solid
  // fill has no lines.
  expect(pens.lines.map((line) => line.kind)).toEqual(["cut", "cut", "view"]);
  for (const line of pens.lines) {
    expect(line.width).toBeCloseTo(0.025, 9);
  }
  expect(pens.areas[0].width).toBeCloseTo(0.013, 9);
  expect(pens.areas[1].width).toBeNull();

  viewport.setLineWeight("thin");

  const content = viewportContent(host)!;
  const thin = content.plan!;
  for (const width of [...thin.lines.map((line) => line.width), thin.areas[0].width!]) {
    expect(width * content.pixelsPerMetre).toBeCloseTo(1, 9);
  }
  expect(thin.areas[1].width).toBeNull();
  // Backgrounds, the solid fill and the density of the hatch lines stay as they are.
  const anyWidth = <T extends object>(items: readonly T[]) =>
    items.map((item) => ({ ...item, width: null }));
  expect(anyWidth(thin.areas)).toEqual(anyWidth(pens.areas));
  expect(anyWidth(thin.lines)).toEqual(anyWidth(pens.lines));

  viewport.setLineWeight("pen");

  expect(viewportContent(host)?.plan).toEqual(pens);
});

test("a pattern bound to paper has its spacing in mm on paper at the scale of the plan, the same in the model at every zoom; one bound to the model its size (#193)", () => {
  let pixelsPerMetre = 0;
  const { viewport, host } = openViewport({
    onPointer: (pointer) => {
      pixelsPerMetre = pointer.pixelsPerMetre;
    },
  });
  const paper = {
    ...scene,
    hatchPatterns: [
      {
        ...scene.hatchPatterns![0],
        id: "hatch-paper",
        scale: "paper" as const,
        lines: [{ angle: 45, spacing: 2, offset: 0 }],
      },
      scene.hatchPatterns![0],
    ],
    cutPolygons: [
      { ...scene.cutPolygons![0], hatchPatternId: "hatch-paper" },
      { ...scene.cutPolygons![1], hatchPatternId: "hatch-lines" },
    ],
  };
  viewport.setScene(paper);

  // 2 mm on paper at 1:100 are 0.2 m in the model.
  expect(viewportContent(host)?.plan?.areas[0].spacings[0]).toBeCloseTo(0.2, 9);

  // Also once the plan is drawn anew after the zoom.
  vi.useFakeTimers();
  fireEvent.wheel(host, { deltaY: -300, ...clientPoint(host, { x: 0, y: 0 }) });
  vi.advanceTimersByTime(150);
  vi.useRealTimers();
  fireEvent.pointerMove(host, clientPoint(host, { x: 0, y: 0 }));

  expect(pixelsPerMetre).toBeGreaterThan(50);
  let areas = viewportContent(host)?.plan?.areas;
  expect(areas?.[0].spacings[0]).toBeCloseTo(0.2, 9);
  expect(areas?.[1].spacings).toEqual([0.1]);

  // At 1:50 the same 2 mm are 0.1 m; the pattern bound to the model keeps its size.
  viewport.setPaperScale(50);

  areas = viewportContent(host)?.plan?.areas;
  expect(areas?.[0].spacings[0]).toBeCloseTo(0.1, 9);
  expect(areas?.[1].spacings).toEqual([0.1]);
});

test("pens are mm on paper at the scale of the plan, not at the zoom: at 1:100 twice as wide in the model as at 1:50, and zooming changes neither (#193)", () => {
  const { viewport, host } = openViewport();
  viewport.setScene(scene);
  // Close enough that every pen is wider than 1 px.
  viewport.showAll();
  const widths = () => {
    const plan = viewportContent(host)!.plan!;
    return [...plan.lines.map((line) => line.width), plan.areas[0].width];
  };
  // Pen 3 of the outlines 0.25 mm, pen 1 of the hatch lines 0.13 mm.
  const expectWidths = (expected: number[]) => {
    const actual = widths();
    expect(actual).toHaveLength(expected.length);
    actual.forEach((width, index) => expect(width).toBeCloseTo(expected[index], 9));
  };
  expectWidths([0.025, 0.025, 0.013]);

  viewport.setPaperScale(50);

  expectWidths([0.0125, 0.0125, 0.0065]);

  // Also once the plan is drawn anew after the zoom.
  vi.useFakeTimers();
  fireEvent.wheel(host, { deltaY: -200, ...clientPoint(host, { x: 0, y: 0 }) });
  vi.advanceTimersByTime(150);
  vi.useRealTimers();

  expectWidths([0.0125, 0.0125, 0.0065]);

  viewport.setPaperScale(100);

  expectWidths([0.025, 0.025, 0.013]);
});

test("a wall without building material shows only its outline, and its body, hotspots and highlight work on it", () => {
  const onPick = vi.fn();
  const { viewport, host } = openViewport({ onPick });
  viewport.setScene({
    ...scene,
    cutPolygons: [],
    outlines: [{ entityId: "wall-001", points: strip(-0.15, 0.1), pen: 1, kind: "cut" }],
  });

  const content = viewportContent(host);
  expect(content?.plan?.areas).toEqual([]);
  // Pen 1, 0.13 mm, would be 0.65 px at 50 px per metre: it draws 1 px wide.
  expect(content?.plan?.lines).toEqual([
    { entityId: "wall-001", kind: "cut", color: "#000000", width: 1 / 50 },
  ]);

  // (2, 0.05) on the body, (3.96, −0.025) 2 px from the end of its axis, on the reference line, (2, 3) on wall-002 above the cut plane.
  fireEvent.click(host, clientPoint(host, { x: 2, y: 0.05 }));
  fireEvent.click(host, clientPoint(host, { x: 3.96, y: -0.025 }));
  fireEvent.click(host, clientPoint(host, { x: 2, y: 3 }));
  expect(onPick.mock.calls.map(([id, , hotspots]) => [id, hotspots])).toEqual([
    ["wall-001", [{ kind: "body", entityId: "wall-001" }]],
    [
      "wall-001",
      [
        { kind: "endpoint", entityId: "wall-001", end: "end" },
        {
          kind: "referenceLine",
          entityId: "wall-001",
          point: { x: expect.closeTo(3.96, 9), y: -0.025 },
        },
        { kind: "body", entityId: "wall-001" },
      ],
    ],
    [null, []],
  ]);

  viewport.setHighlighted(new Set(["wall-001", "wall-002"]));
  viewport.setPreview([
    { kind: "outlines", entityIds: ["wall-001", "wall-002"], offset: { x: 1, y: 0 } },
  ]);
  expect(viewportContent(host)?.highlightedIds).toEqual(["wall-001"]);
  expect(viewportContent(host)?.preview).toEqual([
    { kind: "outlines", entityIds: ["wall-001"], offset: { x: 1, y: 0 } },
  ]);
});

test("a wall below the cut plane shows its view line, and a drag over it reports it", () => {
  const onDrag = vi.fn();
  const { viewport, host } = openViewport({ onDrag });
  viewport.setScene({
    ...scene,
    cutPolygons: [],
    outlines: [{ entityId: "wall-002", points: strip(2.9, 3.1), pen: 3, kind: "view" }],
  });

  expect(viewportContent(host)?.plan?.lines).toEqual([
    { entityId: "wall-002", kind: "view", color: "#000000", width: 0.025 },
  ]);

  // From (1, 3.5) to (2, 2.5): over wall-002.
  fireEvent.pointerDown(host, { button: 0, buttons: 1, pointerId: 1, ...clientPoint(host, { x: 1, y: 3.5 }) });
  fireEvent.pointerMove(host, { buttons: 1, pointerId: 1, ...clientPoint(host, { x: 2, y: 2.5 }) });
  fireEvent.pointerUp(host, { button: 0, pointerId: 1, ...clientPoint(host, { x: 2, y: 2.5 }) });
  expect(onDrag.mock.calls.at(-1)?.[0].entityIds).toEqual(["wall-002"]);
});

/** A point of the plan, `[x, y]` in metres. */
type Point = readonly [number, number];

/** The orientation of a hatch: its origin and the directions of its x and y. */
interface Orientation {
  readonly origin: Point;
  readonly xAxis: Point;
  readonly yAxis: Point;
}

/**
 * The cut of a slanted wall 0.24 m thick from `start` along (0.6, 0.8), 5 m long, in one
 * area of lines at 0° every 0.1 m in the model, its hatch aligned at `orientation`; without
 * one as before.
 */
function slantedWall(start: Point, orientation?: Orientation): ViewportScene {
  const corner = (along: number, across: number): [number, number] => [
    start[0] + 0.6 * along - 0.8 * across,
    start[1] + 0.8 * along + 0.6 * across,
  ];
  const points = [corner(0, -0.12), corner(5, -0.12), corner(5, 0.12), corner(0, 0.12)];
  return {
    ...scene,
    cutPolygons: [
      {
        ...scene.cutPolygons![0],
        points,
        backgroundPen: null,
        ...(orientation === undefined ? {} : { hatchOrientation: orientation }),
      },
    ],
    outlines: [{ entityId: "wall-001", points, pen: 3, kind: "cut" }],
  };
}

test("the hatch of a slanted wall aligned at the element runs parallel to it and moves with it", () => {
  const { viewport, host } = openViewport();
  const atElement = (start: Point): Orientation => ({
    origin: start,
    xAxis: [0.6, 0.8],
    yAxis: [-0.8, 0.6],
  });

  const wall = slantedWall([1, 2], atElement([1, 2]));
  viewport.setScene(wall);

  // The lines at 0° of the pattern run along the axis, 0.1 m apart: on the axis and 0.1 m
  // to either side of it, each the whole length of the wall.
  const before = drawnHatchLines(host, wall.cutPolygons![0].points);
  expect(before).toHaveLength(3);
  for (const [from, to] of before) {
    const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
    expect(Math.abs(dx * 0.8 - dy * 0.6)).toBeLessThan(1e-5);
    expect(Math.hypot(dx, dy)).toBeCloseTo(5, 5);
  }
  const across = before
    .map(([from]) => (from[0] - 1) * -0.8 + (from[1] - 2) * 0.6)
    .sort((a, b) => a - b);
  expect(across[0]).toBeCloseTo(-0.1, 5);
  expect(across[1]).toBeCloseTo(0, 5);
  expect(across[2]).toBeCloseTo(0.1, 5);

  // Moved by (0.37, −0.21), no whole number of spacings: the lines move along.
  const moved = slantedWall([1.37, 1.79], atElement([1.37, 1.79]));
  viewport.setScene(moved);

  const after = drawnHatchLines(host, moved.cutPolygons![0].points);
  expect(after).toHaveLength(3);
  after.forEach(([from, to], index) => {
    const [beforeFrom, beforeTo] = before[index];
    for (const [there, original] of [
      [from, beforeFrom],
      [to, beforeTo],
    ]) {
      expect(there[0]).toBeCloseTo(original[0] + 0.37, 5);
      expect(there[1]).toBeCloseTo(original[1] - 0.21, 5);
    }
  });
});

test("the hatch of a slanted wall aligned globally stays at the project origin, as before", () => {
  const { viewport, host } = openViewport();
  const global: Orientation = { origin: [0, 0], xAxis: [1, 0], yAxis: [0, 1] };

  for (const orientation of [global, undefined]) {
    for (const start of [
      [1, 2],
      [1.37, 1.79],
    ] as const) {
      const wall = slantedWall(start, orientation);
      viewport.setScene(wall);

      // Lines along x on whole multiples of 0.1 m, wherever the wall lies.
      const lines = drawnHatchLines(host, wall.cutPolygons![0].points);
      expect(lines.length).toBeGreaterThan(40);
      for (const [from, to] of lines) {
        expect(from[1]).toBeCloseTo(to[1], 5);
        expect(Math.abs(from[1] / 0.1 - Math.round(from[1] / 0.1))).toBeLessThan(1e-4);
      }
    }
  }
});

test("a hatch is drawn true at every zoom: lines bound to the model closer than a pixel stay", () => {
  let pixelsPerMetre = 0;
  const { viewport, host } = openViewport({
    onPointer: (pointer) => {
      pixelsPerMetre = pointer.pixelsPerMetre;
    },
  });
  viewport.setScene(scene);

  vi.useFakeTimers();
  fireEvent.wheel(host, { deltaY: 1500, ...clientPoint(host, { x: 0, y: 0 }) });
  vi.advanceTimersByTime(150);
  vi.useRealTimers();
  fireEvent.pointerMove(host, clientPoint(host, { x: 0, y: 0 }));

  // 0.1 m are less than a pixel now; the lines on y = −0.1 and y = 0 are still drawn.
  expect(0.1 * pixelsPerMetre).toBeLessThan(1);
  expectLines(drawnHatchLines(host, scene.cutPolygons![0].points), [
    [
      [0, -0.1],
      [4, -0.1],
    ],
    [
      [0, 0],
      [4, 0],
    ],
  ]);
});
