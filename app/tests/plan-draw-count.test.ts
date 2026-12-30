import { fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { Viewport, viewportDrawCount, type ViewportScene } from "../src/viewport";

/*
 * Was der Grundriss zeichnet und neu baut (#658, Seam C): Zähler für Teile und Draw Calls je
 * Quelle und Rolle und für neu gebaute Geometrien. Die Zahlen halten den Stand vor M29 fest: ein
 * Teil je Fläche und Linie, und jedes davon zeichnet three.js zweimal, weil sein Material
 * durchsichtig und zweiseitig ist. Die Tickets von M29 verschärfen sie.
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

/** Zooms closer with the wheel and waits until the plan is drawn for the new scale. */
function zoom(host: HTMLElement) {
  fireEvent.wheel(host, { deltaY: -100, clientX: 400, clientY: 300 });
  vi.advanceTimersByTime(1000);
}

test("the parts and draw calls of the storey are counted by role", () => {
  const { sources, roles } = openPlan().count.read();

  expect(sources.storey).toMatchObject({ parts: 8, calls: 16 });
  expect(roles).toMatchObject({
    fill: { parts: 3, calls: 6 },
    pick: { parts: 2, calls: 4 },
    line: { parts: 3, calls: 6 },
    // The outlines the preview moves are built, but not drawn.
    outline: { parts: 0, calls: 0, built: 2 },
  });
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
  expect(count.read()).toMatchObject({ callsInView: 16, rendererCalls: null });

  // 16 × 12 m around (2, 50): both walls are far below.
  viewport.setView({ centre: { x: 2, y: 50 }, pixelsPerMetre: 50 });
  const { sources, callsInView } = count.read();
  expect(callsInView).toBe(0);
  expect(sources.storey.calls).toBe(16);
});

test("zooming builds the lines whose width is a fixed number of pixels, and nothing else", () => {
  const { host, count } = openPlan();
  count.reset();
  expect(count.read().sources.storey.built).toBe(0);

  zoom(host);
  expect(count.read().roles).toMatchObject({
    fill: { built: 0 },
    pick: { built: 0 },
    line: { built: 1 },
  });

  // What was built and thrown away in between counts too.
  zoom(host);
  zoom(host);
  expect(count.read().roles.line?.built).toBe(3);
});

test("zooming with thin lines builds every line and hatch", () => {
  const { viewport, host, count } = openPlan();
  viewport.setLineWeight("thin");
  count.reset();

  zoom(host);

  expect(count.read().roles).toMatchObject({
    fill: { built: 1 },
    pick: { built: 0 },
    line: { built: 3 },
  });
});

test("a changed component is built with all its parts, the others are not", () => {
  const { viewport, count } = openPlan();
  count.reset();

  viewport.setScene(scene(3));

  // Its fill, the area a click hits, the outline the preview moves and its line.
  expect(count.read().sources.storey).toMatchObject({ parts: 8, built: 4 });
});

test("the Compare Mode builds nothing of the storey, another paper scale its hatches and widths", () => {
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
    storey: { built: 0 },
    comparison: { parts: 1, calls: 1, built: 1 },
  });

  count.reset();
  viewport.setPaperScale(200);
  expect(count.read().roles).toMatchObject({
    fill: { built: 1 },
    pick: { built: 0 },
    // The one thinner than a pixel stays as wide as that.
    line: { built: 2 },
  });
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
