import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, expect, test, vi } from "vitest";

import type {
  AiOrder,
  AiOrderEnded,
  BackendClient,
  BackendProgress,
} from "../src/backend/BackendClient";
import { MockBackendClient } from "../src/backend/MockBackendClient";
import { tauriBackendClient } from "../src/backend/TauriBackendClient";

/*
 * Die Backend-Kette (#255): `BackendClient` ist der Typ der aus Rust erzeugten Commands plus
 * Ereignisse. Der Tauri-Adapter sind die Commands selbst plus das Ereignis am Ende eines
 * KI-Auftrags und das des Fortschritts (#502); der Mock ist eine Klasse mit echten Methoden. Dass beide `BackendClient`
 * erfüllen, belegt die Typprüfung (`npm run typecheck`) an den Zuweisungen unten.
 */

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
});

const ORDER: AiOrder = { text: "Zeichne eine Wand.", mode: "ask", provider: "anthropic", model: null };

/** The commands the Tauri adapter invokes, with their arguments; each answers `answer`. */
function invoked(answer: unknown): [string, unknown][] {
  const calls: [string, unknown][] = [];
  mockIPC((command, args) => {
    calls.push([command, args]);
    return answer;
  });
  return calls;
}

test("the Tauri adapter sends an order without attachments, the core takes none", async () => {
  const backend: BackendClient = tauriBackendClient;
  const calls = invoked(7);

  const orderId = await backend.sendAiOrder(ORDER);

  expect(orderId).toBe(7);
  expect(calls).toEqual([["send_ai_order", { order: ORDER }]]);
});

test("the Tauri adapter changes CAD Attributes without a step name as the core's own step", async () => {
  const backend: BackendClient = tauriBackendClient;
  const calls = invoked({ status: "accepted" });

  await backend.changeCadAttributes([{ action: "delete", id: "layer-002" }]);

  expect(calls).toEqual([
    ["change_cad_attributes", { edits: [{ action: "delete", id: "layer-002" }] }],
  ]);
});

test("the Tauri adapter reads the bytes that `meshes` answers", async () => {
  const backend: BackendClient = tauriBackendClient;
  const golden = readFileSync(path.join(path.dirname(fileURLToPath(import.meta.url)), "parity/meshes.bin"));
  const calls = invoked(Uint8Array.from(golden).buffer);

  const { meshes, plans, missing } = await backend.meshes(["a", "b"]);

  expect(calls).toEqual([["meshes", { keys: ["a", "b"] }]]);
  expect(meshes.size).toBe(2);
  expect(missing).toHaveLength(1);
  // Without its own protocol the webview gets the bytes as a list of numbers.
  invoked([...golden]);
  expect(await backend.meshes(["a", "b"])).toEqual({ meshes, plans, missing });
  invoked(new ArrayBuffer(0));
  await expect(backend.meshes([])).rejects.toThrow("Die Mesh-Daten sind unvollständig.");
});

test("the mock names the Mesh Keys it does not know as missing, each once", async () => {
  const backend: BackendClient = new MockBackendClient();

  expect(await backend.meshes(["a", "b", "a"])).toEqual({
    meshes: new Map(),
    plans: new Map(),
    missing: ["a", "b"],
  });
});

test("the Tauri adapter calls the listener with the end of an order", async () => {
  mockIPC(() => undefined, { shouldMockEvents: true });
  const listener = vi.fn<(ended: AiOrderEnded) => void>();
  const backend: BackendClient = tauriBackendClient;
  const ended: AiOrderEnded = { orderId: 1, end: { status: "answered", lines: [] } };

  const stop = backend.onAiOrderEnded(listener);
  // Listening starts once the core confirmed it; until then the event finds no listener.
  await vi.waitFor(async () => {
    if (listener.mock.calls.length === 0) {
      await emit("ai-order-ended", ended);
    }
    expect(listener).toHaveBeenCalled();
  });
  stop();

  expect(listener.mock.calls).toEqual([[ended]]);
});

test("the Tauri adapter calls the listener with the progress of an action until it stops", async () => {
  mockIPC(() => undefined, { shouldMockEvents: true });
  const listener = vi.fn<(progress: BackendProgress) => void>();
  const heard = vi.fn<(progress: BackendProgress) => void>();
  const backend: BackendClient = tauriBackendClient;
  const progress: BackendProgress = { action: "openProject", done: 120, total: 501 };

  const stop = backend.onBackendProgress(listener);
  await vi.waitFor(async () => {
    if (listener.mock.calls.length === 0) {
      await emit("backend-progress", progress);
    }
    expect(listener).toHaveBeenCalled();
  });
  stop();
  // The core takes the listener away in a call of its own; a second one shows the next event.
  await new Promise((resolve) => setTimeout(resolve));
  backend.onBackendProgress(heard);
  await vi.waitFor(async () => {
    await emit("backend-progress", { ...progress, done: 121 });
    expect(heard).toHaveBeenCalled();
  });

  expect(listener.mock.calls).toEqual([[progress]]);
});

test("the mock reports the opening of a project from 0 up to its components, until the listener stops", async () => {
  const folder = "C:\\Projekte\\Musterhaus";
  const mock = new MockBackendClient({ folders: { [folder]: { files: [] } } });
  const backend: BackendClient = mock;
  const created = await backend.createProject(folder);
  if (created.status === "error") {
    throw new Error(created.error.message);
  }
  const baseStorey = created.data.storeys[0].id;
  const wall = { baseStorey, parameters: [], connections: { start: [], end: [] } };
  for (const y of [0, 2, 4]) {
    await backend.createWall({ ...wall, start: [0, y], end: [4, y] });
  }
  const reports: BackendProgress[] = [];
  const stop = backend.onBackendProgress((progress) => reports.push(progress));

  await backend.openProject(folder);
  stop();
  await backend.openProject(folder);

  expect(reports).toEqual(
    [0, 1, 2, 3].map((done) => ({ action: "openProject", done, total: 3 })),
  );
});

test("a spy on a method of the mock sees the call through BackendClient", async () => {
  const mock = new MockBackendClient();
  const backend: BackendClient = mock;
  const send = vi.spyOn(mock, "sendAiOrder");

  await backend.sendAiOrder(ORDER);

  expect(send).toHaveBeenCalledWith(ORDER);
});
