import { fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { Viewport, viewportDrawCount, type ViewportScene } from "../src/viewport";

/*
 * Was der Grundriss zeichnet und neu baut (#658, Seam C): Zähler für Teile und Draw Calls je
 * Quelle und Rolle und für neu gebaute Geometrien. Alles einer Rolle ist ein Teil und ein Draw Call
 * (#660, #661, #663): Hintergründe, Vollflächen und Schraffuren, Linien, dazu für die Auswahl ihre
 * Flächen und ihre Linien. Mehr als zehn Draw Calls braucht kein Geschoss.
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

/** A viewport of 800 × 600 px at 50 px per metre with `scene`, and what it counts. */
function openPlan(shown: ViewportScene = scene()) {
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = new Viewport(host, { renderer: "none", geometryOf: () => undefined });
  opened.push({ viewport, host });
  viewport.setScene(shown);
  return { viewport, host, count: viewportDrawCount(host)! };
}

/** The outline of a wall of 4 m along x at `y`. */
const outlineAt = (y: number): [number, number][] => [
  [0, y - 0.2],
  [4, y - 0.2],
  [4, y + 0.2],
  [0, y + 0.2],
];

/**
 * Two walls. wall-1: a hatch on a background, an outline, a line in the wide pen 1 and one in the
 * pen 2, which is thinner than a pixel at every zoom of the tests. wall-2: a solid fill without a
 * background, an outline and a line in pen 1; it lies at `y`.
 */
function scene(y = 2): ViewportScene {
  const plan = (entityId: string, at: number) => ({ entityId, points: outlineAt(at) });
  return {
    meshes: [],
    cutPolygons: [
      { ...plan("wall-1", 0), layers: [0], hatchPatternId: "lines", foregroundPen: 1, backgroundPen: 3 },
      { ...plan("wall-2", y), layers: [0], hatchPatternId: "solid", foregroundPen: 1, backgroundPen: null },
    ],
    outlines: [
      { ...plan("wall-1", 0), pen: 1, kind: "cut" },
      { ...plan("wall-2", y), pen: 1, kind: "cut" },
    ],
    lines: [
      { ...plan("wall-1", 0), pen: 1, kind: "contour", layer: null },
      { ...plan("wall-1", 0), pen: 2, kind: "boundary", layer: 0 },
      { ...plan("wall-2", y), pen: 1, kind: "contour", layer: null },
    ],
    hatchPatterns: [
      { id: "solid", kind: "solid", lines: [], scale: "paper", opacity: 60 },
      {
        id: "lines",
        kind: "lines",
        lines: [{ angle: 45, spacing: 3, offset: 0 }],
        scale: "paper",
        opacity: 100,
      },
    ],
    // On paper at 1:100: 0.5 mm are 5 cm, 0.001 mm are 0.1 mm.
    pens: [
      { number: 1, color: "#101010", width: 0.5 },
      { number: 2, color: "#336699", width: 0.001 },
      { number: 3, color: "#ffffff", width: 0.1 },
    ],
    planKeys: [
      { entityId: "wall-1", planKey: "wall-1" },
      { entityId: "wall-2", planKey: `wall-2 ${y}` },
    ],
  };
}

/** Zooms closer with the wheel and waits longer than anything could still draw. */
function zoom(host: HTMLElement) {
  fireEvent.wheel(host, { deltaY: -100, clientX: 400, clientY: 300 });
  vi.advanceTimersByTime(1000);
}

test("the parts and draw calls of the storey are counted by role", () => {
  const { sources, roles } = openPlan().count.read();

  expect(sources.storey).toMatchObject({ parts: 3, calls: 3 });
  expect(roles).toMatchObject({
    background: { parts: 1, calls: 1 },
    // The hatch and the solid fill together.
    fill: { parts: 1, calls: 1 },
    line: { parts: 1, calls: 1 },
    // The areas a click hits are in a buffer, but only drawn where they are highlighted.
    pick: { parts: 0, calls: 0, built: 1 },
    highlight: { parts: 0, calls: 0 },
  });
});

/**
 * A storey of `count` components, four in a group: a wall of three layers with solid fills and
 * hatches on backgrounds, a door leaf of lines alone, a slab of an outline and a dashed line, and a
 * wall of one layer without a background.
 */
function storeyOf(count: number): ViewportScene {
  const patterns = ["solid", "lines"];
  const cutPolygons: NonNullable<ViewportScene["cutPolygons"]>[number][] = [];
  const outlines: NonNullable<ViewportScene["outlines"]>[number][] = [];
  const lines: NonNullable<ViewportScene["lines"]>[number][] = [];
  for (let index = 0; index < count; index += 1) {
    const entityId = `component-${index}`;
    const [x, y] = [(index % 20) * 5, Math.floor(index / 20)];
    const rectangle = (bottom: number, top: number): [number, number][] => [
      [x, y + bottom],
      [x + 4, y + bottom],
      [x + 4, y + top],
      [x, y + top],
    ];
    const layers = [3, 0, 0, 1][index % 4];
    for (let layer = 0; layer < layers; layer += 1) {
      cutPolygons.push({
        entityId,
        layers: [layer],
        points: rectangle(layer / 10, (layer + 1) / 10),
        hatchPatternId: patterns[(index + layer) % 2],
        foregroundPen: 1 + (layer % 2),
        backgroundPen: layers > 1 ? 3 : null,
      });
    }
    const points = rectangle(0, 0.3);
    outlines.push({ entityId, points, pen: 1, kind: "cut" });
    lines.push(
      { entityId, points: [...points, points[0]], pen: 1, kind: "contour", layer: null },
      {
        entityId,
        points: points.slice(0, 2),
        pen: 2,
        kind: "symbol",
        layer: null,
        lineType: index % 4 === 2 ? "dashed" : null,
      },
    );
  }
  const { hatchPatterns, pens } = scene();
  return {
    meshes: [],
    cutPolygons,
    outlines,
    lines,
    hatchPatterns,
    pens,
    lineTypes: [{ id: "dashed", kind: "dashed", dashes: [{ dash: 3, gap: 2 }], scale: "paper" }],
  };
}

test("however large a storey is, it takes at most ten draw calls, with everything highlighted too, and nothing is drawn twice", () => {
  const callsOf = (size: number) => {
    const shown = storeyOf(size);
    const { viewport, count } = openPlan(shown);
    const plain = count.read().sources.storey;
    viewport.setHighlighted(new Set(shown.outlines!.map(({ entityId }) => entityId)));
    const highlighted = count.read().sources.storey;
    for (const { parts, calls } of [plain, highlighted]) {
      expect(calls).toBeLessThanOrEqual(10);
      expect(calls).toBe(parts);
    }
    return [plain.calls, highlighted.calls];
  };

  expect(callsOf(4)).toEqual([3, 5]);
  expect(callsOf(400)).toEqual([3, 5]);
});

test("the grid, the underlay, an overlaid branch, marks, a preview and the reference lines do not count to the storey", () => {
  const { viewport, count } = openPlan();
  const storey = count.read().sources.storey;
  const outlines = [{ entityId: "below", points: outlineAt(1), pen: 1, kind: "cut" as const }];
  const colours = { unchanged: "#888888", deleted: "#aa0000", added: "#00aa00", changed: "#0000aa" };

  viewport.setGrid({ major: 1, minor: 0.5, angle: 0 });
  viewport.setUnderlay({ meshes: [], outlines });
  viewport.setOverlays([{ id: "variant", colour: "#ff0000", meshes: [], outlines }]);
  viewport.setMarks({
    marks: [{ entityId: "below", change: "created", confirmed: false }],
    meshes: [],
    outlines,
    colours,
  });
  viewport.setPreview([{ kind: "line", start: { x: 0, y: 0 }, end: { x: 1, y: 1 } }]);

  const { sources } = count.read();
  expect(sources.storey).toEqual(storey);
  expect(sources).toMatchObject({
    grid: { parts: 2, calls: 2 },
    underlay: { parts: 1, calls: 1 },
    overlays: { parts: 1, calls: 1 },
    marks: { parts: 1, calls: 1 },
    preview: { parts: 1, calls: 1 },
    comparison: { parts: 0, calls: 0 },
    proposed: { parts: 0, calls: 0 },
    referenceLines: { parts: 0, calls: 0 },
  });
});

test("the calls expected of the renderer leave out what lies outside the view; without WebGL there are none of its own", () => {
  const { viewport, count } = openPlan();
  viewport.setUnderlay({
    meshes: [],
    outlines: [{ entityId: "below", points: outlineAt(1), pen: 1, kind: "cut" }],
  });
  expect(count.read()).toMatchObject({ callsInView: 4, rendererCalls: null });

  // 16 × 12 m around (2, 50): both walls and the underlay are far below.
  viewport.setView({ centre: { x: 2, y: 50 }, pixelsPerMetre: 50 });
  const { sources, callsInView } = count.read();
  // Each part of the storey is as large as the plan, which is always drawn.
  expect(callsInView).toBe(3);
  expect(sources.storey.calls).toBe(3);
});

test.each(["pen", "thin"] as const)(
  "zooming builds and writes nothing, whatever the width of the lines (%s)",
  (lineWeight) => {
    const { viewport, host, count } = openPlan();
    viewport.setLineWeight(lineWeight);
    count.reset();
    expect(count.read().sources.storey.built).toBe(0);

    zoom(host);
    zoom(host);

    expect(count.read().sources.storey).toMatchObject({ built: 0, written: 0, painted: 0 });
  },
);

test("a changed component is written into the buffer of each role, the others are not, and nothing is built", () => {
  const { viewport, count } = openPlan();
  count.reset();

  viewport.setScene(scene(3));

  // Its fill, its line and the area a click hits; it has no background.
  expect(count.read().sources.storey).toMatchObject({ parts: 3, built: 0, written: 3 });
});

test("neither the Compare Mode nor another paper scale builds anything of the storey", () => {
  const { viewport, count } = openPlan();
  count.reset();

  viewport.setComparison({
    colours: { unchanged: "#888888", deleted: "#aa0000", added: "#00aa00", changed: "#0000aa" },
    changedAsOverlay: true,
    marks: [{ entityId: "wall-1", change: "changed" }],
    baseMeshes: [],
    baseOutlines: [{ entityId: "wall-1", points: outlineAt(0) }],
  });
  expect(count.read().sources).toMatchObject({
    // The look of the lines and of the fills of both walls.
    storey: { built: 0, written: 0, painted: 4 },
    comparison: { parts: 1, calls: 1, built: 1 },
  });

  count.reset();
  viewport.setPaperScale(200);
  expect(count.read().sources.storey).toMatchObject({ built: 0, written: 0, painted: 0 });
});

test("the desktop app started with FORMWERK_PROFILE=1 has the counter on the window", async () => {
  expect(window.__FORMWERK_DRAW_COUNT__).toBeUndefined();
  vi.resetModules();
  window.__FORMWERK_PROFILE__ = true;
  try {
    const profiled = await import("../src/viewport");
    expect(window.__FORMWERK_DRAW_COUNT__).toBeDefined();
    expect(window.__FORMWERK_DRAW_COUNT__).toBe(profiled.viewportDrawCount);
  } finally {
    delete window.__FORMWERK_PROFILE__;
    delete window.__FORMWERK_DRAW_COUNT__;
  }
});
