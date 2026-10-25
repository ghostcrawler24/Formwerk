import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, expect, test, vi } from "vitest";

import type { AiOrder, AiOrderEnded, BackendClient } from "../src/backend/BackendClient";
import { MockBackendClient } from "../src/backend/MockBackendClient";
import { tauriBackendClient } from "../src/backend/TauriBackendClient";

/*
 * Die Backend-Kette (#255): `BackendClient` ist der Typ der aus Rust erzeugten Commands plus
 * Ereignisse. Der Tauri-Adapter sind die Commands selbst plus das Ereignis am Ende eines
 * KI-Auftrags; der Mock ist eine Klasse mit echten Methoden. Dass beide `BackendClient`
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

test("a spy on a method of the mock sees the call through BackendClient", async () => {
  const mock = new MockBackendClient();
  const backend: BackendClient = mock;
  const send = vi.spyOn(mock, "sendAiOrder");

  await backend.sendAiOrder(ORDER);

  expect(send).toHaveBeenCalledWith(ORDER);
});
