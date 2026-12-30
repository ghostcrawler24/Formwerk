import { fireEvent } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { mockWallMesh } from "../src/backend/MockBackendClient";
import {
  boxMappingUvs,
  builtinTexturePixels,
  MODEL_DEFAULT_COLOR,
  type ModelScene,
  ModelViewport,
  modelViewportContent,
  type ModelViewportOptions,
} from "../src/viewport";
import { showingMocks } from "./meshSupport";

// The 3D view has no floor plan: its pointer positions are pixels of the view, no metres.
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
function openViewport(options: Omit<ModelViewportOptions, "renderer" | "geometryOf"> = {}): {
  viewport: ModelViewport;
  host: HTMLElement;
} {
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = showingMocks(
    (geometryOf) => new ModelViewport(host, { ...options, renderer: "none", geometryOf }),
  );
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
        ...mockWallMesh("wall-001", start, end, { thickness: 0.12, referenceOffset: 0.12 }),
        layerIndex: 0,
        surfaceId: "surface-plaster",
      },
      {
        ...mockWallMesh("wall-001", start, end, { thickness: 0.12, referenceOffset: 0 }),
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
    { entityId: "wall-001", layerIndex: 0, color: "#f5f5f0", faces: true, edges: true },
    { entityId: "wall-001", layerIndex: 1, color: "#a6a6a6", faces: true, edges: true },
    { entityId: "wall-002", layerIndex: 0, color: MODEL_DEFAULT_COLOR, faces: true, edges: true },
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

/** Wall-001 of two layers: Putz with the supplied texture „putz“, and half transparent metal. */
function texturedWall() {
  const start = { x: 0, y: 0 };
  const end = { x: 4, y: 0 };
  return {
    meshes: [
      {
        ...mockWallMesh("wall-001", start, end, { thickness: 0.12, referenceOffset: 0.12 }),
        layerIndex: 0,
        surfaceId: "surface-plaster",
      },
      {
        ...mockWallMesh("wall-001", start, end, { thickness: 0.12, referenceOffset: 0 }),
        layerIndex: 1,
        surfaceId: "surface-steel",
      },
    ],
    surfaces: [
      {
        id: "surface-plaster",
        color: "#f5f5f0",
        texture: "builtin:putz",
        textureSize: [0.5, 0.25] as [number, number],
        roughness: 0.8,
        metalness: 0,
        transparency: 0,
      },
      {
        id: "surface-steel",
        color: "#8a8f96",
        texture: null,
        textureSize: [1, 1] as [number, number],
        roughness: 0.3,
        metalness: 1,
        transparency: 0.5,
      },
    ],
  };
}

test("the 3D view starts simply shaded, without shadows and without the material of the Surfaces", () => {
  const { viewport, host } = openViewport();

  viewport.setScene(texturedWall());

  const content = modelViewportContent(host)!;
  expect(content.displayMode).toBe("shaded");
  expect(content.shadows).toBe(false);
  expect(content.layers.map((layer) => layer.material)).toEqual([undefined, undefined]);
});

test("fully rendered, each layer gets the PBR material of its Surface with texture, roughness, metalness and transparency, and casts shadows", () => {
  const { viewport, host } = openViewport();
  viewport.setScene(texturedWall());

  viewport.setDisplayMode("rendered");

  const content = modelViewportContent(host)!;
  expect(content.displayMode).toBe("rendered");
  expect(content.shadows).toBe(true);
  expect(content.layers).toEqual([
    {
      entityId: "wall-001",
      layerIndex: 0,
      color: "#f5f5f0",
      material: {
        texture: "putz",
        textureSize: [0.5, 0.25],
        roughness: 0.8,
        metalness: 0,
        opacity: 1,
        emission: null,
        textureAlpha: false,
      },
      faces: true,
      edges: false,
    },
    {
      entityId: "wall-001",
      layerIndex: 1,
      color: "#8a8f96",
      material: {
        texture: null,
        textureSize: [1, 1],
        roughness: 0.3,
        metalness: 1,
        opacity: 0.5,
        emission: null,
        textureAlpha: false,
      },
      faces: true,
      edges: false,
    },
  ]);

  viewport.setDisplayMode("shaded");
  expect(modelViewportContent(host)!.layers.map((layer) => layer.material)).toEqual([
    undefined,
    undefined,
  ]);
  expect(modelViewportContent(host)!.shadows).toBe(false);
});

test("the display mode stays for a new scene, and a Surface without material values renders matt and opaque without texture", () => {
  const { viewport, host } = openViewport();
  viewport.setDisplayMode("rendered");

  viewport.setScene(twoStoreys());

  expect(modelViewportContent(host)!.layers[2]).toEqual({
    entityId: "wall-002",
    layerIndex: 0,
    color: MODEL_DEFAULT_COLOR,
    material: {
      texture: null,
      textureSize: [1, 1],
      roughness: 1,
      metalness: 0,
      opacity: 1,
      emission: null,
      textureAlpha: false,
    },
    faces: true,
    edges: false,
  });
});

test("a supplied texture the view does not know renders without texture", () => {
  const { viewport, host } = openViewport();
  const scene = texturedWall();
  scene.surfaces[0] = { ...scene.surfaces[0]!, texture: "builtin:marmor" };
  viewport.setScene(scene);
  viewport.setDisplayMode("rendered");

  expect(modelViewportContent(host)!.layers[0]!.material?.texture).toBeNull();
});

test("box mapping projects each vertex along the main axis of its normal, in metres", () => {
  // A vertex on a face looking up, one looking along -x and one along +y, at (1, 0.5, 2).
  const positions = [1, 0.5, 2, 1, 0.5, 2, 1, 0.5, 2];
  const normals = [0, 0, 1, -1, 0, 0, 0.2, 0.9, 0.1];

  const uvs = boxMappingUvs(positions, normals);

  // Up: x and y; along x: y and z; along y: x and z.
  expect(Array.from(uvs)).toEqual([1, 0.5, 0.5, 2, 1, 2]);
});

test("each supplied texture the Project Kernel knows renders with its picture", () => {
  const names = ["beton", "ziegel", "putz", "holz", "daemmung", "metall", "lochblech", "gitterrost"];
  const { viewport, host } = openViewport();
  const wall = mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 });
  viewport.setScene({
    meshes: names.map((name, layerIndex) => ({ ...wall, layerIndex, surfaceId: name })),
    surfaces: names.map((name) => ({ id: name, color: "#ffffff", texture: `builtin:${name}` })),
  });

  viewport.setDisplayMode("rendered");

  expect(modelViewportContent(host)!.layers.map((layer) => layer.material?.texture)).toEqual(
    names,
  );
});

test("each group of faces shows its own Surface: a side with an override in its colour and material, the other sides like the layer (#187)", () => {
  const { viewport, host } = openViewport();
  const wall = mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 });
  // The mesh of the mock: top and bottom, then the right long face, the end, the left long
  // face and the start, two triangles each.
  const names = ["top", "bottom", "right", "end", "left", "start"];
  const plaster = texturedWall().surfaces[0]!;
  const wood = {
    id: "surface-wood",
    color: "#a0703c",
    texture: "builtin:holz",
    textureSize: [1, 1] as [number, number],
    roughness: 0.7,
    metalness: 0,
    transparency: 0,
  };
  const grouped = {
    ...wall,
    surfaceId: plaster.id,
    groups: names.map((name, index) => ({
      name,
      start: index * 6,
      count: 6,
      surfaceId: name === "left" ? wood.id : plaster.id,
    })),
  };
  viewport.setScene({ meshes: [grouped], surfaces: [plaster, wood] });

  expect(modelViewportContent(host)!.layers).toEqual([
    {
      entityId: "wall-001",
      layerIndex: 0,
      color: plaster.color,
      faces: true,
      edges: true,
      groups: names.map((name) => ({
        name,
        color: name === "left" ? wood.color : plaster.color,
      })),
    },
  ]);

  viewport.setDisplayMode("rendered");

  const groups = modelViewportContent(host)!.layers[0]!.groups!;
  expect(groups.find((group) => group.name === "left")?.material).toEqual({
    texture: "holz",
    textureSize: [1, 1],
    roughness: 0.7,
    metalness: 0,
    opacity: 1,
    emission: null,
    textureAlpha: false,
  });
  expect(groups.find((group) => group.name === "right")?.material).toEqual({
    texture: "putz",
    textureSize: [0.5, 0.25],
    roughness: 0.8,
    metalness: 0,
    opacity: 1,
    emission: null,
    textureAlpha: false,
  });
});

test("fully rendered, a Surface glows in the colour and strength of its emission and takes its transparency from the alpha of its texture", () => {
  const { viewport, host } = openViewport();
  const [plaster, steel] = texturedWall().surfaces;
  const scene: ModelScene = {
    ...texturedWall(),
    surfaces: [
      {
        ...plaster!,
        texture: "builtin:lochblech",
        textureAlpha: true,
        emission: { color: "#ffcc00", strength: 2.5 },
      },
      // Strength 0 glows not, and without a texture there is no alpha to take.
      { ...steel!, textureAlpha: true, emission: { color: "#ffffff", strength: 0 } },
    ],
  };
  viewport.setScene(scene);

  viewport.setDisplayMode("rendered");

  expect(
    modelViewportContent(host)!.layers.map(({ material }) => [
      material?.texture,
      material?.emission,
      material?.textureAlpha,
    ]),
  ).toEqual([
    ["lochblech", { color: "#ffcc00", strength: 2.5 }, true],
    [null, null, false],
  ]);
  viewport.setDisplayMode("shaded");
  expect(modelViewportContent(host)!.layers.map((layer) => layer.material)).toEqual([
    undefined,
    undefined,
  ]);
});

test("the supplied textures Lochblech and Gitterrost have transparent pixels, the others none", () => {
  /** Whether the picture of `name` has pixels with an alpha below 255, and opaque ones. */
  const alpha = (name: string) => {
    const alphas = Array.from(builtinTexturePixels(name)!).filter((_, index) => index % 4 === 3);
    return { transparent: alphas.some((value) => value < 255), opaque: alphas.includes(255) };
  };

  expect(["lochblech", "gitterrost"].map(alpha)).toEqual([
    { transparent: true, opaque: true },
    { transparent: true, opaque: true },
  ]);
  expect(["beton", "ziegel", "putz", "holz", "daemmung", "metall"].map(alpha)).toEqual(
    Array(6).fill({ transparent: false, opaque: true }),
  );
});

test("over the 3D view it draws the pointer of the floor plan, black, in px of the view; the hand while a button turns the camera, none outside (#276)", () => {
  const { viewport, host } = openViewport();
  viewport.setScene({ meshes: [mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })], surfaces: [] });
  viewport.showAll();
  // The view lies 50 px from the left and 20 px from the top of the window.
  vi.spyOn(host, "getBoundingClientRect").mockReturnValue(new DOMRect(50, 20, 800, 600));
  const pointer = () => modelViewportContent(host)?.pointer;
  const systemCursor = () => host.querySelector("canvas")!.style.cursor;
  expect(pointer()).toBeNull();
  expect(systemCursor()).toBe("none");

  fireEvent.pointerMove(host, { pointerId: 1, clientX: 450, clientY: 320 });
  expect(pointer()).toEqual({ kind: "crosshair", colour: "#000000", point: { x: 400, y: 300 } });

  viewport.setPointerStyle("arrow");
  expect(pointer()).toEqual({ kind: "arrow", colour: "#000000", point: { x: 400, y: 300 } });

  fireEvent.pointerDown(host, { button: 0, buttons: 1, pointerId: 1, clientX: 450, clientY: 320 });
  expect(pointer()?.kind).toBe("arrow");
  fireEvent.pointerMove(host, { buttons: 1, pointerId: 1, clientX: 550, clientY: 300 });
  expect(pointer()).toMatchObject({ kind: "pan", point: { x: 500, y: 280 } });
  expect(systemCursor()).toBe("grabbing");
  fireEvent.pointerUp(host, { button: 0, pointerId: 1, clientX: 550, clientY: 300 });
  expect(pointer()?.kind).toBe("arrow");
  expect(systemCursor()).toBe("none");

  fireEvent.pointerLeave(host, { pointerId: 1 });
  expect(pointer()).toBeNull();
});
