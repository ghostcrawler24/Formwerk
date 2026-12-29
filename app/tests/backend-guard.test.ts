import { expect, test, vi } from "vitest";

import type { ProjectState, PullOutcome, Result, ErrorMessage } from "../src/backend/BackendClient";
import { BackendGuard, CHANGE_PENDING } from "../src/backend/BackendGuard";
import { MockBackendClient } from "../src/backend/MockBackendClient";

// Der Wächter zwischen UI und Backend (#502): die Reihenfolge der Aufträge und welcher Stand
// gilt, wenn Antworten neben der Warteschlange (Pull) und aus ihr (Änderungen) sich überholen.

const FOLDER = "C:\\Projekte\\Musterhaus";

async function opened() {
  const backend = new MockBackendClient({ folders: { [FOLDER]: { files: [] } } });
  const guard = new BackendGuard(backend);
  const created = await guard.client.createProject(FOLDER);
  if (created.status === "error") {
    throw new Error(created.error.message);
  }
  const wall = (y: number) => ({
    baseStorey: created.data.storeys[0].id,
    start: [0, y] as [number, number],
    end: [4, y] as [number, number],
    parameters: [],
    connections: { start: [], end: [] },
  });
  return { backend, guard, wall, state: created.data };
}

const walls = (state: ProjectState) => state.scenes[0].walls.map((wall) => wall.entityId);

test("die späte Antwort eines Pull bringt den Stand vor einer Änderung nicht zurück", async () => {
  const { backend, guard, wall, state } = await opened();
  let answer: (outcome: Result<PullOutcome, ErrorMessage>) => void = () => {};
  vi.spyOn(backend, "pullRemote").mockReturnValue(
    new Promise((resolve) => {
      answer = resolve;
    }),
  );

  const pull = guard.client.pullRemote(null);
  await guard.client.createWall(wall(0));
  // The Pull loaded the project before the wall, but its answer comes after it.
  answer({ status: "ok", data: { kind: "fastForwarded", project: state } });

  const pulled = await pull;
  if (pulled.status === "error" || pulled.data.kind !== "fastForwarded") {
    throw new Error("fastForwarded expected");
  }
  expect(walls(pulled.data.project)).toEqual(["wall-001"]);
});

test("ohne Überschneidung wird der Stand nicht noch einmal gelesen", async () => {
  const { backend, guard, wall } = await opened();
  const read = vi.spyOn(backend, "projectState");

  await guard.client.createWall(wall(0));
  await Promise.all([guard.client.createWall(wall(2)), guard.client.undo()]);

  expect(read).not.toHaveBeenCalled();
});

test("mehrere Rückgängig als ein Schritt: eine Änderung dazwischen kommt erst danach", async () => {
  const { backend, guard, wall } = await opened();
  await guard.client.createWall(wall(0));
  await guard.client.createWall(wall(2));
  const sent: string[] = [];
  const undo = backend.undo.bind(backend);
  const createWall = backend.createWall.bind(backend);
  vi.spyOn(backend, "undo").mockImplementation(() => {
    sent.push("undo");
    return undo();
  });
  vi.spyOn(backend, "createWall").mockImplementation((next) => {
    sent.push("createWall");
    return createWall(next);
  });

  const undone = guard.inOrder(async (inTurn) => {
    await inTurn.undo();
    await inTurn.undo();
  });
  const created = guard.client.createWall(wall(4));
  await Promise.all([undone, created]);

  expect(sent).toEqual(["undo", "undo", "createWall"]);
});

test("das Installieren kommt erst nach einem Schritt aus mehreren Aufträgen, auch während eines Öffnens", async () => {
  const { backend, guard } = await opened();
  const sent: string[] = [];
  let read: () => void = () => {};
  vi.spyOn(backend, "undo").mockImplementation(async () => {
    sent.push("undo");
    return { status: "error", error: { message: "" } };
  });
  vi.spyOn(backend, "installUpdate").mockImplementation(async () => {
    sent.push("installUpdate");
    return { status: "ok", data: null };
  });
  vi.spyOn(backend, "openProject").mockReturnValue(new Promise(() => {}));

  const step = guard.inOrder(async (inTurn) => {
    await new Promise<void>((resolve) => {
      read = resolve;
    });
    await inTurn.undo();
  });
  void guard.client.openProject(FOLDER);
  const installed = guard.client.installUpdate();
  read();
  await step;

  expect(await installed).toEqual({ status: "ok", data: null });
  expect(sent).toEqual(["undo", "installUpdate"]);
});

test("eine Änderung mit Nummer eines Punkts wird abgelehnt, solange eine andere läuft", async () => {
  const { backend, guard, wall } = await opened();
  const edit = vi.spyOn(backend, "editSlabOutline");

  const created = guard.client.createWall(wall(0));
  const refused = await guard.client.editSlabOutline({
    slabId: "slab-001",
    ring: { kind: "outline" },
    operation: { kind: "deletePoint", index: 0 },
  });
  await created;

  expect(refused).toEqual({ status: "error", error: { message: CHANGE_PENDING } });
  expect(edit).not.toHaveBeenCalled();
});

test("eine abgestürzte Änderung hält die nächsten nicht auf", async () => {
  const { guard, wall } = await opened();

  await expect(guard.inOrder(() => Promise.reject(new Error("abgestürzt")))).rejects.toThrow();
  const result = await guard.client.createWall(wall(0));

  expect(result).toMatchObject({ status: "ok", data: { status: "accepted" } });
  expect(guard.changePending()).toBe(false);
});
