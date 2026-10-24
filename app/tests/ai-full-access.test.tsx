import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import type { MockAiReply } from "../src/backend/MockAi";
import { findToolButton } from "./shellButtons";

/*
 * Full Access Mode (#222): nach dem Auftrag zeigt der Chat die Zusammenfassung des AI Change
 * Sets: je Eintrag die Change Entries (erstellt/geändert/gelöscht, benannt nach Bauteilen),
 * die Warnungen und blockierte Einträge mit der Meldung des Kernels; hat der Auftrag das
 * Projekt geändert, holt die UI dessen Zustand neu.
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

function musterhausBackend(replies: MockAiReply[]): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
    ai: { replies },
  });
}

async function openProject(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
}

function chat(): HTMLElement {
  return screen.getByRole("region", { name: "KI" });
}

const SUMMARY: MockAiReply = {
  changed: true,
  lines: [
    { kind: "ai", text: "Erledigt." },
    {
      kind: "changeSet",
      entries: [
        {
          title: "Wand anlegen",
          status: "accepted",
          changes: [{ entityId: "wall-004", label: "Wand wall-004", operation: "created" }],
          warnings: [],
        },
        {
          title: "Einstellungen ändern",
          status: "accepted",
          changes: [{ entityId: "wall-002", label: "Wand „Nord“ (wall-002)", operation: "updated" }],
          warnings: ["annotation annotation-001 is stale: related documentation may be out of date"],
        },
        {
          title: "Löschen",
          status: "accepted",
          changes: [{ entityId: "wall-003", label: "Wand wall-003", operation: "deleted" }],
          warnings: [],
        },
        {
          title: "Verschieben",
          status: "blocked",
          changes: [],
          warnings: [],
          message: "Die Wand wall-001 ist für die KI gesperrt",
        },
      ],
    },
  ],
};

test("the summary of the AI Change Set lists created, updated and deleted components, warnings and blocked entries with the kernel's message", async () => {
  const backend = musterhausBackend([SUMMARY]);
  await openProject(backend);
  fireEvent.change(within(chat()).getByRole("textbox", { name: "Nachricht an die KI" }), {
    target: { value: "Räum auf" },
  });
  fireEvent.click(within(chat()).getByRole("button", { name: "Senden" }));

  const summary = await within(chat()).findByRole("list", { name: "Änderungen der KI" });
  const entries = within(summary)
    .getAllByRole("listitem")
    .map((entry) => entry.textContent);
  expect(entries).toEqual([
    "✓ Wand anlegenWand wall-004 erstellt",
    "✓ Einstellungen ändernWand „Nord“ (wall-002) geändert" +
      "⚠ annotation annotation-001 is stale: related documentation may be out of date",
    "✓ LöschenWand wall-003 gelöscht",
    "✗ Verschieben: blockiertDie Wand wall-001 ist für die KI gesperrt",
  ]);
});

test("an order that changed the project brings its new state into the workspace", async () => {
  const backend = musterhausBackend([SUMMARY, { lines: [{ kind: "ai", text: "Nichts." }] }]);
  await openProject(backend);
  const state = vi.spyOn(backend, "projectState");
  const input = within(chat()).getByRole("textbox", { name: "Nachricht an die KI" });
  fireEvent.change(input, { target: { value: "Räum auf" } });
  fireEvent.keyDown(input, { key: "Enter" });

  await waitFor(() => expect(state).toHaveBeenCalledOnce());

  fireEvent.change(input, { target: { value: "Und jetzt?" } });
  fireEvent.keyDown(input, { key: "Enter" });
  await within(chat()).findByText("Nichts.");
  expect(state).toHaveBeenCalledOnce();
});
