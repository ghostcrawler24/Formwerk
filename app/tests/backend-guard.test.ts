import { afterEach, expect, test, vi } from "vitest";

import type {
  BackendClient,
  ErrorMessage,
  ProgressAction,
  ProjectState,
  PullOutcome,
  Result,
} from "../src/backend/BackendClient";
import { ACTION_TEXTS, BackendGuard, CHANGE_PENDING, SHOWN_AFTER_MS } from "../src/backend/BackendGuard";
import { MockBackendClient } from "../src/backend/MockBackendClient";

// Der Wächter zwischen UI und Backend (#502): die Reihenfolge der Aufträge und welcher Stand
// gilt, wenn Antworten neben der Warteschlange (Pull) und aus ihr (Änderungen) sich überholen.

afterEach(() => {
  vi.useRealTimers();
});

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

test("die Antwort auf eine andere Darstellung bringt den ganzen Zustand, ohne ihn neu zu lesen (#666)", async () => {
  const { backend, guard, wall } = await opened();
  await guard.client.createWall(wall(0));
  const read = vi.spyOn(backend, "projectState");

  const answer = await guard.client.changeSavedView("view-001", [
    { setting: "combination", kind: "penSet", id: "pen-set-003" },
  ]);
  const filtered = await guard.client.chooseRenovationFilter("renovation-filter-003");

  expect(read).not.toHaveBeenCalled();
  if (answer.status === "error" || filtered.status === "error") {
    throw new Error("both are possible");
  }
  expect(answer.data.scenes[0].penSetId).toBe("pen-set-003");
  expect(walls(answer.data)).toEqual(["wall-001"]);
  expect(answer.data.allStoreysScene.meshes).toHaveLength(1);
  // 3D shows no new wall, the floor plan as before.
  expect(filtered.data.allStoreysScene.meshes).toEqual([]);
  expect(filtered.data.scenes[0]).toBe(answer.data.scenes[0]);
});

test("mehrere andere Darstellungen auf einmal bauen in ihrer Reihenfolge aufeinander auf (#666)", async () => {
  const { backend, guard, wall } = await opened();
  const read = vi.spyOn(backend, "projectState");
  void guard.client.createWall(wall(0));
  void guard.client.changeSavedView("view-001", [
    { setting: "combination", kind: "penSet", id: "pen-set-003" },
  ]);
  void guard.client.createWall(wall(3));
  void guard.client.chooseRenovationFilter("renovation-filter-003");
  const last = await guard.client.changeSavedView("view-001", [
    { setting: "combination", kind: "penSet", id: "pen-set-004" },
  ]);
  expect(read).not.toHaveBeenCalled();

  const state = await guard.client.projectState();
  if (last.status === "error" || state.status === "error") {
    throw new Error("both are possible");
  }
  expect(walls(last.data)).toEqual(["wall-001", "wall-002"]);
  expect(last.data.scenes[0].penSetId).toBe("pen-set-004");
  expect(last.data.allStoreysScene.meshes).toEqual([]);
  expect(last.data.scenes[0].outlines).toEqual(state.data.scenes[0].outlines);
});

test("eine Antwort, die nicht zum Stand der UI passt, wird verworfen und der Zustand neu gelesen (#666)", async () => {
  const { backend, guard, wall } = await opened();
  const pull = held(backend, "pullRemote");
  const read = vi.spyOn(backend, "projectState");
  const pulled = guard.client.pullRemote(null);
  const show = (id: string) =>
    guard.client.changeSavedView("view-001", [{ setting: "combination", kind: "penSet", id }]);

  // As long as the Pull has loaded nothing, a change fits and nothing is read.
  await guard.client.createWall(wall(0));
  await show("pen-set-003");
  expect(read).not.toHaveBeenCalled();

  // The Pull has loaded its state, but its answer is still on its way.
  const loaded = await backend.createWall(wall(3));
  if (loaded.status === "error") {
    throw new Error(loaded.error.message);
  }
  const shown = await show("pen-set-004");
  expect(read).toHaveBeenCalledTimes(1);
  if (shown.status === "error") {
    throw new Error(shown.error.message);
  }
  expect(walls(shown.data)).toEqual(["wall-001", "wall-002"]);
  expect(shown.data.scenes[0].penSetId).toBe("pen-set-004");

  // It comes too late now, and changes nothing for the next change.
  pull.answer({ status: "ok", data: { kind: "fastForwarded", project: loaded.data.state } });
  const late = await pulled;
  expect(read).toHaveBeenCalledTimes(2);
  expect(late.status === "ok" && late.data).toMatchObject({
    project: { sceneRevision: shown.data.sceneRevision },
  });
  await show("pen-set-003");
  expect(read).toHaveBeenCalledTimes(2);
});

test("eine Darstellung, die auf dem Stand eines Pull aufbaut, gilt, auch wenn er erst nach ihrem Auftrag kam (#666)", async () => {
  const { backend, guard, wall } = await opened();
  const pull = held(backend, "pullRemote");
  const pulled = guard.client.pullRemote(null);
  const show = backend.changeSavedView.bind(backend);
  const setting = held(backend, "changeSavedView");
  const settings = [{ setting: "combination", kind: "penSet", id: "pen-set-003" } as const];
  const shown = guard.client.changeSavedView("view-001", settings);

  const loaded = await backend.createWall(wall(0));
  if (loaded.status === "error") {
    throw new Error(loaded.error.message);
  }
  pull.answer({ status: "ok", data: { kind: "fastForwarded", project: loaded.data.state } });
  await pulled;
  const read = vi.spyOn(backend, "projectState");
  setting.answer(await show("view-001", settings));

  const answer = await shown;
  expect(read).not.toHaveBeenCalled();
  if (answer.status === "error") {
    throw new Error(answer.error.message);
  }
  expect(walls(answer.data)).toEqual(["wall-001"]);
  expect(answer.data.scenes[0].penSetId).toBe("pen-set-003");
});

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

test("Meshes kommen sofort, auch während eines Öffnens und eines Schritts aus mehreren Aufträgen", async () => {
  const { backend, guard } = await opened();
  vi.spyOn(backend, "openProject").mockReturnValue(new Promise(() => {}));
  void guard.inOrder(() => new Promise(() => {}));
  void guard.client.openProject(FOLDER);
  expect(guard.refusal()).toBe(ACTION_TEXTS.openProject.reason);
  const asked = vi.spyOn(backend, "meshes");

  const answer = guard.client.meshes(["a"]);

  expect(asked).toHaveBeenCalledWith(["a"]);
  expect((await answer).missing).toEqual(["a"]);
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

// Branch-Wechsel und Merge als lange Aktion (#503): welche Methode welche Aktion ist, und wie
// lange sie sperrt. Was auf das Netz wartet, sperrt erst, wenn der Kern den neuen Stand rechnet.

const BRANCH_AND_MERGE: readonly [
  keyof BackendClient,
  ProgressAction,
  (backend: BackendClient) => Promise<unknown>,
  "ab Beginn" | "ab dem Rechnen",
][] = [
  ["switchBranch", "switchBranch", (backend) => backend.switchBranch("v", null), "ab Beginn"],
  ["createBranch", "createBranch", (backend) => backend.createBranch("v", null), "ab Beginn"],
  [
    "createBranchAt",
    "createBranch",
    (backend) => backend.createBranchAt("v", null, "1", null),
    "ab Beginn",
  ],
  [
    "migrateCurrentBranch",
    "migrateBranch",
    (backend) => backend.migrateCurrentBranch(null),
    "ab Beginn",
  ],
  ["mergeStart", "startMerge", (backend) => backend.mergeStart("v"), "ab Beginn"],
  ["mergeFinish", "finishMerge", (backend) => backend.mergeFinish(), "ab Beginn"],
  ["mergeIntoMainFinish", "finishMerge", (backend) => backend.mergeIntoMainFinish(), "ab Beginn"],
  ["mergeIntoMainStart", "startMerge", (backend) => backend.mergeIntoMainStart("v"), "ab dem Rechnen"],
  ["pullRemote", "pull", (backend) => backend.pullRemote(null), "ab dem Rechnen"],
  ["updateBranch", "updateBranch", (backend) => backend.updateBranch(), "ab dem Rechnen"],
];

/** Lets `method` of `backend` answer only when the test says so. */
function held(backend: MockBackendClient, method: keyof BackendClient) {
  let settle: { answer: (result: unknown) => void; fail: (error: Error) => void } | undefined;
  vi.spyOn(backend as never as Record<string, () => Promise<unknown>>, method).mockReturnValue(
    new Promise((resolve, reject) => {
      settle = { answer: resolve, fail: reject };
    }),
  );
  return settle!;
}

for (const [method, action, call, locks] of BRANCH_AND_MERGE) {
  test(`${method} zeigt den Balken und sperrt ${locks}, bis zu Antwort, Fehler oder Absturz`, async () => {
    const { backend, guard } = await opened();
    const disconnect = guard.connect();
    vi.useFakeTimers();
    const { reason } = ACTION_TEXTS[action];
    const ends = [
      (running: ReturnType<typeof held>) =>
        running.answer({ status: "error", error: { message: "Nein." } }),
      (running: ReturnType<typeof held>) => running.answer({ status: "ok", data: null }),
      (running: ReturnType<typeof held>) => running.fail(new Error("abgestürzt")),
    ];

    for (const end of ends) {
      const running = held(backend, method);
      const done = call(guard.client).catch(() => {});
      expect(guard.shown()).toBeNull();
      vi.advanceTimersByTime(SHOWN_AFTER_MS);
      expect(guard.shown()).toEqual({ action, progress: null });

      if (locks === "ab dem Rechnen") {
        expect(guard.refusal()).toBeNull();
        backend.reportProgress({ action, done: 0, total: 0 });
        expect(guard.shown()).toEqual({ action, progress: null });
      }
      expect(guard.refusal()).toBe(reason);
      // Greyed out only when it takes long, not for a moment after the network.
      expect(guard.lockShown()).toBe(locks === "ab Beginn" ? reason : null);
      vi.advanceTimersByTime(SHOWN_AFTER_MS);
      expect(guard.lockShown()).toBe(reason);
      backend.reportProgress({ action, done: 2, total: 5 });
      expect(guard.shown()).toEqual({ action, progress: { done: 2, total: 5 } });

      end(running);
      await done;
      expect([guard.shown(), guard.refusal(), guard.lockShown()]).toEqual([null, null, null]);
    }
    disconnect();
  });
}

test("Übernehmen aus einem Branch zeigt den Balken, aber Rückgängig gleich danach geht noch", async () => {
  const { backend, guard } = await opened();
  vi.useFakeTimers();
  const running = held(backend, "takeOverFromBranch");
  const undo = vi.spyOn(backend, "undo");

  const done = guard.client.takeOverFromBranch("v", ["wall-001"]);
  vi.advanceTimersByTime(SHOWN_AFTER_MS);
  expect(guard.shown()?.action).toBe("takeOver");
  await guard.client.undo();

  expect(undo).toHaveBeenCalledOnce();
  running.answer({ status: "error", error: { message: "Nein." } });
  await done;
  expect(guard.shown()).toBeNull();
});

test("während ein Pull auf das Netz wartet, öffnet ein anderes Projekt mit eigenem Balken und eigener Sperre", async () => {
  const { backend, guard } = await opened();
  const disconnect = guard.connect();
  vi.useFakeTimers();
  const pull = held(backend, "pullRemote");
  const opening = held(backend, "openProject");

  const pulled = guard.client.pullRemote(null);
  vi.advanceTimersByTime(SHOWN_AFTER_MS);
  const other = guard.client.openProject("C:\\Projekte\\Garage");
  vi.advanceTimersByTime(SHOWN_AFTER_MS);

  expect(guard.shown()?.action).toBe("openProject");
  expect(guard.refusal()).toBe(ACTION_TEXTS.openProject.reason);
  opening.answer({ status: "error", error: { message: "Nein." } });
  await other;
  expect(guard.shown()?.action).toBe("pull");
  expect(guard.refusal()).toBeNull();
  pull.answer({ status: "error", error: { message: "Nein." } });
  await pulled;
  expect(guard.shown()).toBeNull();
  disconnect();
});

test("„Zurücksetzen“ einer Saved View zeichnet sie neu und ist während einer langen Aktion gesperrt wie jede Einstellung", async () => {
  const { backend, guard } = await opened();
  const running = held(backend, "switchBranch");
  const reset = vi.spyOn(backend, "resetSavedView");

  const done = guard.client.switchBranch("variante", null);

  expect(await guard.client.resetSavedView("saved-view-001")).toEqual({
    status: "error",
    error: { message: ACTION_TEXTS.switchBranch.reason },
  });
  expect(reset).not.toHaveBeenCalled();
  running.answer({ status: "error", error: { message: "Nein." } });
  await done;
});
