import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { findToolButton } from "./shellButtons";

/*
 * Höchstzahl der KI-Runden (#452) at Seam C: ein Knopf im Chat öffnet ein kleines Popup mit dem
 * Feld „Höchstens Runden“ (1 bis 100), der Tooltip nennt die Zahl; sie geht mit dem nächsten
 * Auftrag mit und bleibt für den Nutzer gespeichert (nach einem Neustart der UI noch da);
 * ungültige Werte werden nicht übernommen.
 */

const FOLDER = "C:\Projekte\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
    ai: {
      providers: [{ id: "claude", name: "Claude" }],
      replies: [{ lines: [{ kind: "ai", text: "Fertig." }] }, { lines: [{ kind: "ai", text: "Ok." }] }],
    },
  });
}

async function openProject(backend: MockBackendClient) {
  const view = render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  return view;
}

function chat(): HTMLElement {
  return screen.getByRole("region", { name: "KI" });
}

function roundsButton(): HTMLElement {
  return within(chat()).getByRole("button", { name: "Höchstens Runden" });
}

function send(text: string) {
  fireEvent.change(within(chat()).getByRole("textbox", { name: "Nachricht an die KI" }), {
    target: { value: text },
  });
  fireEvent.click(within(chat()).getByRole("button", { name: "Senden" }));
}

test("the button opens a popup with the field; a changed number goes with the next order", async () => {
  const backend = musterhausBackend();
  const sendOrder = vi.spyOn(backend, "sendAiOrder");
  await openProject(backend);
  await waitFor(() => expect(roundsButton()).toHaveAttribute("title", "Höchstens Runden: 10"));

  fireEvent.click(roundsButton());
  const popup = within(chat()).getByRole("dialog", { name: "Höchstens Runden" });
  expect(popup).toHaveClass("popup");
  const field = within(popup).getByRole("spinbutton", { name: "Höchstens Runden" });
  expect(field).toHaveValue(10);
  fireEvent.change(field, { target: { value: "25" } });
  expect(roundsButton()).toHaveAttribute("title", "Höchstens Runden: 25");
  fireEvent.keyDown(popup, { key: "Escape" });
  expect(within(chat()).queryByRole("dialog", { name: "Höchstens Runden" })).toBeNull();

  send("Hallo?");

  await waitFor(() =>
    expect(sendOrder).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ text: "Hallo?", maxRounds: 25 }),
    ),
  );
  await waitFor(() => expect(within(chat()).getByText("Fertig.")).toBeInTheDocument());
});

test("the number is kept for the user: after a restart of the UI it is still there", async () => {
  const backend = musterhausBackend();
  const { unmount } = await openProject(backend);
  fireEvent.click(roundsButton());
  fireEvent.change(within(chat()).getByRole("spinbutton", { name: "Höchstens Runden" }), {
    target: { value: "40" },
  });
  await waitFor(async () => expect(await backend.aiMaxRounds()).toBe(40));
  unmount();

  await openProject(backend);

  await waitFor(() => expect(roundsButton()).toHaveAttribute("title", "Höchstens Runden: 40"));
  fireEvent.click(roundsButton());
  expect(within(chat()).getByRole("spinbutton", { name: "Höchstens Runden" })).toHaveValue(40);
});

test("an invalid value (0, 101, empty) is not taken over", async () => {
  const backend = musterhausBackend();
  const sendOrder = vi.spyOn(backend, "sendAiOrder");
  await openProject(backend);
  fireEvent.click(roundsButton());
  const field = within(chat()).getByRole("spinbutton", { name: "Höchstens Runden" });
  fireEvent.change(field, { target: { value: "7" } });

  for (const value of ["0", "101", ""]) {
    fireEvent.change(field, { target: { value } });
    expect(field).toHaveAttribute("aria-invalid", "true");
    expect(roundsButton()).toHaveAttribute("title", "Höchstens Runden: 7");
  }
  expect(await backend.aiMaxRounds()).toBe(7);
  send("Hallo?");
  await waitFor(() =>
    expect(sendOrder).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ maxRounds: 7 })),
  );
});
