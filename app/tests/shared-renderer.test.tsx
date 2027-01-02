import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  mockWallMesh,
} from "../src/backend/MockBackendClient";
import {
  ModelViewport,
  modelViewportContent,
  Viewport,
  viewportContent,
  viewportDrawCount,
  type DrawCounts,
  type ViewportOptions,
  type ViewportPlanTriangles,
  type ViewportScene,
} from "../src/viewport";
import { showingMocks } from "./meshSupport";
import { backendTriangles } from "./planAreas";
import { lineMesh, planMesh, planMeshes } from "./planLines";
import { type Copy, renderers, watchCopies } from "./rendererStandIn";

// jsdom kann nicht mit WebGL zeichnen; der Ersatz zählt, wie oft three.js einen Renderer anlegt.
vi.mock("three", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  WebGLRenderer: (await import("./rendererStandIn")).StandInWebGLRenderer,
}));

/*
 * Alle Grundrisse zeichnet ein Renderer (#665, ADR 0024, Seam Viewport): Wer zu einem schon
 * gezeigten Geschoss wechselt, legt weder einen Renderer noch Geometrie neu an. Was eine offene
 * View zeichnet, bleibt; geschlossen gibt sie es frei.
 */

const opened: { viewport: Viewport; host: HTMLElement }[] = [];
/** The triangles the backend gives for the scenes shown, by Plan-Geometrie-Schlüssel. */
const triangles = new Map<string, ViewportPlanTriangles>();
let copies: Copy[] = [];
/** The tabs of the test, open until they are aborted. */
const tabs: AbortController[] = [];

beforeEach(() => {
  vi.stubGlobal("WebGL2RenderingContext", class {});
  renderers.length = 0;
  copies = watchCopies();
});

afterEach(() => {
  [...opened].forEach(leave);
  tabs.splice(0).forEach((tab) => tab.abort());
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function open(options: Partial<ViewportOptions> = {}, size?: { width: number; height: number }) {
  const host = document.createElement("div");
  if (size !== undefined) {
    Object.defineProperty(host, "clientWidth", { value: size.width });
    Object.defineProperty(host, "clientHeight", { value: size.height });
  }
  document.body.append(host);
  const viewport = new Viewport(host, {
    planGeometryOf: (geometryKey) => triangles.get(geometryKey),
    ...options,
  });
  const view = { viewport, host };
  opened.push(view);
  return view;
}

/** A tab, open until it is aborted. */
function openTab(): AbortController {
  const tab = new AbortController();
  tabs.push(tab);
  return tab;
}

/** Takes the view from the page, as another tab in front does. */
function leave(view: { viewport: Viewport; host: HTMLElement }): void {
  opened.splice(
    opened.findIndex(({ viewport }) => viewport === view.viewport),
    1,
  );
  view.viewport.dispose();
  view.host.remove();
}

/** Which of `views` the pictures `taken` went to, by its place. */
const takers = (views: readonly { host: HTMLElement }[], taken: readonly Copy[]): number[] =>
  taken.map(({ to }) => views.findIndex(({ host }) => host.contains(to)));

/** A wall of 4 m along x at `y`, with a solid fill, an outline and a line. */
function scene(id: string, y = 0): ViewportScene {
  const points: [number, number][] = [
    [0, y],
    [4, y],
    [4, y + 0.4],
    [0, y + 0.4],
  ];
  const geometryKey = `${id} ${y}`;
  triangles.set(geometryKey, backendTriangles([points], [points]));
  return {
    cutPolygons: [
      { entityId: id, points, layers: [0], hatchPatternId: "solid", foregroundPen: 1, backgroundPen: 1 },
    ],
    outlines: [{ entityId: id, points, pen: 1, kind: "cut" }],
    lines: [{ entityId: id, points, pen: 1, kind: "contour", layer: null }],
    hatchPatterns: [{ id: "solid", kind: "solid", lines: [], scale: "paper", opacity: 60 }],
    pens: [{ number: 1, color: "#101010", width: 0.5 }],
    planKeys: [{ entityId: id, planKey: `${id} ${y}`, geometryKey }],
  };
}

const EMPTY: ViewportScene = { outlines: [], lines: [], cutPolygons: [] };

/** What was built and written of the plan and of what lies beside it since the last reset. */
function work({ sources }: DrawCounts) {
  const { storey, underlay } = sources;
  return {
    built: storey.built + underlay.built,
    written: storey.written + underlay.written,
    painted: storey.painted + underlay.painted,
  };
}
const NO_WORK = { built: 0, written: 0, painted: 0 };

/** Waits for the next frame, in which the views draw. */
const frame = () => new Promise((resolve) => requestAnimationFrame(() => resolve(undefined)));

const live = () => renderers.filter(({ disposed }) => !disposed);

test("changing between two views shown before makes no renderer and no geometry", () => {
  const [ground, upper] = [openTab(), openTab()];
  const show = (until: AbortSignal, id: string) => {
    const view = open({ keep: () => ({ until }) });
    view.viewport.setScene(scene(id));
    view.viewport.setUnderlay({ outlines: scene("below").outlines, planKeys: scene("below").planKeys });
    return { ...view, count: viewportDrawCount(view.host)! };
  };
  const first = show(ground.signal, "wall-1");
  first.count.reset();
  leave(first);
  const second = show(upper.signal, "wall-2");
  second.count.reset();
  leave(second);

  const again = show(ground.signal, "wall-1");
  expect(viewportContent(again.host)!.objectIds).toEqual(["wall-1"]);
  expect(again.count.read().sources.storey.parts).toBeGreaterThan(0);
  expect(work(again.count.read())).toEqual(NO_WORK);
  leave(again);
  expect(work(show(upper.signal, "wall-2").count.read())).toEqual(NO_WORK);
  expect(renderers).toHaveLength(1);
});

test("a view shown again writes only what changed meanwhile", () => {
  const keep = { until: openTab().signal };
  const before = open({ keep: () => keep });
  before.viewport.setScene(scene("wall-1"));
  viewportDrawCount(before.host)!.reset();
  leave(before);

  const again = open({ keep: () => keep });
  again.viewport.setScene(scene("wall-1", 3));

  // One range in each buffer: background, fill, area to click and lines.
  expect(work(viewportDrawCount(again.host)!.read())).toEqual({ built: 0, written: 4, painted: 0 });
});

test("a view that waits for its scene first shows nothing and still builds nothing anew", () => {
  const keep = { until: openTab().signal };
  const before = open({ keep: () => keep });
  before.viewport.setScene(scene("wall-1"));
  viewportDrawCount(before.host)!.reset();
  leave(before);

  const again = open({ keep: () => keep });
  again.viewport.setScene(EMPTY);
  expect(viewportContent(again.host)!.objectIds).toEqual([]);
  expect(viewportDrawCount(again.host)!.read().sources.storey.parts).toBe(0);
  again.viewport.setScene(scene("wall-1"));

  expect(viewportContent(again.host)!.objectIds).toEqual(["wall-1"]);
  expect(viewportDrawCount(again.host)!.read().sources.storey.parts).toBeGreaterThan(0);
  expect(work(viewportDrawCount(again.host)!.read())).toEqual(NO_WORK);
});

test("a view shown again starts as a new one: nothing of what lay over or beside the plan stays", () => {
  const keep = { until: openTab().signal };
  const before = open({ keep: () => keep });
  before.viewport.setScene(scene("wall-1"));
  before.viewport.setUnderlay({ outlines: scene("below").outlines });
  before.viewport.setHighlighted(new Set(["wall-1"]));
  before.viewport.setGrid({ major: 1, minor: 0.5, angle: 0 });
  before.viewport.setPreview([{ kind: "line", start: { x: 0, y: 0 }, end: { x: 1, y: 1 } }]);
  before.viewport.setView({ centre: { x: 7, y: 7 }, pixelsPerMetre: 200 });
  leave(before);

  const again = open({ keep: () => keep });
  again.viewport.setScene(scene("wall-1"));

  const fresh = open();
  fresh.viewport.setScene(scene("wall-1"));
  expect(viewportContent(again.host)).toEqual(viewportContent(fresh.host));
  const parts = (host: HTMLElement) =>
    Object.values(viewportDrawCount(host)!.read().sources).map(({ parts }) => parts);
  expect(parts(again.host)).toEqual(parts(fresh.host));
});

test("a closed view frees its buffers, the last one the renderer", () => {
  const [ground, upper] = [openTab(), openTab()];
  const show = (until: AbortSignal, id: string) => {
    const view = open({ keep: () => ({ until }) });
    view.viewport.setScene(scene(id));
    return view;
  };
  const buffersOf = (host: HTMLElement) => {
    const meshes = planMeshes(host);
    const freed = { count: 0 };
    meshes.forEach(({ geometry }) =>
      geometry.addEventListener("dispose", () => (freed.count += 1)),
    );
    return { freed, total: meshes.length };
  };
  const first = show(ground.signal, "wall-1");
  const buffers = buffersOf(first.host);
  leave(first);
  // Closed while it is shown, too.
  const second = show(upper.signal, "wall-2");
  const others = buffersOf(second.host);
  expect(buffers.freed.count).toBe(0);

  ground.abort();
  expect(buffers.freed.count).toBe(buffers.total);
  expect(buffers.total).toBeGreaterThan(0);
  expect(live()).toHaveLength(1);

  upper.abort();
  expect(others.freed.count).toBe(0);
  leave(second);
  expect(others.freed.count).toBe(others.total);
  expect(live()).toHaveLength(0);
});

test("two plans side by side are drawn one after the other by one renderer, each into its own canvas", async () => {
  vi.stubGlobal("devicePixelRatio", 1.5);
  const left = open({}, { width: 301, height: 500 });
  const right = open({}, { width: 640, height: 201 });
  left.viewport.setScene(scene("wall-1"));
  right.viewport.setScene(scene("wall-2"));
  await frame();

  const [renderer, ...others] = renderers;
  expect(others).toEqual([]);
  const canvasOf = ({ host }: { host: HTMLElement }) => host.querySelector("canvas")!;
  expect(renderer.drawn.map(({ viewport }) => viewport)).toEqual([
    [0, 0, 301, 500],
    [0, 0, 640, 201],
  ]);
  // The bottom left corner of the canvas they share, which only grows: 301 × 500, then 640 × 500.
  expect(takers([left, right], copies)).toEqual([0, 1]);
  expect(copies.map(({ part }) => part)).toEqual([
    [0, 0, 451, 750],
    [0, 750 - 301, 960, 301],
  ]);
  expect(copies.every(({ from }) => from === renderer.domElement)).toBe(true);
  expect([renderer.domElement.width, renderer.domElement.height]).toEqual([960, 750]);
  expect([canvasOf(left).width, canvasOf(left).height]).toEqual([451, 750]);
  expect([canvasOf(right).width, canvasOf(right).height]).toEqual([960, 301]);

  // Only the one that moves is drawn again.
  right.viewport.centerOn({ x: 1, y: 1 });
  await frame();
  expect(takers([left, right], copies.slice(2))).toEqual([1]);
});

/**
 * Puts the window on a screen with `ratio` pixels per CSS pixel; gives how to change it later. As
 * in a browser, only a media query that matched before or matches now tells of it.
 */
function onScreen(ratio: number): (ratio: number) => void {
  const lists: { readonly ratio: number; readonly list: EventTarget }[] = [];
  const set = (value: number) => vi.stubGlobal("devicePixelRatio", value);
  set(ratio);
  vi.stubGlobal("matchMedia", (query: string) => {
    const list = new EventTarget();
    lists.push({ ratio: Number(/^\(resolution: ([\d.]+)dppx\)$/.exec(query)?.[1]), list });
    return list;
  });
  return (next) => {
    const before = window.devicePixelRatio;
    set(next);
    [...lists]
      .filter(({ ratio }) => (ratio === before) !== (ratio === next))
      .forEach(({ list }) => list.dispatchEvent(new Event("change")));
  };
}

test("on a screen with another scaling all plans are drawn sharply again, each time, and nothing is built", async () => {
  const changeTo = onScreen(1);
  const views = [open(), open({}, { width: 300, height: 200 })];
  views.forEach(({ viewport }, index) => viewport.setScene(scene(`wall-${index}`)));
  await frame();
  const counts = views.map(({ host }) => viewportDrawCount(host)!);
  const devicePixels = () =>
    views.map(({ host }) => lineMesh(host).material.uniforms.devicePixel.value as number);
  const before = devicePixels();
  const [renderer] = renderers;

  // There and back: the first change must not be the only one noticed.
  for (const ratio of [2, 1.25, 1]) {
    const drawn = copies.length;
    counts.forEach((count) => count.reset());
    changeTo(ratio);
    await frame();

    expect(takers(views, copies.slice(drawn))).toEqual([0, 1]);
    expect(copies.slice(drawn).map(({ part }) => part.slice(2))).toEqual([
      [800 * ratio, 600 * ratio],
      [300 * ratio, 200 * ratio],
    ]);
    expect([renderer.domElement.width, renderer.domElement.height]).toEqual([
      800 * ratio,
      600 * ratio,
    ]);
    devicePixels().forEach((value, index) => expect(value).toBeCloseTo(before[index] / ratio, 9));
    counts.forEach((count) => {
      const read = count.read();
      expect(work(read)).toEqual(NO_WORK);
      expect(Object.values(read.sources).every(({ built }) => built === 0)).toBe(true);
    });
  }
  expect(renderers).toHaveLength(1);

  // One that is gone draws no more.
  leave(views[0]);
  const drawn = copies.length;
  changeTo(2);
  await frame();
  expect(copies).toHaveLength(drawn + 1);
});

test("the lines beside the scene are one pixel of the screen wide, those of the scene at least one CSS pixel, on every scaling (#664)", () => {
  const changeTo = onScreen(1.5);
  const { viewport, host } = open();
  viewport.setUnderlay(scene("wall-below"));
  viewport.setScene(scene("wall-above"));
  /** The least width of a line of `source`, in CSS pixels. */
  const thinnest = (source?: "underlay") =>
    (planMesh(host, "lines", source).material.uniforms.pixel.value as number) *
    viewportContent(host)!.pixelsPerMetre;

  for (const ratio of [1.5, 2, 1]) {
    changeTo(ratio);

    expect(thinnest("underlay"), `scaling ${ratio}`).toBeCloseTo(1 / ratio, 9);
    expect(thinnest(), `scaling ${ratio}`).toBeCloseTo(1, 9);
  }
});

test("on a screen with another scaling the 3D view is drawn sharply again, and nothing is built", async () => {
  const changeTo = onScreen(1);
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = showingMocks((geometryOf) => new ModelViewport(host, { geometryOf }));
  viewport.setScene({
    meshes: [mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })],
    surfaces: [],
  });
  await frame();
  const [renderer] = renderers;
  const { built } = modelViewportContent(host)!.resources;
  expect(built).toBe(1);

  for (const ratio of [2, 1.25]) {
    const drawn = renderer.drawn.length;
    changeTo(ratio);
    await frame();

    expect([renderer.domElement.width, renderer.domElement.height]).toEqual([
      800 * ratio,
      600 * ratio,
    ]);
    expect(renderer.drawn).toHaveLength(drawn + 1);
    expect(modelViewportContent(host)!.resources.built).toBe(built);
  }
  expect(renderers).toHaveLength(1);

  viewport.dispose();
  host.remove();
  const drawn = renderer.drawn.length;
  changeTo(1);
  await frame();
  expect(renderer.drawn).toHaveLength(drawn);
});

test("while the context is lost the views keep their picture; once it is back all are drawn anew", async () => {
  const views = [open(), open()];
  views.forEach(({ viewport }, index) => viewport.setScene(scene(`wall-${index}`)));
  await frame();
  const [renderer] = renderers;
  const drawn = copies.length;

  renderer.lost = true;
  renderer.domElement.dispatchEvent(new Event("webglcontextlost", { cancelable: true }));
  views[0].viewport.centerOn({ x: 2, y: 2 });
  await frame();
  expect(copies).toHaveLength(drawn);

  renderer.lost = false;
  const samples = renderer.samples;
  renderer.domElement.dispatchEvent(new Event("webglcontextrestored"));
  // The extension belongs to the context and is asked for again before the first picture.
  expect(renderer.samples).toBe(samples + 1);
  await frame();
  expect(takers(views, copies.slice(drawn))).toEqual([0, 1]);
  expect(renderers).toHaveLength(1);
});

test("a context that does not come back is said in the view, which offers to start the drawing anew", () => {
  vi.useFakeTimers();
  const onPick = vi.fn();
  const { host, viewport } = open({ onPick });
  viewport.setScene(scene("wall-1"));
  vi.advanceTimersByTime(100);
  const [first] = renderers;
  first.lost = true;
  first.domElement.dispatchEvent(new Event("webglcontextlost", { cancelable: true }));
  expect(within(host).queryByRole("alert")).toBeNull();

  vi.advanceTimersByTime(10_000);
  expect(within(host).getByRole("alert")).toHaveTextContent("letzte Bild");
  // One opened meanwhile says so, too.
  const later = open();
  expect(within(later.host).getByRole("alert")).toBeInTheDocument();
  const drawn = copies.length;
  fireEvent.click(within(host).getByRole("button", { name: "Neu zeichnen" }));
  vi.advanceTimersByTime(100);

  expect(within(host).queryByRole("alert")).toBeNull();
  expect(within(later.host).queryByRole("alert")).toBeNull();
  expect(renderers).toHaveLength(2);
  expect(first.disposed).toBe(true);
  expect(copies.length).toBeGreaterThan(drawn);
  expect(copies.at(-1)!.from).toBe(renderers[1].domElement);
  // The button is none of the plan.
  expect(onPick).not.toHaveBeenCalled();
});

test("a context that comes back in time says nothing", () => {
  vi.useFakeTimers();
  const { host } = open();
  const [renderer] = renderers;
  renderer.domElement.dispatchEvent(new Event("webglcontextlost", { cancelable: true }));
  vi.advanceTimersByTime(500);
  renderer.domElement.dispatchEvent(new Event("webglcontextrestored"));
  vi.advanceTimersByTime(60_000);

  expect(within(host).queryByRole("alert")).toBeNull();
});

test("without a renderer a view builds and keeps its buffers just the same", () => {
  const keep = { until: openTab().signal };
  const before = open({ renderer: "none", keep: () => keep });
  before.viewport.setScene(scene("wall-1"));
  viewportDrawCount(before.host)!.reset();
  leave(before);
  const again = open({ renderer: "none", keep: () => keep });
  again.viewport.setScene(scene("wall-1"));

  expect(work(viewportDrawCount(again.host)!.read())).toEqual(NO_WORK);
  expect(renderers).toHaveLength(0);
});

const FOLDER = "C:\\Projekte\\Musterhaus";

/** Musterhaus with a wall on each of its two Storeys, opened from the start screen. */
async function openMusterhaus(): Promise<void> {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
    { id: "storey-001", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  project.scenes = project.storeys.map(({ id }, index) =>
    mockStoreyScene(id, [
      { entityId: `wall-00${index + 1}`, start: { x: 0, y: 0 }, end: { x: 5 + 5 * index, y: 0 } },
    ]),
  );
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
}

const planOf = (storey: string) => screen.findByRole("img", { name: `Grundriss ${storey}` });

const goTo = (storey: string) =>
  fireEvent.click(
    within(screen.getByRole("navigation", { name: "Geschoss wechseln" })).getByRole("button", {
      name: storey,
    }),
  );

test("changing the Storey in the app and back makes no renderer and no geometry, and shows the plan as before", async () => {
  await openMusterhaus();
  const ground = await planOf("Erdgeschoss");
  const shown = viewportContent(ground)!;
  viewportDrawCount(ground)!.reset();
  goTo("Obergeschoss");
  const upper = await planOf("Obergeschoss");
  expect(viewportContent(upper)!.objectIds).toEqual(["wall-002"]);
  viewportDrawCount(upper)!.reset();

  goTo("Erdgeschoss");
  const back = await planOf("Erdgeschoss");
  expect(work(viewportDrawCount(back)!.read())).toEqual(NO_WORK);
  expect(viewportContent(back)).toEqual(shown);
  goTo("Obergeschoss");
  expect(work(viewportDrawCount(await planOf("Obergeschoss"))!.read())).toEqual(NO_WORK);
  expect(renderers).toHaveLength(1);
});

test("a tab closed with its × frees what its plan drew", async () => {
  await openMusterhaus();
  const freed = vi.fn();
  planMeshes(await planOf("Erdgeschoss")).forEach(({ geometry }) =>
    geometry.addEventListener("dispose", freed),
  );
  goTo("Obergeschoss");
  await planOf("Obergeschoss");
  expect(freed).not.toHaveBeenCalled();

  fireEvent.click(screen.getByRole("button", { name: /^Grundriss Erdgeschoss.* schließen$/ }));

  expect(freed).toHaveBeenCalled();
  expect(live()).toHaveLength(1);
});
