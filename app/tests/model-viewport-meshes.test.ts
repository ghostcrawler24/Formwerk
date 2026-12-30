import { fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { mockWallMesh } from "../src/backend/MockBackendClient";
import type { MockMesh } from "../src/backend/mock/Meshes";
import {
  type ModelGeometry,
  type ModelMesh,
  type ModelScene,
  type ModelSurface,
  ModelViewport,
  modelViewportContent,
  type ModelViewportOptions,
} from "../src/viewport";
import { showingMocks } from "./meshSupport";

/*
 * Die 3D-View baut nur neue Meshes (#621, Seam C): Unter einem Mesh Key baut sie die Geometrie
 * einmal und behält sie, solange die Szene den Key nennt; Hervorheben, Drahtmodell, Farben und
 * Darstellungsart bauen keine. Die Kanten sind die Modellkanten aus den Daten.
 */

/** What the test reads of a thing of three.js that the renderer gets. */
interface Drawn {
  readonly name: string;
  readonly children: readonly Drawn[];
  readonly geometry?: {
    readonly attributes: Record<string, { readonly array: ArrayLike<number> }>;
    addEventListener(type: "dispose", listener: () => void): void;
  };
  readonly material?: { readonly map?: { readonly repeat: { x: number; y: number } } | null };
}

/** The scene the stand-in of the renderer drew last. */
const drawn = vi.hoisted((): { scene: unknown } => ({ scene: null }));

// jsdom cannot draw with WebGL; the stand-in only keeps the scene it would have drawn.
vi.mock("three", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  WebGLRenderer: class {
    shadowMap = { enabled: false, type: 0 };
    toneMapping = 0;
    getContext() {
      return { getExtension: () => null };
    }
    setPixelRatio() {}
    setClearColor() {}
    setSize() {}
    dispose() {}
    render(scene: unknown) {
      drawn.scene = scene;
    }
  },
}));

const opened: { viewport: ModelViewport; host: HTMLElement }[] = [];

beforeEach(() => {
  drawn.scene = null;
});

afterEach(() => {
  for (const { viewport, host } of opened.splice(0)) {
    viewport.dispose();
    host.remove();
  }
});

/** The model edges of the test: only one segment per mesh; the angles between its faces give twelve. */
function edgesOf(mesh: MockMesh): Float32Array<ArrayBuffer> {
  return Float32Array.from(mesh.positions.slice(0, 6));
}

/** The geometry of `meshes` by Mesh Key, as the mesh store of the UI has it. */
function storeOf(...meshes: readonly MockMesh[]): (meshKey: string) => ModelGeometry | undefined {
  const store = new Map(
    meshes.map((mesh) => [
      mesh.meshKey,
      {
        positions: Float32Array.from(mesh.positions),
        normals: Float32Array.from(mesh.normals),
        indices: Uint32Array.from(mesh.indices),
        groups: mesh.groups,
        edges: edgesOf(mesh),
      },
    ]),
  );
  return (meshKey) => store.get(meshKey);
}

/** A 3D view with the geometry of `geometryOf`, without it with that of every mesh it is shown. */
function openViewport(options: Partial<ModelViewportOptions> = {}) {
  const host = document.createElement("div");
  document.body.append(host);
  const viewport =
    options.geometryOf === undefined
      ? showingMocks(
          (geometryOf) => new ModelViewport(host, { renderer: "webgl", ...options, geometryOf }),
        )
      : new ModelViewport(host, { renderer: "webgl", ...options, geometryOf: options.geometryOf });
  opened.push({ viewport, host });
  return { viewport, host, content: () => modelViewportContent(host)! };
}

/** `count` walls beside each other, wall-001 at x = 0; `at` moves some of them along y. */
function walls(count: number, at: Record<string, number> = {}): MockMesh[] {
  return Array.from({ length: count }, (_, index) => {
    const entityId = `wall-${String(index + 1).padStart(3, "0")}`;
    const y = at[entityId] ?? 0;
    return mockWallMesh(entityId, { x: index * 5, y }, { x: index * 5 + 4, y });
  });
}

const sceneOf = (meshes: readonly ModelMesh[], surfaces: readonly ModelSurface[] = []): ModelScene => ({
  meshes,
  surfaces,
});

const keysOf = (meshes: readonly ModelMesh[]) => meshes.map(({ meshKey }) => meshKey).sort();

/** The things the renderer drew in the next frame, each with its name of the component. */
async function frame(): Promise<{ entityId: string; part: Drawn }[]> {
  await new Promise((resolve) => requestAnimationFrame(resolve));
  await new Promise((resolve) => requestAnimationFrame(resolve));
  const parts: { entityId: string; part: Drawn }[] = [];
  const visit = (object: Drawn, entityId: string) => {
    if (object.geometry !== undefined) {
      parts.push({ entityId, part: object });
    }
    object.children.forEach((child) => visit(child, object.name));
  };
  visit(drawn.scene as Drawn, "");
  return parts.filter(({ entityId }) => entityId !== "");
}

test("a changed wall builds exactly its geometry, and frees the one before; the others stay what they are", async () => {
  const { viewport, content } = openViewport();
  const before = walls(4);
  viewport.setScene(sceneOf(before));
  expect(content().resources.built).toBe(4);
  const first = await frame();
  const freed: string[] = [];
  for (const { entityId, part } of first) {
    part.geometry!.addEventListener("dispose", () => freed.push(entityId));
  }

  const after = walls(4, { "wall-002": 1 });
  viewport.setScene(sceneOf(after));

  expect(content().resources.built).toBe(5);
  expect(content().resources.geometries.map(({ meshKey }) => meshKey).sort()).toEqual(keysOf(after));
  // Its faces and its edges.
  expect(freed).toEqual(["wall-002", "wall-002"]);
  const others = (parts: typeof first) =>
    parts.filter(({ entityId }) => entityId !== "wall-002").map(({ part }) => part);
  const second = await frame();
  expect(others(second)).toHaveLength(6);
  others(second).forEach((part, index) => expect(part).toBe(others(first)[index]));
});

test("highlight, wireframe, lock, colours, marks, comparison and display mode build no geometry", () => {
  const { viewport, content } = openViewport();
  const meshes = walls(3).map((mesh) => ({ ...mesh, surfaceId: "surface-plaster" }));
  const plaster = { id: "surface-plaster", color: "#f5f5f0", texture: "builtin:putz" };
  viewport.setScene(sceneOf(meshes, [plaster]));
  const colours = { unchanged: "#111111", deleted: "#222222", added: "#333333", changed: "#444444" };

  viewport.setHighlighted(new Set(["wall-001"]));
  viewport.setDisplayMode("rendered");
  viewport.setDisplayMode("shaded");
  viewport.setMarks({
    colours,
    marks: [{ entityId: "wall-001", change: "updated", confirmed: false }],
    meshes: [],
  });
  viewport.setMarks(null);
  viewport.setComparison({
    colours,
    changedAsOverlay: false,
    marks: [{ entityId: "wall-002", change: "changed" }],
    baseMeshes: [],
  });
  viewport.setComparison(null);
  viewport.setScene(
    sceneOf(
      meshes.map((mesh) => ({ ...mesh, wireframe: mesh.entityId === "wall-002", locked: true })),
      [{ ...plaster, color: "#ff0000", textureSize: [0.5, 0.25] }],
    ),
  );

  expect(content().resources.built).toBe(3);
  expect(content().layers.map(({ color, faces, edges }) => [color, faces, edges])).toEqual([
    ["#ff0000", true, true],
    ["#ff0000", false, true],
    ["#ff0000", true, true],
  ]);
});

test("the edges are the model edges of the data", async () => {
  const meshes = walls(2);
  const { viewport, content } = openViewport({ geometryOf: storeOf(...meshes) });

  viewport.setScene(sceneOf(meshes));

  expect(content().resources.geometries).toEqual(
    meshes.map((mesh) => ({ meshKey: mesh.meshKey, edges: [...edgesOf(mesh)] })),
  );
  const lines = (await frame()).filter(({ part }) => part.geometry!.attributes.normal === undefined);
  expect(lines.map(({ part }) => [...Array.from(part.geometry!.attributes.position!.array)])).toEqual(
    meshes.map((mesh) => [...edgesOf(mesh)]),
  );
});

test("the geometry comes from the store by the Mesh Key, asked for once", () => {
  const meshes = walls(2);
  const geometryOf = vi.fn(storeOf(...meshes));
  const onPick = vi.fn();
  const { viewport, host } = openViewport({ geometryOf, onPick });
  const references = meshes.map(({ entityId, meshKey }) => ({ entityId, meshKey }));

  viewport.setScene(sceneOf(references));
  viewport.setScene(sceneOf(references.slice(0, 1)));
  viewport.showAll();

  expect(geometryOf.mock.calls).toEqual(meshes.map(({ meshKey }) => [meshKey]));
  fireEvent.click(host, { button: 0, clientX: 400, clientY: 300 });
  expect(onPick).toHaveBeenLastCalledWith("wall-001", { shift: false });
});

test("a mesh whose geometry the store does not have draws nothing, and is asked for again with the next scene (#623)", () => {
  const [wall, late] = walls(2) as [MockMesh, MockMesh];
  let store = storeOf(wall);
  const { viewport, content } = openViewport({ geometryOf: (meshKey) => store(meshKey) });

  viewport.setScene(sceneOf([wall, late]));
  expect(content().resources.geometries.map(({ meshKey }) => meshKey)).toEqual([wall.meshKey]);

  store = storeOf(wall, late);
  viewport.setScene(sceneOf([wall, late]));
  expect(content().resources.geometries.map(({ meshKey }) => meshKey).sort()).toEqual(
    keysOf([wall, late]),
  );
  expect(content().resources.built).toBe(2);
});

test("two references to the same mesh share its geometry until both are gone", async () => {
  const [wall, other] = walls(2) as [MockMesh, MockMesh];
  const { viewport, content } = openViewport({ geometryOf: storeOf(wall, other) });
  const surfaces = [
    { id: "surface-plaster", color: "#f5f5f0" },
    { id: "surface-concrete", color: "#a6a6a6" },
  ];
  const references = [
    { ...wall, surfaceId: "surface-plaster" },
    { ...wall, layerIndex: 1, surfaceId: "surface-concrete" },
  ];

  viewport.setScene(sceneOf([...references, other], surfaces));

  expect(content().objectIds).toEqual(["wall-001", "wall-002"]);
  expect(content().layers.map(({ layerIndex, color }) => [layerIndex, color]).slice(0, 2)).toEqual([
    [0, "#f5f5f0"],
    [1, "#a6a6a6"],
  ]);
  expect(content().resources.built).toBe(2);
  let freed = 0;
  const [part] = await frame();
  part!.part.geometry!.addEventListener("dispose", () => (freed += 1));

  viewport.setScene(sceneOf([references[1]!, other], surfaces));
  expect(content().layers[0]).toMatchObject({ layerIndex: 1, color: "#a6a6a6" });
  expect(freed).toBe(0);
  viewport.setScene(sceneOf([other], surfaces));
  expect(freed).toBe(1);
  expect(content().resources.built).toBe(2);
});

test("after many states neither the geometries nor the materials have grown", async () => {
  const { viewport, content } = openViewport();
  const held = new Set<object>();
  let most = 0;
  for (let state = 0; state < 40; state += 1) {
    viewport.setDisplayMode(state % 2 === 0 ? "rendered" : "shaded");
    viewport.setScene(
      sceneOf(
        walls(3, { "wall-001": state }).map((mesh) => ({ ...mesh, surfaceId: "surface" })),
        [
          {
            id: "surface",
            color: `#0000${(state + 16).toString(16)}`,
            texture: "builtin:holz",
            textureSize: [1 + state, 1],
          },
        ],
      ),
    );
    for (const { part } of await frame()) {
      const geometry = part.geometry!;
      if (!held.has(geometry)) {
        held.add(geometry);
        geometry.addEventListener("dispose", () => held.delete(geometry));
      }
    }
    most = Math.max(most, content().resources.materials);
  }

  expect(content().resources.geometries).toHaveLength(3);
  expect(content().resources.built).toBe(3 + 39);
  // The faces and the edges of three walls.
  expect(held.size).toBe(6);
  // One for each display mode at most.
  expect(most).toBeLessThanOrEqual(2);

  opened.splice(0).forEach(({ viewport: shown, host }) => {
    shown.dispose();
    host.remove();
  });
  expect(held.size).toBe(0);
});

test("the texture repeats in the size of the Surface, a new size needs no geometry", async () => {
  const { viewport, content } = openViewport();
  const meshes = walls(1).map((mesh) => ({ ...mesh, surfaceId: "surface" }));
  const surface = { id: "surface", color: "#ffffff", texture: "builtin:putz" };
  viewport.setDisplayMode("rendered");
  const repeats = async () => (await frame())[0]!.part.material!.map!.repeat;

  viewport.setScene(sceneOf(meshes, [{ ...surface, textureSize: [0.5, 0.25] }]));
  expect(await repeats()).toMatchObject({ x: 2, y: 4 });
  viewport.setScene(sceneOf(meshes, [{ ...surface, textureSize: [2, 1] }]));

  expect(await repeats()).toMatchObject({ x: 0.5, y: 1 });
  expect(content().resources.built).toBe(1);
});

test("after any sequence of states it shows the same as a view that starts with the last one", () => {
  const { viewport, content } = openViewport();
  // A fixed sequence (mulberry32), so that every run is the same.
  let seed = 621;
  const random = (below: number) => {
    seed = (seed + 0x6d2b79f5) | 0;
    let value = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    value = (value + Math.imul(value ^ (value >>> 7), 61 | value)) ^ value;
    return ((value ^ (value >>> 14)) >>> 0) % below;
  };
  const names = ["top", "bottom", "right", "end", "left", "start"];
  for (let state = 0; state < 60; state += 1) {
    const surfaces = [0, 1, 2].map((index) => ({
      id: `surface-${index}`,
      color: `#${index}${random(9)}4455`,
      roughness: random(3) / 2,
    }));
    const meshes: MockMesh[] = [];
    for (let place = random(7); place > 0; place -= 1) {
      const entityId = `wall-${random(5)}`;
      const y = random(3);
      const mesh = mockWallMesh(entityId, { x: 0, y }, { x: 4, y });
      const grouped = random(2) === 0;
      meshes.push({
        ...mesh,
        // Groups belong to the geometry, so to its key.
        meshKey: `${mesh.meshKey}${grouped ? "-groups" : ""}`,
        layerIndex: random(3),
        surfaceId: random(4) === 0 ? null : `surface-${random(3)}`,
        wireframe: random(4) === 0,
        groups: grouped
          ? names.map((name, index) => ({ name, start: index * 6, count: 6, surfaceId: `surface-${index % 3}` }))
          : [],
      });
    }
    viewport.setHighlighted(new Set([`wall-${random(5)}`]));
    viewport.setDisplayMode(random(2) === 0 ? "shaded" : "rendered");
    viewport.setScene(sceneOf(meshes, surfaces));

    const fresh = openViewport();
    fresh.viewport.setHighlighted(new Set(content().highlightedIds));
    fresh.viewport.setDisplayMode(content().displayMode);
    fresh.viewport.setScene(sceneOf(meshes, surfaces));
    const { resources, ...shown } = content();
    const { resources: anew, ...expected } = fresh.content();
    expect(shown).toEqual(expected);
    const byKey = ({ geometries }: typeof resources) =>
      Object.fromEntries(geometries.map(({ meshKey, edges }) => [meshKey, edges]));
    expect(byKey(resources)).toEqual(byKey(anew));
  }
});

test("comparison, marks and proposal share the geometry of the scene by Mesh Key, draw the model edges and free what they alone had (#622)", async () => {
  const now = walls(3);
  // The base has wall-002 elsewhere, and wall-009, which is gone.
  const old = walls(3, { "wall-002": 2 })[1]!;
  const gone = mockWallMesh("wall-009", { x: 0, y: 9 }, { x: 4, y: 9 });
  const { viewport, content } = openViewport({ geometryOf: storeOf(...now, old, gone) });
  viewport.setScene(sceneOf(now));
  const colours = { unchanged: "#111111", deleted: "#222222", added: "#333333", changed: "#444444" };
  const held = () => content().resources.geometries.map(({ meshKey }) => meshKey).sort();
  const reference = ({ entityId, meshKey }: ModelMesh) => ({ entityId, meshKey });

  viewport.setComparison({
    colours,
    changedAsOverlay: true,
    marks: [
      { entityId: "wall-002", change: "changed" },
      { entityId: "wall-009", change: "deleted" },
    ],
    baseMeshes: [reference(old), reference(gone)],
  });

  expect(content().comparison?.fromBase).toEqual(["wall-002", "wall-009"]);
  expect(content().resources.built).toBe(5);
  expect(held()).toEqual(keysOf([...now, old, gone]));
  // A new scene keeps them.
  viewport.setScene(sceneOf([...now]));
  expect(held()).toEqual(keysOf([...now, old, gone]));
  viewport.setComparison(null);
  expect(held()).toEqual(keysOf(now));

  viewport.setMarks({
    colours,
    marks: [{ entityId: "wall-009", change: "deleted", confirmed: false }],
    meshes: [...now, reference(gone)],
  });
  expect(content().deletedIds).toEqual(["wall-009"]);
  expect(held()).toEqual(keysOf([...now, gone]));
  viewport.setMarks(null);

  // The proposal moves wall-002 and deletes wall-001, whose mesh the scene has.
  const built = content().resources.built;
  viewport.setProposed({
    meshes: [
      { ...reference(old), proposed: "updated" },
      { ...reference(now[0]!), proposed: "deleted" },
    ],
  });
  expect(content().resources.built).toBe(built + 1);
  const lines = (await frame()).filter(({ entityId }) => entityId === "wall-001").map(({ part }) => part);
  // The faces, the edges and the edges of the proposal, each edge the one segment of the store.
  expect(lines.map(({ geometry }) => geometry!.attributes.position!.array.length)).toEqual([72, 6, 6]);
  viewport.setProposed(null);
  expect(held()).toEqual(keysOf(now));
});
