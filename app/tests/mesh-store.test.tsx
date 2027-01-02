import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type {
  CornerMove,
  ErrorMessage,
  FoundMeshes,
  ProjectState,
  Result,
  SceneMesh,
} from "../src/backend/BackendClient";
import { BackendGuard } from "../src/backend/BackendGuard";
import { MeshStore } from "../src/backend/MeshStore";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { receivedState, takeUnshown } from "../src/profile";
import { Viewport, viewportContent } from "../src/viewport";
import { geometriesOf } from "./meshSupport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

/*
 * Der Mesh-Store der UI (#620, Seam C): Er holt mit `meshes` nur die Geometrie, die er noch nicht
 * hat, ein Aufruf je Zustand, und ein Zustand erreicht die Ansichten erst, wenn alle seine Meshes
 * da sind. Ein überholter Zustand erreicht sie nie, ein fehlgeschlagener lässt das letzte gute
 * Bild stehen.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
  takeUnshown();
});

/**
 * Musterhaus: wall-001 from (0, 0) to (4, 0), at its end linked with wall-002 up to (4, 3),
 * wall-003 on y = 6 for itself, and slab-001 beside them.
 */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    { entityId: "wall-002", start: { x: 4, y: 0 }, end: { x: 4, y: 3 } },
    { entityId: "wall-003", start: { x: 0, y: 6 }, end: { x: 4, y: 6 } },
  ]);
  scene.walls[0]!.connections.end.push({ wallId: "wall-002", end: "start" });
  scene.walls[1]!.connections.start.push({ wallId: "wall-001", end: "end" });
  const outline: [number, number][] = [
    [10, 0],
    [14, 0],
    [14, 3],
    [10, 3],
  ];
  project.scenes = [
    {
      ...scene,
      slabs: [
        {
          entityId: "slab-001",
          outline: outline.map((point) => ({ point, bulge: 0 })),
          thickness: 0.25,
          top: 0,
        },
      ],
      meshes: [...scene.meshes, mockSlabMesh("slab-001", outline, 0, 0.25)],
    },
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

function ok<T>(result: Result<T, ErrorMessage>): T {
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

/** The keys of the meshes and floor plans of the components `entityIds` in `state`, sorted. */
function keysOf(state: ProjectState, entityIds: readonly string[]): string[] {
  const own = ({ entityId }: { entityId: string }) => entityIds.includes(entityId);
  const plans = state.scenes.flatMap(({ planKeys }) => planKeys ?? []).filter(own);
  return [
    ...state.allStoreysScene.meshes.filter(own).map(({ meshKey }) => meshKey),
    ...plans.map(({ geometryKey }) => geometryKey!),
  ].sort();
}

const ALL = ["slab-001", "wall-001", "wall-002", "wall-003"];

/** The keys of each call of the spied `meshes`, each sorted. */
function asked(spy: { mock: { calls: (readonly [readonly string[]])[] } }): string[][] {
  return spy.mock.calls.map(([keys]) => [...keys].sort());
}

/** Musterhaus opened through the guard, as the components reach the backend. */
async function opened() {
  const backend = musterhausBackend();
  const meshes = vi.spyOn(backend, "meshes");
  const guard = new BackendGuard(backend);
  const state = ok(await guard.client.openProject(FOLDER));
  return { backend, guard, meshes, state };
}

/** Lets `meshes` of `backend` answer only when told: `answer(n)` answers the n-th call held. */
function holdMeshes(backend: MockBackendClient) {
  const real = backend.meshes.bind(backend);
  const held: { answer: () => void; fail: (reason: unknown) => void }[] = [];
  const spy = vi.spyOn(backend, "meshes").mockImplementation(
    (keys) =>
      new Promise<FoundMeshes>((resolve, reject) => {
        held.push({ answer: () => resolve(real(keys)), fail: reject });
      }),
  );
  return { spy, held };
}

/** Lets everything that only waits for answered promises go on. */
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

/** `store` has the geometry `backend` has for each of `meshes`. */
async function expectGeometryOf(
  store: MeshStore,
  backend: MockBackendClient,
  meshes: readonly SceneMesh[],
): Promise<void> {
  expect(meshes.map(({ meshKey }) => store.geometry(meshKey))).toEqual(
    await geometriesOf(backend, meshes),
  );
}

test("opening asks once for every mesh, a change only for those of the wall, its partner and the slab it changes", async () => {
  const { backend, guard, meshes, state } = await opened();
  expect(asked(meshes)).toEqual([keysOf(state, ALL)]);
  await expectGeometryOf(guard.meshStore, backend, state.allStoreysScene.meshes);
  meshes.mockClear();

  const corner: CornerMove = { corner: { wallId: "wall-001", end: "end" }, target: [4.5, 0] };
  const cornered = ok(await guard.client.moveCorner(corner)).state;
  const moved = ok(await guard.client.moveObjects(["wall-003", "slab-001"], [0, -1])).state;

  expect(asked(meshes)).toEqual([
    keysOf(cornered, ["wall-001", "wall-002"]),
    keysOf(moved, ["wall-003", "slab-001"]),
  ]);
  await expectGeometryOf(guard.meshStore, backend, moved.allStoreysScene.meshes);
});

test("the store has the triangles of every floor plan of the state it holds (#662)", async () => {
  const { guard, meshes, state } = await opened();

  for (const { entityId, geometryKey } of state.scenes[0]!.planKeys!) {
    const plan = guard.meshStore.planGeometry(geometryKey!)!;
    const own = <T extends { entityId: string }>(pieces: readonly T[]) =>
      pieces.filter((piece) => piece.entityId === entityId);
    expect(plan.fills).toHaveLength(own(state.scenes[0]!.cutPolygons).length);
    expect(plan.outlines).toHaveLength(own(state.scenes[0]!.outlines).length);
    // Numbers of its own, not the bytes of the whole answer.
    expect(plan.positions.buffer.byteLength).toBe(plan.positions.byteLength);
    // A mesh and a floor plan are not taken for one another.
    expect(guard.meshStore.geometry(geometryKey!)).toBeUndefined();
  }
  const [{ meshKey }] = state.allStoreysScene.meshes as [SceneMesh];
  expect(guard.meshStore.planGeometry(meshKey)).toBeUndefined();
  meshes.mockClear();

  // Only the bodies are another height; the floor plan keeps its triangles.
  const higher = ok(
    await guard.client.changeObjectParameters(["wall-003"], [{ key: "height", value: 3 }]),
  ).state;

  const mesh = higher.allStoreysScene.meshes.find(({ entityId }) => entityId === "wall-003")!;
  expect(asked(meshes)).toEqual([[mesh.meshKey]]);
});

test("a state without a new mesh asks for none: a lock, and a branch and back", async () => {
  const { guard, meshes } = await opened();
  meshes.mockClear();

  ok(await guard.client.changeAiAccess(["wall-001"], "locked"));
  expect(meshes).not.toHaveBeenCalled();

  ok(await guard.client.createBranch("variante", null));
  ok(await guard.client.switchBranch("variante", { kind: "discard" }));
  ok(await guard.client.moveObjects(["wall-003"], [0, 1]));
  ok(await guard.client.modelCommit("Wand verschoben", ""));
  meshes.mockClear();
  ok(await guard.client.switchBranch("main", null));
  ok(await guard.client.switchBranch("variante", null));

  expect(meshes).not.toHaveBeenCalled();
});

test("a mesh on its way for one state is not asked for again by the next, which has it too", async () => {
  const backend = musterhausBackend();
  const { spy, held } = holdMeshes(backend);
  const guard = new BackendGuard(backend);

  const opening = guard.client.openProject(FOLDER);
  await settle();
  const reading = guard.client.projectState();
  await settle();
  expect(spy).toHaveBeenCalledTimes(1);
  held[0]!.answer();

  const [first, second] = [ok(await opening), ok(await reading)];
  // Both callers have the newer state.
  expect(first).toBe(second);
  expect(guard.meshStore.holds(second)).toBe(true);
});

test("meshes another state asked for in vain are asked for again", async () => {
  const backend = musterhausBackend();
  const { spy, held } = holdMeshes(backend);
  const guard = new BackendGuard(backend);
  const failures: string[] = [];
  guard.meshStore.onFailure((message) => failures.push(message));

  void guard.client.openProject(FOLDER);
  await settle();
  const reading = guard.client.projectState();
  await settle();
  held[0]!.fail(new Error("Die Mesh-Daten sind unvollständig."));
  await settle();
  expect(spy).toHaveBeenCalledTimes(2);
  held[1]!.answer();

  expect(guard.meshStore.holds(ok(await reading))).toBe(true);
  // The state that failed was already replaced: nothing to tell.
  expect(failures).toEqual([]);
});

test("what no state uses any more is given back above the limit, the longest unused first, and asked for again", async () => {
  const backend = musterhausBackend();
  const state = ok(await backend.openProject(FOLDER));
  const meshes = vi.spyOn(backend, "meshes");
  const bytes = async (keys: string[]) => {
    const found = await backend.meshes(keys);
    return [...found.meshes.values(), ...found.plans.values()]
      .flatMap((geometry) => Object.values(geometry).filter(ArrayBuffer.isView))
      .reduce((sum, numbers) => sum + numbers.byteLength, 0);
  };
  const wall = await bytes(keysOf(state, ["wall-003"]));
  // Room for the state and one more wall.
  const store = new MeshStore((keys) => backend.meshes(keys), (await bytes(keysOf(state, ALL))) + wall);
  await store.ready(state);
  const once = ok(await backend.moveObjects(["wall-003"], [0, 1])).state;
  await store.ready(once);
  expect(store.holds(state)).toBe(true);
  const twice = ok(await backend.moveObjects(["wall-003"], [0, 1])).state;
  await store.ready(twice);

  expect(store.holds(state)).toBe(false);
  expect(store.holds(once)).toBe(true);
  expect(store.holds(twice)).toBe(true);
  meshes.mockClear();
  await store.ready(state);
  expect(asked(meshes)).toEqual([keysOf(state, ["wall-003"])]);
  await expectGeometryOf(store, backend, state.allStoreysScene.meshes);
});

test("the meshes of the state shown stay, however small the limit", async () => {
  const backend = musterhausBackend();
  const state = ok(await backend.openProject(FOLDER));
  const store = new MeshStore((keys) => backend.meshes(keys), 0);

  await store.ready(state);

  expect(store.holds(state)).toBe(true);
  // Closed, nothing shows them any more.
  store.release();
  expect(store.holds(state)).toBe(false);
});

test("the meshes only a Saved View or what shows through a floor plan has are fetched too", async () => {
  const backend = musterhausBackend();
  const opened = ok(await backend.openProject(FOLDER));
  const [ground] = opened.scenes;
  const only = (entityId: string) => ({
    ...ground!,
    meshes: ground!.meshes.filter((mesh) => mesh.entityId === entityId),
  });
  const state: ProjectState = {
    ...opened,
    allStoreysScene: { ...opened.allStoreysScene, meshes: [] },
    scenes: [only("wall-001")],
    viewScenes: [
      { viewId: "saved-view-001", scene: only("wall-002"), sceneBelow: only("wall-003") },
    ],
    scenesBelow: [{ storeyId: ground!.storeyId, scene: only("slab-001") }],
  };
  const meshes = vi.spyOn(backend, "meshes");
  const store = new MeshStore((keys) => backend.meshes(keys));

  await store.ready(state);

  expect(asked(meshes)).toEqual([keysOf(opened, ALL)]);
  expect(store.holds(state)).toBe(true);
});

test("a mesh of the store keeps only its own numbers in memory, not the whole answer", async () => {
  const { guard, state } = await opened();

  for (const { meshKey } of state.allStoreysScene.meshes) {
    const { positions, normals, indices, edges } = guard.meshStore.geometry(meshKey)!;
    for (const numbers of [positions, normals, indices, edges]) {
      expect(numbers.buffer.byteLength).toBe(numbers.byteLength);
    }
  }
});

test("a command reaches the profile of a view only with the meshes of its state", async () => {
  const backend = musterhausBackend();
  const { held } = holdMeshes(backend);
  const guard = new BackendGuard(backend);
  const sent = { command: "openProject", start: 1 };
  const openProject = backend.openProject.bind(backend);
  vi.spyOn(backend, "openProject").mockImplementation(async (folder) => {
    const answer = await openProject(folder);
    receivedState(sent);
    return answer;
  });

  const opening = guard.client.openProject(FOLDER);
  await settle();
  expect(takeUnshown()).toEqual([]);
  held[0]!.answer();
  await opening;

  expect(takeUnshown()).toEqual([sent]);
});

// --- With the whole UI -------------------------------------------------------------------------

/**
 * Musterhaus with wall-001 from (0, 0) to (2, 0) and wall-002 from (2, 0) to (4, 0): the plan
 * shows it around (2, 0) at 160 px per metre, so the body of a wall is wide enough to be hit
 * beside its reference line.
 */
function twoWallsBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 2, y: 0 } },
      { entityId: "wall-002", start: { x: 2, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

const CENTRE: Metres = { x: 2, y: 0 };
/** How far {@link moveWall002} moves wall-002 along y. */
const MOVED = -0.619;

/** The y of the axis start of `entityId` in every scene a floor plan was given since. */
function shownPlaces(entityId: string): () => (number | undefined)[] {
  const setScene = vi.spyOn(Viewport.prototype, "setScene");
  return () =>
    setScene.mock.calls.map(
      ([scene]) => scene.walls?.find((wall) => wall.entityId === entityId)?.axis[0][1],
    );
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

const clickAt = (plan: HTMLElement, point: Metres) =>
  fireEvent.click(plan, clientPoint(plan, point, CENTRE));

/** Selects wall-002 on its body and moves it with two more clicks. */
function moveWall002(plan: HTMLElement): void {
  clickAt(plan, { x: 3, y: -0.03125 });
  clickAt(plan, { x: 2.50625, y: 0.1 });
  clickAt(plan, { x: 3.03125, y: -0.51875 });
}

/** Selects wall-001 and deletes it. */
function deleteWall001(plan: HTMLElement): void {
  clickAt(plan, { x: 1, y: -0.03125 });
  fireEvent.keyDown(document.body, { key: "Delete" });
}

const undoKey = () => fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });

test("a state reaches the views only with all its meshes, and one replaced meanwhile never", async () => {
  const backend = twoWallsBackend();
  const plan = await openPlan(backend);
  const places = shownPlaces("wall-002");
  const { spy, held } = holdMeshes(backend);
  const moveObjects = vi.spyOn(backend, "moveObjects");

  moveWall002(plan);
  expect(moveObjects).toHaveBeenCalledOnce();
  await waitFor(() => expect(spy).toHaveBeenCalledTimes(1));
  await settle();
  // Its meshes are not there: the picture is the one before.
  expect(places().every((y) => y === 0)).toBe(true);
  expect(viewportContent(plan)?.objectIds).toContain("wall-002");

  // Rückgängig at once: its state needs no new mesh and is there first.
  const undo = vi.spyOn(backend, "undo");
  undoKey();
  await waitFor(() => expect(undo).toHaveBeenCalledOnce());
  await settle();
  held[0]!.answer();
  await settle();

  expect(places().every((y) => y === 0)).toBe(true);
  const state = ok(await backend.projectState());
  expect(state.undo).toBeNull();
  expect(state.scenes[0]!.walls.find(({ entityId }) => entityId === "wall-002")!.axis[0][1]).toBe(0);
});

test("without a newer state the move is shown once its meshes are there", async () => {
  const backend = twoWallsBackend();
  const plan = await openPlan(backend);
  const places = shownPlaces("wall-002");
  const { spy, held } = holdMeshes(backend);

  moveWall002(plan);
  await waitFor(() => expect(spy).toHaveBeenCalledTimes(1));
  held[0]!.answer();

  await waitFor(() => expect(places().at(-1)).toBeCloseTo(MOVED));
});

test("if the meshes cannot be fetched, the user reads why, the last picture stays, and the next state tries again", async () => {
  const backend = twoWallsBackend();
  const plan = await openPlan(backend);
  const places = shownPlaces("wall-002");
  const meshes = vi.spyOn(backend, "meshes");
  meshes.mockRejectedValueOnce(new Error("Die Mesh-Daten sind unvollständig."));

  moveWall002(plan);

  expect(await screen.findByRole("alert")).toHaveTextContent("Die Mesh-Daten sind unvollständig.");
  expect(places().every((y) => y === 0)).toBe(true);
  meshes.mockClear();
  // The next state has the wall at its new place too.
  const state = ok(await backend.projectState());
  deleteWall001(plan);

  await waitFor(() => expect(places().at(-1)).toBeCloseTo(MOVED));
  expect(asked(meshes)).toEqual([keysOf(state, ["wall-002"])]);
});

test("a key the backend does not know either leaves the last picture until a new state comes", async () => {
  const backend = twoWallsBackend();
  const plan = await openPlan(backend);
  const places = shownPlaces("wall-002");
  const meshes = vi.spyOn(backend, "meshes");
  meshes.mockImplementationOnce((keys) =>
    Promise.resolve({ meshes: new Map(), plans: new Map(), missing: [...keys] }),
  );

  moveWall002(plan);
  await waitFor(() => expect(meshes).toHaveBeenCalledOnce());
  await settle();

  expect(places().every((y) => y === 0)).toBe(true);
  expect(screen.queryByRole("alert")).toBeNull();

  deleteWall001(plan);

  await waitFor(() => expect(places().at(-1)).toBeCloseTo(MOVED));
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-002"]);
});

test("a project whose meshes cannot be fetched does not open; the start screen says why", async () => {
  const backend = twoWallsBackend();
  vi.spyOn(backend, "meshes").mockRejectedValueOnce("Verbindung getrennt");
  render(<App backend={backend} />);
  const project = await screen.findByRole("button", { name: /Musterhaus/ });
  fireEvent.click(project);

  expect(await screen.findByRole("alert")).toHaveTextContent("Verbindung getrennt");
  expect(screen.queryByRole("img", { name: "Grundriss Erdgeschoss" })).toBeNull();

  await waitFor(() => expect(project).toBeEnabled());
  fireEvent.click(project);
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(within(plan.closest<HTMLElement>("[role='tabpanel']")!).getByRole("img")).toBe(plan);
});
