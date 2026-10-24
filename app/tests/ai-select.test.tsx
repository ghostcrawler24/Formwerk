import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { MockAiReply } from "../src/backend/MockAi";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findToolButton } from "./shellButtons";

/*
 * KI-Auswahl nach Kriterien (#229): Wählt die KI mit dem Werkzeug *Nach Kriterien auswählen*
 * Bauteile aus, so sind sie nach dem Auftrag in der aktiven View ausgewählt (an Stelle der
 * bisherigen Auswahl); ohne Auswahl der KI bleibt die Auswahl, wie sie ist.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001, wall-002 and wall-003 in the Erdgeschoss. */
function musterhausBackend(replies: MockAiReply[]): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
      { entityId: "wall-003", start: { x: 0.5, y: 1.5 }, end: { x: 3.5, y: 1.5 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
    ai: { replies },
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** Selects `entityId` through its row in the Bauteil-Liste. */
function selectInList(entityId: string): void {
  const list = screen.getByRole("region", { name: "Bauteile" });
  fireEvent.click(within(list).getByRole("button", { name: entityId }));
}

/** Sends `text` in the chat. */
function ask(text: string): void {
  const chat = screen.getByRole("region", { name: "KI" });
  fireEvent.change(within(chat).getByRole("textbox", { name: "Nachricht an die KI" }), {
    target: { value: text },
  });
  fireEvent.click(within(chat).getByRole("button", { name: "Senden" }));
}

test("the components the AI selects are selected in the active view when the order ends", async () => {
  const backend = musterhausBackend([
    {
      lines: [
        { kind: "system", ok: true, text: "2 Bauteile ausgewählt" },
        { kind: "ai", text: "Ich habe zwei Wände ausgewählt." },
      ],
      select: ["wall-001", "wall-003"],
    },
  ]);
  const plan = await openPlan(backend);
  // A selection from before: the AI's replaces it.
  selectInList("wall-002");
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]));

  ask("Wähle alle Wände im EG, die dünn sind.");

  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-003"]),
  );
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.undoSteps).toEqual([]);
});

test("an order that selects nothing leaves the selection as it is", async () => {
  const backend = musterhausBackend([{ lines: [{ kind: "ai", text: "Es sind drei Wände." }] }]);
  const plan = await openPlan(backend);
  selectInList("wall-002");
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]));

  ask("Wie viele Wände gibt es?");

  await waitFor(() =>
    expect(screen.getByRole("list", { name: "Verlauf" })).toHaveTextContent("Es sind drei Wände."),
  );
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
});
