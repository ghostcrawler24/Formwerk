import { fireEvent } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import type { SceneMesh, SceneMeshPart } from "../src/backend/BackendClient";
import { meshesFromBytes } from "../src/backend/MeshBytes";
import { mockStoreyScene, mockWallMesh } from "../src/backend/MockBackendClient";
import { type MockMesh, MockMeshes } from "../src/backend/mock/Meshes";
import {
  type ModelScene,
  ModelViewport,
  modelViewportContent,
  type ModelViewportOptions,
  Viewport,
  viewportContent,
  type ViewportOptions,
} from "../src/viewport";

/*
 * Geförderte Details in den Views (#646, ADR 0022): Das Mesh des Fensters bleibt eines, und
 * `parts` sagt, welche seiner Flächengruppen einem `part` gehören. In 3D wird das Detail für sich
 * getroffen, hervorgehoben, gezeigt und gefärbt; der Grundriss kennt nur das Fenster.
 */

const COLOURS = { unchanged: "#444444", deleted: "#ff8800", added: "#0a64ff", changed: "#8800ff" };

/** The colour of the highlight without a style sheet. */
const HIGHLIGHT = "#8ab8f0";

const SURFACES = [
  { id: "surface-wood", color: "#aa7744" },
  { id: "surface-glass", color: "#cceeff" },
];

/** The frame of window-001 as part-001. */
const FRAME: SceneMeshPart = {
  entityId: "part-001",
  groups: ["frame", "sash"],
  aiAccess: "free",
};

/** window-001 along x: the frame from 0 m to 2 m, the glass from 2 m to 4 m. */
function windowMesh(parts?: SceneMeshPart[]): MockMesh {
  const frame = mockWallMesh("window-001", { x: 0, y: 0 }, { x: 2, y: 0 });
  const glass = mockWallMesh("window-001", { x: 2, y: 0 }, { x: 4, y: 0 });
  const first = frame.positions.length / 3;
  const count = frame.indices.length;
  return {
    ...frame,
    meshKey: "mesh-window-001",
    positions: [...frame.positions, ...glass.positions],
    normals: [...frame.normals, ...glass.normals],
    indices: [...frame.indices, ...glass.indices.map((index) => index + first)],
    groups: [
      { name: "frame", start: 0, count, surfaceId: "surface-wood" },
      { name: "glass", start: count, count: glass.indices.length, surfaceId: "surface-glass" },
    ],
    ...(parts === undefined ? {} : { parts }),
  };
}

const WALL: MockMesh = {
  ...mockWallMesh("wall-001", { x: 0, y: 5 }, { x: 4, y: 5 }),
  meshKey: "mesh-wall-001",
};

const known = new MockMeshes();
[windowMesh(), WALL].forEach((mesh) => known.hold(mesh));

/** The geometry of the meshes of the tests, by Mesh Key, as the mesh store of the UI has it. */
function geometryOf(meshKey: string) {
  return meshesFromBytes(known.bytes([meshKey])).meshes.get(meshKey);
}

const opened: { viewport: ModelViewport | Viewport; host: HTMLElement }[] = [];

afterEach(() => {
  for (const { viewport, host } of opened.splice(0)) {
    viewport.dispose();
    host.remove();
  }
});

/** A 3D viewport on `meshes` that looks along y at the middle of the window. */
function openModel(
  meshes: readonly SceneMesh[] = [windowMesh([FRAME]), WALL],
  options: Omit<ModelViewportOptions, "renderer" | "geometryOf"> = {},
): { viewport: ModelViewport; host: HTMLElement } {
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = new ModelViewport(host, { geometryOf, ...options, renderer: "none" });
  opened.push({ viewport, host });
  viewport.setScene({ meshes, surfaces: SURFACES } satisfies ModelScene);
  viewport.setCamera({ target: [2, 0, 1.4], distance: 20, azimuth: -Math.PI / 2, elevation: 0 });
  return { viewport, host };
}

/** A floor plan of window-001 with its outline, the frame promoted. */
function openPlan(options: Omit<ViewportOptions, "renderer" | "geometryOf"> = {}): {
  viewport: Viewport;
  host: HTMLElement;
} {
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = new Viewport(host, { geometryOf, ...options, renderer: "none" });
  opened.push({ viewport, host });
  viewport.setScene(planScene());
  return { viewport, host };
}

function planScene() {
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "window-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    { entityId: "wall-001", start: { x: 0, y: 5 }, end: { x: 4, y: 5 } },
  ]);
  return { ...scene, meshes: [windowMesh([FRAME]), WALL] };
}

/** The colour each group of window-001 is drawn in, by its name. */
function drawnGroups(host: HTMLElement): Record<string, string | undefined> {
  const layer = modelViewportContent(host)?.layers.find(
    ({ entityId }) => entityId === "window-001",
  );
  return Object.fromEntries((layer?.groups ?? []).map(({ name, drawn }) => [name, drawn]));
}

// 600 px show 2 · 20 m · tan 22.5°: about 36 px per metre.
const ON_FRAME = { clientX: 364, clientY: 300 };
const ON_GLASS = { clientX: 436, clientY: 300 };

test("a click on the promoted frame hits the part, one on the glass the window; without a part both the window", () => {
  const onPick = vi.fn();
  const onOpen = vi.fn();
  const { viewport, host } = openModel(undefined, { onPick, onOpen });

  fireEvent.click(host, { button: 0, ...ON_FRAME });
  fireEvent.click(host, { button: 0, ...ON_GLASS });
  fireEvent.doubleClick(host, { button: 0, ...ON_FRAME });
  // Also while the window is highlighted as a whole.
  viewport.setHighlighted(new Set(["window-001"]));
  fireEvent.click(host, { button: 0, ...ON_FRAME });
  viewport.setScene({ meshes: [windowMesh()], surfaces: SURFACES });
  fireEvent.click(host, { button: 0, ...ON_FRAME });

  expect(onPick.mock.calls.map(([entityId]) => entityId)).toEqual([
    "part-001",
    "window-001",
    "part-001",
    "window-001",
  ]);
  expect(onOpen.mock.calls).toEqual([["part-001"]]);
});

test("a right click names the component with the group of the mesh it hits, and beside every one none", () => {
  const onContextPick = vi.fn();
  const onPick = vi.fn();
  const { host } = openModel(undefined, { onContextPick, onPick });

  // The menu of the view takes the place of the browser's.
  expect(fireEvent.contextMenu(host, { button: 2, ...ON_FRAME })).toBe(false);
  fireEvent.contextMenu(host, { button: 2, ...ON_GLASS });
  fireEvent.contextMenu(host, { button: 2, clientX: 2, clientY: 2 });

  expect(onContextPick.mock.calls).toEqual([
    [{ entityId: "part-001", meshGroup: "frame" }, { x: 364, y: 300 }],
    [{ entityId: "window-001", meshGroup: "glass" }, { x: 436, y: 300 }],
    [null, { x: 2, y: 2 }],
  ]);
  expect(onPick).not.toHaveBeenCalled();
});

test("a part is highlighted for itself, the window with its parts", () => {
  const { viewport, host } = openModel();
  expect(modelViewportContent(host)?.objectIds).toEqual(["window-001", "part-001", "wall-001"]);
  expect(drawnGroups(host)).toEqual({ frame: "#aa7744", glass: "#cceeff" });

  viewport.setHighlighted(new Set(["part-001"]));
  expect(modelViewportContent(host)?.highlightedIds).toEqual(["part-001"]);
  expect(drawnGroups(host)).toEqual({ frame: HIGHLIGHT, glass: "#cceeff" });

  viewport.setHighlighted(new Set(["window-001"]));
  expect(modelViewportContent(host)?.highlightedIds).toEqual(["window-001", "part-001"]);
  expect(drawnGroups(host)).toEqual({ frame: HIGHLIGHT, glass: HIGHLIGHT });
});

test("a part changes neither the geometry of the window nor what a scene without one shows", () => {
  const { viewport, host } = openModel([windowMesh()]);
  const without = modelViewportContent(host);
  expect(without?.objectIds).toEqual(["window-001"]);
  expect(without?.layers[0]?.groups).toEqual([
    { name: "frame", color: "#aa7744" },
    { name: "glass", color: "#cceeff" },
  ]);

  viewport.setScene({ meshes: [windowMesh([FRAME])], surfaces: SURFACES });

  expect(modelViewportContent(host)?.resources).toEqual(without?.resources);
});

test("bringing a part into view looks at the middle of its own faces", () => {
  const { viewport, host } = openModel();
  const target = () =>
    modelViewportContent(host)!.camera.target.map((value) => Math.round(value * 100) / 100);

  viewport.reveal(["part-001"]);
  expect(target()).toEqual([1, 0, 1.4]);

  viewport.reveal(["window-001"]);
  expect(target()).toEqual([2, 0, 1.4]);
});

test("the Compare Mode colours a part by its own mark, without one as its window", () => {
  const { viewport, host } = openModel();
  const compare = (
    marks: { entityId: string; change: "added" | "deleted" | "changed" }[],
    baseMeshes: SceneMesh[] = [],
  ) =>
    viewport.setComparison({ colours: COLOURS, changedAsOverlay: true, marks, baseMeshes });

  compare([{ entityId: "part-001", change: "added" }]);
  expect(drawnGroups(host)).toEqual({ frame: COLOURS.added, glass: COLOURS.unchanged });

  compare([{ entityId: "part-001", change: "changed" }], [windowMesh([FRAME])]);
  expect(modelViewportContent(host)?.comparison?.fromBase).toEqual(["part-001"]);
  expect(modelViewportContent(host)?.deletedIds).toEqual(["part-001"]);

  // The window moved: its frame moved with it, though its own file is as it was.
  compare([{ entityId: "window-001", change: "changed" }], [windowMesh([FRAME])]);
  expect(drawnGroups(host)).toEqual({ frame: COLOURS.added, glass: COLOURS.added });
  expect(modelViewportContent(host)?.comparison?.fromBase).toEqual(["window-001", "part-001"]);
});

test("the 3D view of a merge colours a part by its own mark and draws a deleted one from the common state", () => {
  const { viewport, host } = openModel([windowMesh()]);

  viewport.setMarks({
    colours: COLOURS,
    marks: [{ entityId: "part-001", change: "deleted", confirmed: false }],
    meshes: [windowMesh(), windowMesh([FRAME])],
  });
  expect(modelViewportContent(host)?.deletedIds).toEqual(["part-001"]);
  expect(modelViewportContent(host)?.marks[0]?.colour).toBe(COLOURS.deleted);

  viewport.setScene({ meshes: [windowMesh([FRAME])], surfaces: SURFACES });
  viewport.setMarks({
    colours: COLOURS,
    marks: [{ entityId: "part-001", change: "updated", confirmed: false }],
    meshes: [windowMesh([FRAME])],
  });
  expect(drawnGroups(host)).toEqual({ frame: COLOURS.changed, glass: "#cceeff" });
  expect(modelViewportContent(host)?.marks[0]?.colour).toBe(COLOURS.changed);
});

test("the preview of the AI names a part for itself and draws it by its own faces", () => {
  const { viewport, host } = openModel([WALL]);

  viewport.setProposed({ meshes: [windowMesh([{ ...FRAME, proposed: "updated" }])] });

  expect(modelViewportContent(host)?.proposed).toEqual([
    { entityId: "part-001", proposed: "updated" },
  ]);
  viewport.reveal(["part-001"]);
  expect(modelViewportContent(host)?.camera.target[0]).toBeCloseTo(1, 6);
  viewport.reveal(["window-001"]);
  // Nothing is proposed for the window, so there is nothing of it to show.
  expect(modelViewportContent(host)?.camera.target[0]).toBeCloseTo(1, 6);
});

test("the floor plan picks the window; a part highlights it, brings it into view and marks it changed", () => {
  const onPick = vi.fn();
  const { viewport, host } = openPlan({ onPick });

  fireEvent.click(host, { button: 0, clientX: 450, clientY: 300 });
  expect(onPick.mock.calls[0]?.[0]).toBe("window-001");

  viewport.setHighlighted(new Set(["part-001"]));
  expect(viewportContent(host)?.highlightedIds).toEqual(["window-001"]);

  viewport.reveal(["part-001"]);
  expect(viewportContent(host)?.centre.x).toBeCloseTo(2, 6);

  viewport.setComparison({
    colours: COLOURS,
    changedAsOverlay: false,
    marks: [{ entityId: "part-001", change: "changed" }],
    baseMeshes: [windowMesh([FRAME])],
    baseOutlines: [],
  });
  const colours = new Map(
    (viewportContent(host)?.plan?.lines ?? []).map(({ entityId, color }) => [entityId, color]),
  );
  expect(colours).toEqual(
    new Map([
      ["window-001", COLOURS.changed],
      ["wall-001", COLOURS.unchanged],
    ]),
  );
});
