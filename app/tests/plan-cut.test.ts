import { fireEvent } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { mockSceneWall, mockWallMesh } from "../src/backend/MockBackendClient";
import {
  Viewport,
  viewportContent,
  type ViewportOptions,
  type ViewportScene,
} from "../src/viewport";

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
function openViewport(options: Omit<ViewportOptions, "renderer"> = {}): {
  viewport: Viewport;
  host: HTMLElement;
} {
  const host = document.createElement("div");
  Object.defineProperty(host, "clientWidth", { value: 800 });
  Object.defineProperty(host, "clientHeight", { value: 600 });
  document.body.append(host);
  const viewport = new Viewport(host, { ...options, renderer: "none" });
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
      // Lines on y = −0.1 and y = 0 inside the area.
      spacings: [0.1],
      segments: 2,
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
      segments: 0,
      width: null,
    },
  ]);
  // Pen 3 is 0.25 mm on paper, at 1:100 0.025 m in the model.
  expect(content?.plan?.lines).toEqual([
    { entityId: "wall-001", kind: "cut", color: "#000000", width: 0.025 },
    { entityId: "wall-001", kind: "cut", color: "#000000", width: 0.025 },
  ]);
});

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

test("a pattern bound to paper keeps its density on the screen when zooming, one bound to the model its size", () => {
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
  const millimetre = 96 / 25.4;

  // 2 mm on the screen at 50 px per metre.
  expect(viewportContent(host)?.plan?.areas[0].spacings[0]).toBeCloseTo((2 * millimetre) / 50, 9);

  fireEvent.wheel(host, { deltaY: -300, clientX: 400, clientY: 300 });
  fireEvent.pointerMove(host, { clientX: 400, clientY: 300 });

  expect(pixelsPerMetre).toBeGreaterThan(50);
  const areas = viewportContent(host)?.plan?.areas;
  expect(areas?.[0].spacings[0]).toBeCloseTo((2 * millimetre) / pixelsPerMetre, 9);
  expect(areas?.[1].spacings).toEqual([0.1]);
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
  fireEvent.click(host, { clientX: 500, clientY: 297.5 });
  fireEvent.click(host, { clientX: 598, clientY: 301.25 });
  fireEvent.click(host, { clientX: 500, clientY: 150 });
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
  fireEvent.pointerDown(host, { button: 0, buttons: 1, pointerId: 1, clientX: 450, clientY: 125 });
  fireEvent.pointerMove(host, { buttons: 1, pointerId: 1, clientX: 500, clientY: 175 });
  fireEvent.pointerUp(host, { button: 0, pointerId: 1, clientX: 500, clientY: 175 });
  expect(onDrag.mock.calls.at(-1)?.[0].entityIds).toEqual(["wall-002"]);
});
