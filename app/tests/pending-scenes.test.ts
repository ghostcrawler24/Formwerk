import { afterEach, expect, test, vi } from "vitest";

import type { ErrorMessage, ProjectState, Result } from "../src/backend/BackendClient";
import { BackendGuard } from "../src/backend/BackendGuard";
import type { MockBackendClient } from "../src/backend/MockBackendClient";
import { complete } from "./displaySupport";
import { FOLDER, holdDrawing, musterhausBackend } from "./pendingSupport";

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

const drawnWalls = (state: ProjectState) =>
  state.scenes.map(({ outlines }) => [...new Set(outlines.map(({ entityId }) => entityId))]);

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
  const { backend } = await opened();
  const drawing = vi.spyOn(backend, "drawPending");

  await new Promise((resolve) => setTimeout(resolve, 20));

  expect(drawing).not.toHaveBeenCalled();
});

test("der Rest kommt nacheinander, nie zwei zugleich, und ergibt den vollständigen Zustand", async () => {
  const { backend, drawn, listen } = await opened();
  const drawing = holdDrawing(backend);
  listen();

  for (let asked = 1; drawn.at(-1)?.pending !== undefined || drawn.length === 0; asked++) {
    await vi.waitFor(() => expect(drawing.waiting()).toBe(1));
    expect(drawing.spy).toHaveBeenCalledTimes(asked);
    const before = drawn.length;
    drawing.deliver();
    await vi.waitFor(() => expect(drawn.length > before || drawing.waiting() === 1).toBe(true));
  }

  expect(drawn.map(missing).slice(0, 2)).toEqual([["storey-roof"], []]);
  const complete = await opened(musterhausBackend(false));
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
  await vi.waitFor(() => expect(drawn.at(-1)?.pending).toBeUndefined());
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

  await vi.waitFor(() => expect(drawn.at(-1)?.pending).toBeUndefined());
  expect(drawn.every(({ scenes }) => scenes[0]!.walls.length === 2)).toBe(true);
  expect(drawn.every(({ sceneRevision }) => sceneRevision > state.sceneRevision)).toBe(true);
  expect(content(drawn.at(-1)!)).toEqual(content(ok(await backend.projectState())));
});

test("nach einer Änderung behält 3D die Körper, bis die neuen da sind", async () => {
  const { backend, guard, drawn, listen } = await opened();
  listen();
  await vi.waitFor(() => expect(drawn.at(-1)?.pending).toBeUndefined());
  const drawing = holdDrawing(backend);

  const { state } = ok(
    await guard.client.changeObjectParameters(["wall-001"], [{ key: "height", value: 2.5 }]),
  );

  const idsOf = ({ allStoreysScene }: ProjectState) =>
    allStoreysScene.meshes.map(({ entityId }) => entityId).sort();
  expect(state.pending?.model).toBe(true);
  expect(idsOf(state)).toEqual(["wall-001", "wall-002", "wall-003"]);
  drawing.deliverAll();
  await vi.waitFor(() => expect(drawn.at(-1)?.pending).toBeUndefined());
  expect(content(drawn.at(-1)!)).toEqual(content(ok(await backend.projectState())));
});

test("ein gelöschtes Bauteil behält 3D nicht", async () => {
  const { backend, guard, drawn, listen } = await opened();
  listen();
  await vi.waitFor(() => expect(drawn.at(-1)?.pending).toBeUndefined());
  holdDrawing(backend);

  const { state } = ok(await guard.client.deleteObjects(["wall-002"]));

  expect(state.allStoreysScene.meshes.map(({ entityId }) => entityId)).not.toContain("wall-002");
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

  await vi.waitFor(() => expect(drawn.at(-1)?.pending).toBeUndefined());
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
  disconnect();
});
