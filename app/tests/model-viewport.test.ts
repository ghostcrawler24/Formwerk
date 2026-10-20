import { fireEvent } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { mockWallMesh } from "../src/backend/MockBackendClient";
import {
  MODEL_DEFAULT_COLOR,
  ModelViewport,
  modelViewportContent,
  type ModelViewportOptions,
} from "../src/viewport";

const opened: { viewport: ModelViewport; host: HTMLElement }[] = [];

afterEach(() => {
  for (const { viewport, host } of opened.splice(0)) {
    viewport.dispose();
    host.remove();
  }
});

/**
 * A 3D viewport of 800 × 600 px with the renderer switched off: jsdom has neither WebGL nor
 * a layout, so the test gives the element its size.
 */
function openViewport(options: Omit<ModelViewportOptions, "renderer"> = {}): {
  viewport: ModelViewport;
  host: HTMLElement;
} {
  const host = document.createElement("div");
  Object.defineProperty(host, "clientWidth", { value: 800 });
  Object.defineProperty(host, "clientHeight", { value: 600 });
  document.body.append(host);
  const viewport = new ModelViewport(host, { ...options, renderer: "none" });
  opened.push({ viewport, host });
  return { viewport, host };
}

/** Wall-001 of 4 m along x, two layers; wall-002 one storey up, of one layer without Surface. */
function twoStoreys() {
  const start = { x: 0, y: 0 };
  const end = { x: 4, y: 0 };
  return {
    meshes: [
      {
        ...mockWallMesh("wall-001", start, end, { thickness: 0.12, referenceSide: "right" }),
        layerIndex: 0,
        surfaceId: "surface-plaster",
      },
      {
        ...mockWallMesh("wall-001", start, end, { thickness: 0.12, referenceSide: "left" }),
        layerIndex: 1,
        surfaceId: "surface-concrete",
      },
      mockWallMesh("wall-002", start, end, { elevation: 3 }),
    ],
    surfaces: [
      { id: "surface-plaster", color: "#f5f5f0" },
      { id: "surface-concrete", color: "#a6a6a6" },
    ],
  };
}

/** The distance of the camera from the point it looks at. */
function distance(host: HTMLElement): number {
  const camera = modelViewportContent(host)!.camera;
  return Math.hypot(...camera.position.map((value, axis) => value - camera.target[axis]!));
}

test("the 3D view shows every component once, each layer in the colour of its Surface, a layer without one in the default colour", () => {
  const { viewport, host } = openViewport();

  viewport.setScene(twoStoreys());

  const content = modelViewportContent(host);
  expect(content?.projection).toBe("perspective");
  expect(content?.objectIds).toEqual(["wall-001", "wall-002"]);
  expect(content?.layers).toEqual([
    { entityId: "wall-001", layerIndex: 0, color: "#f5f5f0" },
    { entityId: "wall-001", layerIndex: 1, color: "#a6a6a6" },
    { entityId: "wall-002", layerIndex: 0, color: MODEL_DEFAULT_COLOR },
  ]);
});

test("after showAll the camera looks from above at the middle of the scene, and a click there picks the component", () => {
  const onPick = vi.fn();
  const { viewport, host } = openViewport({ onPick });
  viewport.setScene({ meshes: [mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })], surfaces: [] });

  viewport.showAll();

  const camera = modelViewportContent(host)!.camera;
  expect(camera.target.map((value) => Math.round(value * 100) / 100)).toEqual([2, 0, 1.4]);
  expect(camera.position[2]).toBeGreaterThan(1.4);
  fireEvent.click(host, { button: 0, clientX: 400, clientY: 300 });
  expect(onPick).toHaveBeenLastCalledWith("wall-001", { shift: false });
  fireEvent.click(host, { button: 0, clientX: 5, clientY: 5, shiftKey: true });
  expect(onPick).toHaveBeenLastCalledWith(null, { shift: true });
});

test("a drag with the primary button orbits around the target, the middle button moves the view, the wheel zooms; none of them picks", () => {
  const onPick = vi.fn();
  const { viewport, host } = openViewport({ onPick });
  viewport.setScene({ meshes: [mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })], surfaces: [] });
  viewport.showAll();
  const before = modelViewportContent(host)!.camera;
  const away = distance(host);

  fireEvent.pointerDown(host, { button: 0, buttons: 1, pointerId: 1, clientX: 400, clientY: 300 });
  fireEvent.pointerMove(host, { buttons: 1, pointerId: 1, clientX: 500, clientY: 280 });
  fireEvent.pointerUp(host, { button: 0, pointerId: 1, clientX: 500, clientY: 280 });
  fireEvent.click(host, { button: 0, clientX: 500, clientY: 280 });

  const orbited = modelViewportContent(host)!.camera;
  expect(orbited.target).toEqual(before.target);
  expect(orbited.position).not.toEqual(before.position);
  expect(distance(host)).toBeCloseTo(away, 6);
  expect(onPick).not.toHaveBeenCalled();

  fireEvent.pointerDown(host, { button: 1, buttons: 4, pointerId: 2, clientX: 400, clientY: 300 });
  fireEvent.pointerMove(host, { buttons: 4, pointerId: 2, clientX: 300, clientY: 300 });
  fireEvent.pointerUp(host, { button: 1, pointerId: 2, clientX: 300, clientY: 300 });
  expect(modelViewportContent(host)!.camera.target).not.toEqual(orbited.target);
  expect(distance(host)).toBeCloseTo(away, 6);

  fireEvent.wheel(host, { deltaY: -100, clientX: 400, clientY: 300 });
  expect(distance(host)).toBeLessThan(away);
  expect(onPick).not.toHaveBeenCalled();
});

test("a double click on a component reports it to open its settings; beside every component, nothing", () => {
  const onOpen = vi.fn();
  const { viewport, host } = openViewport({ onOpen });
  viewport.setScene({ meshes: [mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })], surfaces: [] });
  viewport.showAll();

  fireEvent.doubleClick(host, { button: 0, clientX: 400, clientY: 300 });
  fireEvent.doubleClick(host, { button: 0, clientX: 5, clientY: 5 });

  expect(onOpen.mock.calls).toEqual([["wall-001"]]);
});

test("the highlighted IDs are in its data, as far as it shows them, also after a new scene", () => {
  const { viewport, host } = openViewport();
  viewport.setScene(twoStoreys());

  viewport.setHighlighted(new Set(["wall-002", "wall-009"]));
  expect(modelViewportContent(host)?.highlightedIds).toEqual(["wall-002"]);

  viewport.setScene({ meshes: twoStoreys().meshes.slice(0, 2), surfaces: [] });
  expect(modelViewportContent(host)?.highlightedIds).toEqual([]);
  viewport.setHighlighted(new Set(["wall-001"]));
  expect(modelViewportContent(host)?.highlightedIds).toEqual(["wall-001"]);
});
