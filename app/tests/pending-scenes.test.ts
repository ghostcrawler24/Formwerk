import { afterEach, expect, test, vi } from "vitest";

import type { ErrorMessage, ProjectState, Result } from "../src/backend/BackendClient";
import { BackendGuard } from "../src/backend/BackendGuard";
import { LastState } from "../src/backend/DisplayChange";
import type { MockBackendClient } from "../src/backend/MockBackendClient";
import { complete } from "./displaySupport";
import { FOLDER, holdDrawing, musterhausBackend, OTHER_FOLDER } from "./pendingSupport";

/*
 * Das gezeigte Geschoss zuerst, die übrigen im Hintergrund (#667): Die Antwort hat den gezeigten
 * Grundriss, der Rest kommt Stück für Stück als weiterer Zustand, nie zwei zugleich und nie über
 * einen neueren. Was die Ansichten daraus machen: `pending-views.test.tsx`.
 */

afterEach(() => {
  vi.restoreAllMocks();
});

function ok<T>(result: Result<T, ErrorMessage>): T {
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

const wall = (y: number) => ({
  baseStorey: "storey-ground",
  start: [0, y] as [number, number],
  end: [4, y] as [number, number],
  parameters: [],
  connections: { start: [], end: [] },
});

/** Musterhaus opened through the guard, and every state drawn behind, in `drawn`. */
async function opened(backend: MockBackendClient = musterhausBackend()) {
  const guard = new BackendGuard(backend);
  const state = ok(await guard.client.openProject(FOLDER));
  const drawn: ProjectState[] = [];
  const listen = () => guard.onDrawn((next) => void drawn.push(next));
  return { backend, guard, state, drawn, listen };
}

/** The IDs of the Storeys whose floor plan is not drawn in `state`. */
const missing = ({ pending }: ProjectState) => pending?.plans.map(({ id }) => id) ?? [];

/** Waits until the last of the states `drawn` lacks nothing. */
async function allDrawn(drawn: readonly ProjectState[]): Promise<void> {
  await vi.waitFor(() => {
    expect(drawn).not.toEqual([]);
    expect(drawn.at(-1)!.pending).toBeUndefined();
  });
}

const drawnWalls = (state: ProjectState) =>
  state.scenes.map(({ outlines }) => [...new Set(outlines.map(({ entityId }) => entityId))]);

/** The IDs of the components with a body in 3D in `state`, sorted. */
const idsOf = ({ allStoreysScene }: ProjectState) =>
  allStoreysScene.meshes.map(({ entityId }) => entityId).sort();

/** `state` as far as it does not count the answers before it. */
const content = ({ sceneRevision: _, ...state }: ProjectState) =>
  complete({ sceneRevision: 0, ...state });

test("der erste Zustand hat den Grundriss des Erdgeschosses, die übrigen nur ihre Bauteile", async () => {
  const { state } = await opened();

  expect(missing(state)).toEqual(["storey-upper", "storey-roof"]);
  expect(state.pending?.model).toBe(true);
  expect(drawnWalls(state)).toEqual([["wall-001"], [], []]);
  expect(state.scenes.map(({ walls }) => walls.length)).toEqual([1, 1, 1]);
  expect(state.scenes.map(({ parts }) => parts.map(({ entityId }) => entityId))).toEqual([
    ["wall-001"],
    ["wall-002"],
    ["wall-003"],
  ]);
  expect(state.allStoreysScene.meshes).toEqual([]);
});

test("ohne jemanden, der sie nimmt, wird nichts nachgeholt", async () => {
  const { backend, drawn, listen } = await opened();
  const drawing = vi.spyOn(backend, "drawPending");

  await new Promise((resolve) => setTimeout(resolve, 20));

  expect(drawing).not.toHaveBeenCalled();
  listen();
  await allDrawn(drawn);
  expect(drawing).toHaveBeenCalled();
});

test("der erste Zustand hat auch die Unterlage des gezeigten Grundrisses", async () => {
  const { state } = await opened(musterhausBackend({ cellar: true }));

  expect(missing(state)).toEqual(["storey-upper", "storey-roof"]);
  expect(drawnWalls(state)).toEqual([["wall-001"], [], [], ["wall-004"]]);
});

test("der Rest kommt nacheinander, nie zwei zugleich, und ergibt den vollständigen Zustand", async () => {
  const { backend, guard, drawn, listen } = await opened();
  const drawing = holdDrawing(backend);
  listen();

  for (let asked = 1; drawn.at(-1)?.pending !== undefined || drawn.length === 0; asked++) {
    await vi.waitFor(() => expect(drawing.waiting()).toBe(1));
    // Another reason to draw does not ask a second time.
    guard.show({ places: [{ kind: "storey", id: "storey-ground" }], model: false })();
    await new Promise((resolve) => setTimeout(resolve, 5));
    expect(drawing.spy).toHaveBeenCalledTimes(asked);
    const before = drawn.length;
    drawing.deliver();
    await vi.waitFor(() => expect(drawn.length > before || drawing.waiting() === 1).toBe(true));
  }

  expect(drawn.map(missing).slice(0, 2)).toEqual([["storey-roof"], []]);
  const complete = await opened(musterhausBackend({ defersDrawing: false }));
  expect(content(drawn.at(-1)!)).toEqual(content(complete.state));
  const calls = drawing.spy.mock.calls.length;
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(drawing.spy).toHaveBeenCalledTimes(calls);
});

test("was gezeigt wird, sagt ein Aufruf für alle Ansichten, und es kommt als Nächstes", async () => {
  const { backend, guard, drawn, listen } = await opened();
  const shows = vi.spyOn(backend, "showPlans");

  const hideGround = guard.show({
    places: [{ kind: "storey", id: "storey-ground" }],
    model: false,
  });
  guard.show({ places: [{ kind: "storey", id: "storey-roof" }], model: false });
  guard.show({ places: [{ kind: "storey", id: "storey-roof" }], model: true });
  await vi.waitFor(() => expect(shows).toHaveBeenCalledOnce());

  expect(shows).toHaveBeenCalledWith(
    [
      { kind: "storey", id: "storey-ground" },
      { kind: "storey", id: "storey-roof" },
    ],
    true,
  );
  hideGround();
  await vi.waitFor(() => expect(shows).toHaveBeenCalledTimes(2));
  expect(shows).toHaveBeenLastCalledWith([{ kind: "storey", id: "storey-roof" }], true);

  listen();
  await allDrawn(drawn);
  expect(missing(drawn[0]!)).toEqual(["storey-upper"]);
  // Then 3D, which is shown, before the floor plan nobody sees.
  expect(drawn[1]).toMatchObject({ pending: { model: false } });
  expect(missing(drawn[1]!)).toEqual(["storey-upper"]);
});

test("eine Lieferung für den Stand vor einer Änderung wird verworfen, der Rest kommt trotzdem", async () => {
  const { backend, guard, drawn, listen } = await opened();
  const drawing = holdDrawing(backend);
  listen();
  await vi.waitFor(() => expect(drawing.waiting()).toBe(1));

  // The change is answered while the delivery is on its way: the piece is in its state already.
  const { state } = ok(await guard.client.createWall(wall(3)));
  expect(state.scenes[0]!.walls).toHaveLength(2);
  drawing.deliverAll();

  await allDrawn(drawn);
  expect(drawn.every(({ scenes }) => scenes[0]!.walls.length === 2)).toBe(true);
  expect(drawn.every(({ sceneRevision }) => sceneRevision > state.sceneRevision)).toBe(true);
  expect(content(drawn.at(-1)!)).toEqual(content(ok(await backend.projectState())));
});

test("nach einer Änderung behält 3D die Körper, bis die neuen da sind", async () => {
  const { backend, guard, drawn, listen } = await opened();
  listen();
  await allDrawn(drawn);
  const drawing = holdDrawing(backend);

  const { state } = ok(
    await guard.client.changeObjectParameters(["wall-001"], [{ key: "height", value: 2.5 }]),
  );

  expect(state.pending?.model).toBe(true);
  expect(idsOf(state)).toEqual(["wall-001", "wall-002", "wall-003"]);
  drawn.length = 0;
  drawing.deliverAll();
  await allDrawn(drawn);
  expect(content(drawn.at(-1)!)).toEqual(content(ok(await backend.projectState())));
});

test("ein gelöschtes Bauteil behält 3D nicht", async () => {
  const { backend, guard, drawn, listen } = await opened();
  listen();
  await allDrawn(drawn);
  holdDrawing(backend);
  const height = [{ key: "height", value: 2.5 }];
  ok(await guard.client.changeObjectParameters(["wall-001", "wall-002"], height));

  const { state } = ok(await guard.client.deleteObjects(["wall-002"]));

  // The old body of wall-001 stays, as its new one is not built yet.
  expect(idsOf(state)).toEqual(["wall-001", "wall-003"]);
});

test("nach einem Fehler fragt niemand weiter, der nächste Zustand versucht es wieder", async () => {
  const { backend, guard, drawn, listen } = await opened();
  const drawing = vi
    .spyOn(backend, "drawPending")
    .mockResolvedValue({ status: "error", error: { message: "Nein." } });
  listen();
  await vi.waitFor(() => expect(drawing).toHaveBeenCalledOnce());
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(drawing).toHaveBeenCalledOnce();
  expect(drawn).toEqual([]);

  drawing.mockRestore();
  ok(await guard.client.createWall(wall(3)));

  await allDrawn(drawn);
});

test("passt keine Lieferung zum Stand, wird er einmal neu gelesen und dann aufgehört", async () => {
  const { backend, listen } = await opened();
  const real = backend.drawPending.bind(backend);
  const drawing = vi.spyOn(backend, "drawPending").mockImplementation(async () => {
    const change = ok(await real());
    return { status: "ok", data: { ...change, basedOn: -1 } };
  });
  const read = vi.spyOn(backend, "projectState");
  listen();

  await vi.waitFor(() => expect(drawing).toHaveBeenCalledTimes(2));
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(drawing).toHaveBeenCalledTimes(2);
  expect(read).toHaveBeenCalledOnce();
});

test("die Lieferungen zeigen keinen Fortschritt und sperren nichts", async () => {
  const { backend, guard, listen } = await opened();
  const drawing = holdDrawing(backend);
  listen();
  await vi.waitFor(() => expect(drawing.waiting()).toBe(1));
  const disconnect = guard.connect();

  expect(guard.shown()).toBeNull();
  expect(guard.refusal()).toBeNull();
  expect(guard.changePending()).toBe(false);
  // Nor does a change wait for the delivery.
  const { state } = ok(await guard.client.createWall(wall(3)));
  expect(state.scenes[0]!.walls).toHaveLength(2);
  expect(drawing.waiting()).toBe(1);
  disconnect();
});

test("nach einem Fehler holt auch ein Wechsel der Ansicht das Geschoss, mit einem Versuch", async () => {
  const { backend, guard, drawn, listen } = await opened();
  const drawing = vi
    .spyOn(backend, "drawPending")
    .mockResolvedValue({ status: "error", error: { message: "Nein." } });
  listen();
  await vi.waitFor(() => expect(drawing).toHaveBeenCalledOnce());
  const roof = { places: [{ kind: "storey", id: "storey-roof" } as const], model: false };

  const hide = guard.show(roof);
  await vi.waitFor(() => expect(drawing).toHaveBeenCalledTimes(2));
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(drawing).toHaveBeenCalledTimes(2);

  drawing.mockRestore();
  hide();
  guard.show(roof);
  await vi.waitFor(() => expect(missing(drawn[0]!)).toEqual(["storey-upper"]));
});

test("ein Stand, dessen Meshes fehlten, kommt beim nächsten Anlass noch einmal", async () => {
  const { backend, guard, drawn, listen } = await opened();
  const drawing = vi.spyOn(backend, "drawPending");
  const real = backend.meshes.bind(backend);
  let broken = true;
  vi.spyOn(backend, "meshes").mockImplementation((keys) =>
    broken && drawing.mock.calls.length >= 4 ? Promise.reject(new Error("Nein.")) : real(keys),
  );
  const failures = vi.fn();
  guard.meshStore.onFailure(failures);
  listen();

  // Two floor plans and two steps for the three bodies, whose meshes cannot be had.
  await vi.waitFor(() => expect(failures).toHaveBeenCalledOnce());
  expect(drawing).toHaveBeenCalledTimes(4);
  expect(drawn.at(-1)?.pending).toMatchObject({ plans: [], model: true });

  broken = false;
  guard.show({ places: [], model: true });

  await allDrawn(drawn);
  expect(idsOf(drawn.at(-1)!)).toEqual(["wall-001", "wall-002", "wall-003"]);
  expect(drawing).toHaveBeenCalledTimes(4);
});

test("antwortet der Core ohne jeden Fortschritt, hört das Nachholen auf", async () => {
  const { backend, state, drawn, listen } = await opened();
  const { sceneRevision, pending, geometryHints, storeys } = state;
  const drawing = vi.spyOn(backend, "drawPending").mockResolvedValue({
    status: "ok",
    data: {
      sceneRevision,
      basedOn: sceneRevision,
      knownSince: sceneRevision,
      scenes: [],
      gone: [],
      pending,
      geometryHints,
      storeys,
      views: [],
      savedViews: [],
      renovationFilter: "",
    },
  });
  listen();

  await vi.waitFor(() => expect(drawing).toHaveBeenCalledTimes(3));
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(drawing).toHaveBeenCalledTimes(3);
  expect(drawn).toEqual([]);
});

test("viele Körperschritte ohne neues Bild sind Fortschritt, solange ihre Zahl sinkt", async () => {
  const { backend, guard, drawn, listen } = await opened();
  // Twelve walls more, two bodies with each step.
  for (let y = 3; y < 15; y++) {
    ok(await guard.client.createWall(wall(y)));
  }
  const drawing = vi.spyOn(backend, "drawPending");
  listen();

  await allDrawn(drawn);

  // Two floor plans and fifteen bodies, which come as one state.
  expect(drawing).toHaveBeenCalledTimes(2 + 8);
  expect(drawn).toHaveLength(3);
});

test("Schließen während einer Lieferung: nichts kommt mehr", async () => {
  const { backend, guard, drawn, listen } = await opened();
  const drawing = holdDrawing(backend);
  const failures = vi.fn();
  guard.meshStore.onFailure(failures);
  listen();
  await vi.waitFor(() => expect(drawing.waiting()).toBe(1));

  await guard.client.closeProject();
  drawing.deliverAll();
  await new Promise((resolve) => setTimeout(resolve, 20));

  expect(drawn).toEqual([]);
  expect(drawing.spy).toHaveBeenCalledOnce();
  // Nor does anybody ask for the meshes of the closed project, which would be an error.
  expect(failures).not.toHaveBeenCalled();
});

test("ein anderes Projekt während einer Lieferung: nur seine Stücke kommen noch", async () => {
  const { backend, guard, drawn, listen } = await opened();
  const drawing = holdDrawing(backend);
  listen();
  await vi.waitFor(() => expect(drawing.waiting()).toBe(1));

  const other = ok(await guard.client.openProject(OTHER_FOLDER));
  drawing.deliverAll();

  expect(idsOf(other)).toEqual([]);
  await vi.waitFor(() => expect(drawn.at(-1)).toMatchObject({ folder: OTHER_FOLDER }));
  await allDrawn(drawn);
  expect(drawn.every(({ folder }) => folder === OTHER_FOLDER)).toBe(true);
});

test("Rückgängig während einer Lieferung gilt, und 3D behält dabei seine Körper", async () => {
  const { backend, guard, drawn, listen } = await opened();
  listen();
  await allDrawn(drawn);
  const drawing = holdDrawing(backend);
  ok(await guard.client.createWall(wall(3)));
  await vi.waitFor(() => expect(drawing.waiting()).toBe(1));

  const { state } = ok(await guard.client.undo());
  const before = drawn.length;
  drawing.deliverAll();

  expect(state.scenes[0]!.walls).toHaveLength(1);
  expect(idsOf(state)).toEqual(["wall-001", "wall-002", "wall-003"]);
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(drawn.slice(before).every(({ scenes }) => scenes[0]!.walls.length === 1)).toBe(true);
});

test("ein Pull während einer Lieferung gilt, und die Lieferung bringt nichts Altes zurück", async () => {
  const { backend, guard, drawn, listen } = await opened();
  const drawing = holdDrawing(backend);
  listen();
  await vi.waitFor(() => expect(drawing.waiting()).toBe(1));
  vi.spyOn(backend, "pullRemote").mockImplementation(async () => ({
    status: "ok",
    data: { kind: "fastForwarded", project: ok(await backend.createWall(wall(3))).state },
  }));

  ok(await guard.client.pullRemote(null));
  drawing.deliverAll();

  await allDrawn(drawn);
  expect(drawn.every(({ scenes }) => scenes[0]!.walls.length === 2)).toBe(true);
});

test("ein anderer Branch zeigt in 3D keine Körper des letzten", async () => {
  const { backend, guard, drawn, listen } = await opened();
  listen();
  await allDrawn(drawn);
  holdDrawing(backend);
  // On the other branch wall-001 is lower.
  vi.spyOn(backend, "switchBranch").mockImplementation(async () => ({
    status: "ok",
    data: ok(
      await backend.changeObjectParameters(["wall-001"], [{ key: "height", value: 2.5 }]),
    ).state,
  }));

  const state = ok(await guard.client.switchBranch("variante", null));

  expect(state.pending?.model).toBe(true);
  expect(idsOf(state)).toEqual(["wall-002", "wall-003"]);
  expect(state.allStoreysScene.parts.map(({ entityId }) => entityId)).toContain("wall-001");
});

test("alte Körper ohne Geometrie bleiben nicht, sonst ließe sich der Stand nicht zeigen", async () => {
  const backend = musterhausBackend();
  await backend.openProject(FOLDER);
  while (ok(await backend.drawPending()).pending != null);
  const before = ok(await backend.projectState());
  const after = ok(
    await backend.changeObjectParameters(["wall-001"], [{ key: "height", value: 2.5 }]),
  ).state;
  const old = before.allStoreysScene.meshes.find(({ entityId }) => entityId === "wall-001")!;

  const shownWith = (has: (meshKey: string) => boolean) => {
    const last = new LastState(has);
    last.take(before);
    return idsOf(last.take(after, true));
  };

  expect(shownWith(() => true)).toEqual(["wall-001", "wall-002", "wall-003"]);
  expect(shownWith((key) => key !== old.meshKey)).toEqual(["wall-002", "wall-003"]);
});

test("eine geöffnete Saved View bekommt ihren Grundriss, der Rest kommt danach", async () => {
  const { guard, drawn, listen } = await opened();
  const created = ok(
    await guard.client.createSavedView({ viewId: "view-003", name: "Umbau", scale: 50 }),
  );
  const { id } = created.state.savedViews![0]!;

  const state = ok(await guard.client.openSavedView(id));

  const wallsIn = ({ viewScenes }: ProjectState) =>
    viewScenes!.map(({ scene }) => [...new Set(scene.outlines.map(({ entityId }) => entityId))]);
  expect(wallsIn(state)).toEqual([["wall-003"]]);
  expect(state.pending).toBeDefined();
  listen();
  await allDrawn(drawn);
  expect(wallsIn(drawn.at(-1)!)).toEqual([["wall-003"]]);
});
