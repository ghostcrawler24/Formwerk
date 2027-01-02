import { fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { mockWallMesh } from "../src/backend/MockBackendClient";
import { Viewport, type ViewportCamera } from "../src/viewport";
import { showingMocks } from "./meshSupport";

// Der Ausschnitt der Saved View am Viewport (#584): Mittelpunkt und Breite in Metern, ganz zu
// sehen in jeder Fenstergröße, bis jemand zoomt oder verschiebt.

const REGION = { centre: { x: 2, y: 1 }, width: 8 };

/** The size every element has; {@link resize} changes it. */
let size = { width: 800, height: 600 };
let resized: (() => void)[] = [];
const opened: { viewport: Viewport; host: HTMLElement }[] = [];

beforeEach(() => {
  size = { width: 800, height: 600 };
  resized = [];
  vi.spyOn(Element.prototype, "clientWidth", "get").mockImplementation(() => size.width);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockImplementation(() => size.height);
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(callback: () => void) {
        resized.push(callback);
      }
      observe() {}
      disconnect() {}
    },
  );
});

afterEach(() => {
  for (const { viewport, host } of opened.splice(0)) {
    viewport.dispose();
    host.remove();
  }
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

/** Gives the window another size. */
function resize(width: number, height: number): void {
  size = { width, height };
  resized.forEach((callback) => callback());
}

/** A viewport with a wall of 4 m that shows {@link REGION}. */
function openRegion(onView?: (view: ViewportCamera) => void): {
  viewport: Viewport;
  host: HTMLElement;
} {
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = showingMocks(
    (geometryOf) => new Viewport(host, { renderer: "none", onView, geometryOf }),
  );
  opened.push({ viewport, host });
  viewport.setScene({
    meshes: [mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })],
  });
  viewport.showRegion(REGION);
  return { viewport, host };
}

/** The point in the middle and the width of what `viewport` shows, in metres. */
function shown(viewport: Viewport) {
  const { centre, pixelsPerMetre } = viewport.content();
  return { centre, width: size.width / pixelsPerMetre };
}

test.each([
  { width: 800, height: 600 },
  { width: 320, height: 900 },
])(
  "a region fills the width of a window of $width × $height px, its centre in the middle",
  (window) => {
    size = window;

    const { viewport } = openRegion();

    expect(shown(viewport)).toEqual(REGION);
    expect(viewport.region()).toEqual(REGION);
  },
);

test("another size of the window keeps the region, until the view is zoomed; then the scale stays", () => {
  const { viewport, host } = openRegion();

  resize(400, 600);
  expect(shown(viewport)).toEqual(REGION);

  fireEvent.wheel(host, { deltaY: -300, clientX: 200, clientY: 300 });
  const { pixelsPerMetre } = viewport.content();
  expect(pixelsPerMetre).toBeGreaterThan(50);
  resize(800, 600);
  expect(viewport.content().pixelsPerMetre).toBe(pixelsPerMetre);
  expect(viewport.region()?.width).toBeCloseTo(800 / pixelsPerMetre, 9);
});

test("a region waits for an element without a size, also after a new scene", () => {
  size = { width: 0, height: 0 };
  const { viewport } = openRegion();
  viewport.setScene({
    meshes: [mockWallMesh("wall-002", { x: 0, y: 3 }, { x: 4, y: 3 })],
  });

  resize(1000, 500);

  expect(shown(viewport)).toEqual(REGION);
});

test("the view reports what it shows for a region, e.g. to the bubbles of the comments, and „Alles zeigen“ leaves it", () => {
  const onView = vi.fn();
  const { viewport } = openRegion(onView);
  expect(onView).toHaveBeenLastCalledWith({
    centre: REGION.centre,
    pixelsPerMetre: 100,
  });

  viewport.showAll();
  const all = shown(viewport);

  expect(all.centre).toEqual({ x: 2, y: 0 });
  expect(viewport.region()?.width).toBeCloseTo(all.width, 9);
});

test("a view without a size shows no region", () => {
  size = { width: 0, height: 0 };
  const host = document.createElement("div");
  const viewport = new Viewport(host, { renderer: "none", geometryOf: () => undefined });
  opened.push({ viewport, host });

  expect(viewport.region()).toBeNull();
});
