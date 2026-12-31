import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type {
  AiOpenSet,
  ChangeOperation,
  FoundMeshes,
  ModelBranch,
  ProjectState,
} from "../src/backend/BackendClient";
import { MeshStore } from "../src/backend/MeshStore";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";
import {
  branchMenu,
  twoWallsBackend,
  varianteHigherWithoutWall002,
  withVariante,
} from "./branchSupport";
import { baseChoice, compareSwitch, openThreeD } from "./compareSupport";
import { areaOfTriangles, covers, drawnFaces } from "./planAreas";
import { clientPoint } from "./planSupport";
import { findToolButton } from "./shellButtons";

/*
 * Compare Mode, 3D-View eines Branches, Merge-Ansicht und KI-Vorschau aus dem Mesh-Store (#622,
 * Seam C): Jede Ansicht holt nur die Meshes, die der Store noch nicht hat, zeichnet sie erst, wenn
 * alle da sind, und hält sie, solange sie sie zeigt.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** The Mesh Keys of each call of the spied `meshes`, each sorted. */
function asked(spy: { mock: { calls: (readonly [readonly string[]])[] } }): string[][] {
  return spy.mock.calls.map(([keys]) => [...keys].sort());
}

/** The Mesh Keys of the components `entityIds` in the last commit of `branch`. */
async function keysOnBranch(
  backend: MockBackendClient,
  branch: ModelBranch["name"],
  entityIds: readonly string[],
): Promise<string[]> {
  const model = await backend.branchModelScene(branch);
  if (model.status !== "ok") {
    throw new Error(model.error.message);
  }
  return model.data.meshes
    .filter(({ entityId }) => entityIds.includes(entityId))
    .map(({ meshKey }) => meshKey)
    .sort();
}

const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

const resources = (view: HTMLElement) => modelViewportContent(view)!.resources;

test("switching the Compare Mode on asks only for the meshes that differ, switching it off or on again for none", async () => {
  const backend = twoWallsBackend();
  const plan = await varianteHigherWithoutWall002(backend);
  const higher = await keysOnBranch(backend, "variante", ["wall-001"]);
  const meshes = vi.spyOn(backend, "meshes");
  const view = await openThreeD();
  expect(resources(view).built).toBe(2);

  // Against its own last commit nothing differs.
  fireEvent.click(compareSwitch(view));
  await waitFor(() => expect(modelViewportContent(view)?.comparison?.marks).toEqual([]));
  expect(meshes).not.toHaveBeenCalled();

  fireEvent.change(await baseChoice(view), { target: { value: "branch:variante" } });

  await waitFor(() => expect(modelViewportContent(view)?.comparison?.fromBase).toEqual(["wall-001"]));
  expect(asked(meshes)).toEqual([higher]);
  expect(resources(view).built).toBe(3);
  // The old state of wall-001 has the geometry of the store: twelve edges of six numbers.
  const drawn = resources(view).geometries.find(({ meshKey }) => meshKey === higher[0]);
  expect(drawn?.edges).toHaveLength(72);
  meshes.mockClear();

  fireEvent.click(compareSwitch(view));
  await waitFor(() => expect(modelViewportContent(view)?.comparison).toBeNull());
  expect(resources(view).geometries.map(({ meshKey }) => meshKey)).not.toContain(higher[0]);
  fireEvent.click(compareSwitch(view));
  await waitFor(() => expect(modelViewportContent(view)?.comparison?.fromBase).toEqual(["wall-001"]));
  expect(meshes).not.toHaveBeenCalled();
  expect(plan).toBeDefined();
});

test("a comparison is drawn only with all its meshes; if they cannot be fetched the user reads why", async () => {
  const backend = twoWallsBackend();
  await varianteHigherWithoutWall002(backend);
  const view = await openThreeD();
  fireEvent.click(compareSwitch(view));
  await waitFor(() => expect(modelViewportContent(view)?.comparison).not.toBeNull());
  const real = backend.meshes.bind(backend);
  let answer = () => {};
  const meshes = vi
    .spyOn(backend, "meshes")
    .mockRejectedValueOnce(new Error("Die Mesh-Daten sind unvollständig."))
    .mockImplementationOnce(
      (keys) => new Promise<FoundMeshes>((resolve) => (answer = () => resolve(real(keys)))),
    );

  fireEvent.change(await baseChoice(view), { target: { value: "branch:variante" } });

  expect(await screen.findByRole("alert")).toHaveTextContent("Die Mesh-Daten sind unvollständig.");
  expect(modelViewportContent(view)?.comparison?.fromBase ?? []).toEqual([]);

  // Asked for again with the next choice.
  fireEvent.change(await baseChoice(view), { target: { value: "lastCommit" } });
  await waitFor(() => expect(modelViewportContent(view)?.comparison?.marks).toEqual([]));
  fireEvent.change(await baseChoice(view), { target: { value: "branch:variante" } });
  await waitFor(() => expect(meshes).toHaveBeenCalledTimes(2));
  await settle();
  expect(modelViewportContent(view)?.comparison?.fromBase).toEqual([]);
  answer();
  await waitFor(() => expect(modelViewportContent(view)?.comparison?.fromBase).toEqual(["wall-001"]));
});

test("the 3D view on another branch asks only for the meshes the project does not have, and draws their model edges", async () => {
  const backend = twoWallsBackend();
  await varianteHigherWithoutWall002(backend);
  const higher = await keysOnBranch(backend, "variante", ["wall-001"]);
  const real = backend.meshes.bind(backend);
  // Only the first edge of each mesh: what the view cannot have found in the faces itself.
  const meshes = vi.spyOn(backend, "meshes").mockImplementation(async (keys) => {
    const found = await real(keys);
    return {
      ...found,
      meshes: new Map(
        [...found.meshes].map(([key, mesh]) => [key, { ...mesh, edges: mesh.edges.slice(0, 6) }]),
      ),
    };
  });
  await openThreeD();

  await branchMenu("variante", "View auf Branch öffnen");

  const view = await screen.findByRole("img", { name: "3D · variante" });
  await waitFor(() => expect(modelViewportContent(view)?.objectIds).toEqual(["wall-001"]));
  expect(asked(meshes)).toEqual([higher]);
  expect(resources(view).geometries.map(({ meshKey, edges }) => [meshKey, edges.length])).toEqual([
    [higher[0], 6],
  ]);
});

test("the views of a merge ask for meshes only in 3D, and only for those the project does not have", async () => {
  const backend = twoWallsBackend();
  await varianteHigherWithoutWall002(backend);
  const higher = await keysOnBranch(backend, "variante", ["wall-001"]);
  const meshes = vi.spyOn(backend, "meshes");

  await branchMenu("variante", "In main mergen");

  const name = "variante (hereinkommend)";
  const plan = await screen.findByRole("img", { name: `Grundriss ${name}` });
  await waitFor(() =>
    expect(viewportContent(plan)?.marks.map(({ entityId, change }) => [entityId, change])).toEqual([
      ["wall-001", "updated"],
      ["wall-002", "deleted"],
    ]),
  );
  // Only higher, wall-001 has the floor plan of the project.
  expect(meshes).not.toHaveBeenCalled();

  const view = screen.getByRole("group", { name });
  fireEvent.change(within(view).getByRole("combobox", { name: "Ansicht" }), {
    target: { value: "3d" },
  });

  const model = await within(view).findByRole("img", { name: `3D ${name}` });
  await waitFor(() => expect(modelViewportContent(model)?.deletedIds).toEqual(["wall-002"]));
  expect(resources(model).geometries.map(({ edges }) => edges.length)).toEqual([72, 72]);
  expect(asked(meshes)).toEqual([higher]);
});

test("the floor plan on another branch asks for the triangles the project does not have, before it is drawn (#662)", async () => {
  const backend = twoWallsBackend();
  await withVariante(backend, "Verschoben", async () => {
    expect((await backend.moveObjects(["wall-001"], [0, -1])).status).toBe("ok");
  });
  const scene = await backend.branchScene("variante", "storey-ground", null);
  if (scene.status !== "ok") {
    throw new Error(scene.error.message);
  }
  const moved = scene.data.planKeys!.find(({ entityId }) => entityId === "wall-001")!;
  const real = backend.meshes.bind(backend);
  let answer = () => {};
  const meshes = vi
    .spyOn(backend, "meshes")
    .mockImplementationOnce(
      (keys) => new Promise<FoundMeshes>((resolve) => (answer = () => resolve(real(keys)))),
    );

  await branchMenu("variante", "View auf Branch öffnen");

  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss · variante" });
  await waitFor(() => expect(asked(meshes)).toEqual([[moved.geometryKey]]));
  await settle();
  expect(viewportContent(plan)?.objectIds).toEqual([]);
  answer();
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]));
});

/**
 * Lets `backend` give the triangles of the floor plan 100 m beside where the scene has the
 * components: what no view can have cut itself. Returns the spy on its `meshes`.
 */
function shiftedTriangles(backend: MockBackendClient) {
  const real = backend.meshes.bind(backend);
  return vi.spyOn(backend, "meshes").mockImplementation(async (keys) => {
    const found = await real(keys);
    const plans = [...found.plans].map(([key, plan]) => {
      const [x, y] = plan.anchor;
      return [key, { ...plan, anchor: [x + 100, y] as const }] as const;
    });
    return { ...found, plans: new Map(plans) };
  });
}

/**
 * The left edge and the middle in y, in whole centimetres, of each run of triangles of one colour
 * that `layer` fills in `view`.
 */
function filled(view: HTMLElement, layer: "marks" | "comparison"): [string, number, number][] {
  const byColour = new Map<string, (readonly [number, number])[]>();
  for (const { color, corners } of drawnFaces(view, "fills", layer)) {
    byColour.set(color, [...(byColour.get(color) ?? []), ...corners]);
  }
  const cm = (value: number) => Math.round(value * 100) / 100 + 0;
  return [...byColour].map(([color, corners]) => {
    const [xs, ys] = [corners.map(([x]) => x), corners.map(([, y]) => y)];
    return [color, cm(Math.min(...xs)), cm((Math.min(...ys) + Math.max(...ys)) / 2)];
  });
}

/** `variante` with wall-001 moved 1 m down and without wall-002; `main` is open afterwards. */
const movedWithoutWall002 = (backend: MockBackendClient) =>
  withVariante(backend, "Verschoben", async () => {
    expect((await backend.moveObjects(["wall-001"], [0, -1])).status).toBe("ok");
    expect((await backend.deleteObjects(["wall-002"])).status).toBe("ok");
  });

test("the floor plans of a merge fill what they mark with the triangles of the backend, and fetch no mesh for it (#664)", async () => {
  const backend = twoWallsBackend();
  const meshes = shiftedTriangles(backend);
  await movedWithoutWall002(backend);
  const branch = await backend.branchScene("variante", "storey-ground", null);
  if (branch.status !== "ok") {
    throw new Error(branch.error.message);
  }
  const moved = branch.data.planKeys!.find(({ entityId }) => entityId === "wall-001")!;
  meshes.mockClear();

  await branchMenu("variante", "In main mergen");

  const incoming = await screen.findByRole("img", { name: "Grundriss variante (hereinkommend)" });
  await waitFor(() => expect(viewportContent(incoming)?.marks).toHaveLength(2));
  // wall-001 where the branch has it; the deleted wall-002 has a dashed line, but no fill.
  expect(filled(incoming, "marks")).toEqual([[expect.any(String), 100, -1]]);
  expect(asked(meshes)).toEqual([[moved.geometryKey]]);
});

test("the Compare Mode of a floor plan fills what was deleted with the triangles of the base, and fetches no mesh for it (#664)", async () => {
  const backend = twoWallsBackend();
  const meshes = shiftedTriangles(backend);
  const plan = await withVariante(backend, "Verschoben", async () => {
    expect((await backend.moveObjects(["wall-001"], [0, -1])).status).toBe("ok");
  });
  const branch = await backend.branchScene("variante", "storey-ground", null);
  if (branch.status !== "ok") {
    throw new Error(branch.error.message);
  }
  const moved = branch.data.planKeys!.find(({ entityId }) => entityId === "wall-001")!;
  fireEvent.click(plan, clientPoint(plan, { x: 1, y: 3 }, viewportContent(plan)!.centre));
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  meshes.mockClear();

  fireEvent.click(compareSwitch(plan));
  fireEvent.change(await baseChoice(plan), { target: { value: "branch:variante" } });

  await waitFor(() =>
    expect(viewportContent(plan)?.comparison?.fromBase).toEqual(["wall-001", "wall-002"]),
  );
  // The old state of wall-001 is lines only, the deleted wall-002 is filled where the base has it.
  expect(filled(plan, "comparison")).toEqual([[expect.any(String), 100, 3]]);
  expect(asked(meshes)).toEqual([[moved.geometryKey]]);
});

test("a slab that a merge marks or that was deleted since the base is filled beside its cut-out, not over it (#664)", async () => {
  const backend = twoWallsBackend();
  const corner = (x: number, y: number) => ({ point: [x, y] as [number, number], bulge: 0 });
  // 4 × 2 m with a hole of 1 × 1 m; only `variante` has it.
  let slabId = "";
  const plan = await withVariante(backend, "Decke", async () => {
    const slab = await backend.createSlab({
      baseStorey: "storey-ground",
      outline: [corner(0, 5), corner(4, 5), corner(4, 7), corner(0, 7)],
      parameters: [],
    });
    if (slab.status !== "ok") {
      throw new Error(slab.error.message);
    }
    slabId = slab.data.state.scenes[0]!.slabs![0]!.entityId;
    const ring = [corner(1, 5.5), corner(2, 5.5), corner(2, 6.5), corner(1, 6.5)];
    expect((await backend.createSlabCutout({ slabId, ring })).status).toBe("ok");
  });
  /** What `layer` fills in `view`: the area, and whether it covers the hole and the slab beside it. */
  const slabIn = (view: HTMLElement, layer: "marks" | "comparison") => {
    const faces = drawnFaces(view, "fills", layer);
    return {
      area: Math.round(areaOfTriangles(faces) * 1e3) / 1e3,
      hole: covers(faces, [1.4, 6.1]),
      beside: covers(faces, [3.1, 6.2]),
    };
  };
  const open = { area: 7, hole: false, beside: true };

  fireEvent.click(compareSwitch(plan));
  fireEvent.change(await baseChoice(plan), { target: { value: "branch:variante" } });
  await waitFor(() => expect(viewportContent(plan)?.comparison?.fromBase).toEqual([slabId]));
  expect(slabIn(plan, "comparison")).toEqual(open);

  await branchMenu("variante", "In main mergen");
  const incoming = await screen.findByRole("img", { name: "Grundriss variante (hereinkommend)" });
  await waitFor(() => expect(viewportContent(incoming)?.marks).toHaveLength(1));
  expect(slabIn(incoming, "marks")).toEqual(open);
});

test("the floor plan and that of another branch draw the triangles of the backend (#663)", async () => {
  const backend = twoWallsBackend();
  shiftedTriangles(backend);
  /** Clicks wall-001, which lies on `y` in `view`; its tint is where the backend says. */
  const expectBackendTriangles = async (view: HTMLElement, y: number) => {
    await waitFor(() => expect(viewportContent(view)?.objectIds).toHaveLength(2));
    fireEvent.click(view, clientPoint(view, { x: 1, y }, viewportContent(view)!.centre));
    await waitFor(() => expect(viewportContent(view)?.highlightedIds).toEqual(["wall-001"]));
    const lefts = drawnFaces(view, "highlightedAreas").flatMap(({ corners }) =>
      corners.map(([x]) => x),
    );
    expect(Math.min(...lefts)).toBeCloseTo(100, 3);
  };
  const plan = await withVariante(backend, "Verschoben", async () => {
    expect((await backend.moveObjects(["wall-001"], [0, -1])).status).toBe("ok");
  });
  await expectBackendTriangles(plan, 0);

  await branchMenu("variante", "View auf Branch öffnen");
  await expectBackendTriangles(
    await screen.findByRole("img", { name: "Grundriss Erdgeschoss · variante" }),
    -1,
  );
});

/** The open set of an order that creates wall-004, moves wall-002 and deletes wall-003. */
function openSet(): AiOpenSet {
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-004", start: { x: 4, y: 0 }, end: { x: 4, y: 3 } },
    { entityId: "wall-002", start: { x: 0, y: 3.5 }, end: { x: 4, y: 3.5 } },
    { entityId: "wall-003", start: { x: 0, y: 6 }, end: { x: 4, y: 6 } },
  ]);
  const proposed: Record<string, ChangeOperation> = {
    "wall-004": "created",
    "wall-002": "updated",
    "wall-003": "deleted",
  };
  scene.walls = scene.walls.map((wall) => ({ ...wall, proposed: proposed[wall.entityId] }));
  scene.meshes = scene.meshes.map((mesh) => ({ ...mesh, proposed: proposed[mesh.entityId] }));
  return {
    order: "Räum auf",
    entries: Object.entries(proposed).map(([entityId, operation], index) => ({
      number: index + 1,
      title: `Eintrag ${entityId}`,
      status: "open",
      acceptable: true,
      dependsOn: [],
      changes: [{ entityId, label: `Wand ${entityId}`, operation }],
      warnings: [],
    })),
    preview: { scenes: [scene], allStoreysScene: { meshes: scene.meshes, surfaces: [] } },
  };
}

function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
      { entityId: "wall-003", start: { x: 0, y: 6 }, end: { x: 4, y: 6 } },
    ]),
  ];
  return project;
}

test("the preview of the AI asks only for what it creates or changes, and a deleted component shares its mesh and its triangles with the model", async () => {
  const set = openSet();
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
    ai: { replies: [{ lines: [{ kind: "ai", text: "Vorschlag fertig." }], openSet: set }] },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  const meshes = vi.spyOn(backend, "meshes");
  const view = await openThreeD();
  const chat = screen.getByRole("region", { name: "KI" });
  const input = within(chat).getByRole("textbox", { name: "Nachricht an die KI" });
  fireEvent.change(input, { target: { value: "Räum auf" } });
  fireEvent.keyDown(input, { key: "Enter" });

  await waitFor(() =>
    expect(modelViewportContent(view)?.proposed.map(({ entityId }) => entityId)).toEqual([
      "wall-004",
      "wall-002",
      "wall-003",
    ]),
  );
  const previewed = set.preview.allStoreysScene.meshes;
  // Like the core the preview names the triangles of its floor plan (#664).
  const planKeys = (await backend.aiOpenSet())!.preview.scenes[0]!.planKeys!;
  expect(planKeys.map(({ entityId }) => entityId)).toEqual(["wall-004", "wall-002", "wall-003"]);
  expect(asked(meshes)).toEqual([
    [
      ...previewed.slice(0, 2).map(({ meshKey }) => meshKey),
      ...planKeys.slice(0, 2).map(({ geometryKey }) => geometryKey!),
    ].sort(),
  ]);
  expect(resources(view).built).toBe(5);
  expect(resources(view).geometries.map(({ edges }) => edges.length)).toEqual(Array(5).fill(72));

  // Rejected, the preview and its meshes go.
  fireEvent.click(await within(chat).findByRole("button", { name: "Alle ablehnen" }));
  await waitFor(() => expect(modelViewportContent(view)?.proposed).toEqual([]));
  expect(resources(view).geometries).toHaveLength(3);
});

// --- The store itself -------------------------------------------------------------------------

test("what a view holds stays, however small the limit, until every view released it", async () => {
  const backend = twoWallsBackend();
  const state = await backend.openProject("C:\\Projekte\\Musterhaus");
  if (state.status !== "ok") {
    throw new Error(state.error.message);
  }
  const [first, second] = state.data.allStoreysScene.meshes.map(({ meshKey }) => meshKey);
  const store = new MeshStore((keys) => backend.meshes(keys), 0);

  const one = await store.load([first!, second!]);
  const other = await store.load([second!]);
  expect(store.geometry(first!)).toBeDefined();
  one?.release();
  one?.release();

  expect(store.geometry(first!)).toBeUndefined();
  expect(store.geometry(second!)).toBeDefined();
  other?.release();
  expect(store.geometry(second!)).toBeUndefined();

  // Closed, no view shows anything any more.
  await store.load([first!]);
  store.release();
  expect(store.geometry(first!)).toBeUndefined();
});

test("a view whose meshes the backend does not know gets no hold and the user is told, unless the project was closed", async () => {
  let answer = (_: FoundMeshes) => {};
  const store = new MeshStore(() => new Promise((resolve) => (answer = resolve)));
  const told: string[] = [];
  store.onFailure((message) => told.push(message));

  const unknown = store.load(["a"]);
  answer({ meshes: new Map(), plans: new Map(), missing: ["a"] });
  expect(await unknown).toBeNull();
  expect(told).toEqual(["Eine Ansicht lässt sich nicht zeichnen."]);

  const closed = store.load(["a"]);
  store.release();
  answer({ meshes: new Map(), plans: new Map(), missing: ["a"] });
  expect(await closed).toBeNull();
  expect(told).toHaveLength(1);
});
