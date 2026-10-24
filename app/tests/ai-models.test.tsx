import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import type { MockAiProvider, MockAiReply } from "../src/backend/MockAi";
import { findToolButton } from "./shellButtons";

/*
 * Modellwahl, Standardmodell und Chatverlauf (#220): im Kopf des Chats wählt man Anbieter,
 * Modell (aus der Liste des Adapters oder frei eingetragen) und den Modus (Ask, Approval, Full
 * Access, Full Access farblich deutlich); beides geht mit dem Auftrag ab. *Konten* legt je
 * Anbieter das Standardmodell fest; *Neuer Chat* startet damit und im Approval Mode. Der Verlauf
 * ist nach einem Neustart wieder da.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

const CLAUDE: MockAiProvider = {
  id: "claude",
  name: "Claude",
  models: [
    { id: "claude-opus-5-5", name: "Claude Opus 5.5", images: true, pdfs: true },
    { id: "claude-sonnet-5-5", name: "Claude Sonnet 5.5", images: true, pdfs: false },
  ],
  modelsAsOf: "2026-10-24",
};
const LOCAL: MockAiProvider = { id: "local", name: "Lokaler Server" };

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhausBackend(
  providers: MockAiProvider[],
  replies: MockAiReply[] = [],
): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
    ai: { providers, replies },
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

function provider(): HTMLElement {
  return within(chat()).getByRole("combobox", { name: "Anbieter" });
}

function model(): HTMLElement {
  return within(chat()).getByRole("combobox", { name: "Modell" });
}

function mode(): HTMLElement {
  return within(chat()).getByRole("combobox", { name: "Modus" });
}

function lines(): string[] {
  return within(within(chat()).getByRole("list", { name: "Verlauf" }))
    .queryAllByRole("listitem")
    .map((line) => line.textContent!);
}

async function openAccounts(): Promise<HTMLElement> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Einstellungen" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Konten" }));
  return screen.findByRole("dialog", { name: "Konten" });
}

test("the head offers provider, model and mode; a new chat starts with the standard model in the Approval Mode", async () => {
  await openProject(musterhausBackend([CLAUDE, LOCAL]));

  await waitFor(() => expect(provider()).toHaveDisplayValue("Claude"));
  expect(model()).toHaveValue("claude-opus-5-5");
  expect(mode()).toHaveDisplayValue("Approval");
  expect(within(mode()).getAllByRole("option").map((option) => option.textContent)).toEqual([
    "Ask",
    "Approval",
    "Full Access",
  ]);
  // The models of the adapter are offered with their names; this one reads pictures only.
  const offered = [...document.querySelectorAll("#ai-chat-models option")];
  expect(offered.map((option) => option.getAttribute("label"))).toEqual([
    "Claude Opus 5.5",
    "Claude Sonnet 5.5",
  ]);
  expect(within(chat()).getByText("Bilder · PDFs")).toBeInTheDocument();
  fireEvent.change(model(), { target: { value: "claude-sonnet-5-5" } });
  expect(within(chat()).getByText("Bilder")).toBeInTheDocument();
  // Any other name can be typed; the list is of 2026-10-24 and the adapter's, not a limit.
  fireEvent.change(model(), { target: { value: "mein-modell" } });
  expect(model()).toHaveValue("mein-modell");
  expect(within(chat()).getByText("eigener Modellname")).toBeInTheDocument();
});

test("the chosen provider, model and mode go with the order, and Full Access stands out", async () => {
  const backend = musterhausBackend([CLAUDE, LOCAL], [{ lines: [{ kind: "ai", text: "Fertig." }] }]);
  const send = vi.spyOn(backend, "sendAiOrder");
  await openProject(backend);
  await waitFor(() => expect(provider()).toHaveDisplayValue("Claude"));

  fireEvent.change(provider(), { target: { value: "local" } });
  // A provider without a list has no standard model: the order names none.
  expect(model()).toHaveValue("");
  fireEvent.change(model(), { target: { value: "llama-lokal" } });
  expect(mode()).not.toHaveClass("ai-chat-mode-full-access");
  fireEvent.change(mode(), { target: { value: "fullAccess" } });
  expect(mode()).toHaveClass("ai-chat-mode-full-access");
  fireEvent.change(within(chat()).getByRole("textbox", { name: "Nachricht an die KI" }), {
    target: { value: "Hallo?" },
  });
  fireEvent.click(within(chat()).getByRole("button", { name: "Senden" }));

  expect(send).toHaveBeenCalledExactlyOnceWith({
    text: "Hallo?",
    mode: "fullAccess",
    provider: "local",
    model: "llama-lokal",
  });
  await waitFor(() => expect(lines()).toEqual(["Hallo?", "Fertig."]));
});

test("Konten sets the standard model per provider, and Neuer Chat starts with it in the Approval Mode", async () => {
  const backend = musterhausBackend([CLAUDE, LOCAL], [{ lines: [{ kind: "ai", text: "Hallo." }] }]);
  const setDefault = vi.spyOn(backend, "setDefaultModel");
  await openProject(backend);
  await waitFor(() => expect(provider()).toHaveDisplayValue("Claude"));
  fireEvent.change(mode(), { target: { value: "fullAccess" } });
  fireEvent.change(model(), { target: { value: "claude-sonnet-5-5" } });
  fireEvent.change(within(chat()).getByRole("textbox", { name: "Nachricht an die KI" }), {
    target: { value: "Hallo?" },
  });
  fireEvent.click(within(chat()).getByRole("button", { name: "Senden" }));
  await waitFor(() => expect(lines()).toHaveLength(2));

  const dialog = await openAccounts();
  const claude = within(dialog).getByRole("group", { name: "Standardmodell Claude" });
  const field = within(claude).getByRole("combobox", { name: "Standardmodell für Claude" });
  await waitFor(() => expect(field).toHaveValue("claude-opus-5-5"));
  expect(within(claude).getByText("Modellliste vom 2026-10-24")).toBeInTheDocument();
  fireEvent.change(field, { target: { value: "claude-haiku-5-5" } });
  fireEvent.click(within(claude).getByRole("button", { name: "Übernehmen" }));
  await waitFor(() =>
    expect(setDefault).toHaveBeenCalledExactlyOnceWith("claude", "claude-haiku-5-5"),
  );
  fireEvent.click(within(dialog).getByRole("button", { name: "Schließen" }));

  // The running chat keeps its choice; a new one starts with the standard model.
  expect(model()).toHaveValue("claude-sonnet-5-5");
  fireEvent.click(within(chat()).getByRole("button", { name: "Neuer Chat" }));

  expect(model()).toHaveValue("claude-haiku-5-5");
  expect(mode()).toHaveDisplayValue("Approval");
  expect(lines()).toEqual([]);
});

test("the chat of the project is there again after a restart, and Neuer Chat empties it", async () => {
  const backend = musterhausBackend(
    [CLAUDE, LOCAL],
    [{ lines: [{ kind: "ai", text: "Die Wand ist 0,24 m dick." }] }],
  );
  const { unmount } = render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  await waitFor(() => expect(provider()).toHaveDisplayValue("Claude"));
  fireEvent.change(provider(), { target: { value: "local" } });
  fireEvent.change(model(), { target: { value: "llama-lokal" } });
  fireEvent.change(within(chat()).getByRole("textbox", { name: "Nachricht an die KI" }), {
    target: { value: "Wie dick ist die Wand?" },
  });
  fireEvent.click(within(chat()).getByRole("button", { name: "Senden" }));
  await waitFor(() => expect(lines()).toHaveLength(2));
  unmount();

  await openProject(backend);

  await waitFor(() =>
    expect(lines()).toEqual(["Wie dick ist die Wand?", "Die Wand ist 0,24 m dick."]),
  );
  expect(provider()).toHaveDisplayValue("Lokaler Server");
  expect(model()).toHaveValue("llama-lokal");
  // The mode is not kept: Full Access never comes back by itself.
  expect(mode()).toHaveDisplayValue("Approval");

  fireEvent.click(within(chat()).getByRole("button", { name: "Neuer Chat" }));
  expect(lines()).toEqual([]);
  await waitFor(async () => {
    const saved = await backend.aiChat();
    expect(saved).toEqual({ status: "ok", data: expect.objectContaining({ lines: [] }) });
  });
});
