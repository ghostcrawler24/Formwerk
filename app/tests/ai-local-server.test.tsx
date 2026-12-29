import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import type { MockAiState } from "../src/backend/MockAi";
import { findToolButton } from "./shellButtons";
import { typeWhenShown } from "./typeWhenShown";

/*
 * Lokale OpenAI-kompatible Server (#219): *Konten* zeigt für „OpenAI-kompatibel
 * (experimentell)“ Adresse und Modellname zum Eintippen und einen optionalen API-Key; der
 * Chat bietet die Anbieter zur Wahl an und zeigt bei diesem den Hinweis „experimentell“.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const LOCAL = "OpenAI-kompatibel (experimentell)";

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhausBackend(ai: MockAiState): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
    ai,
  });
}

const ACCOUNTS: MockAiState = {
  accounts: [
    { provider: "claude", name: "Claude", keyRequired: true },
    { provider: "local", name: LOCAL, keyRequired: false, server: { address: "", model: "" } },
  ],
};

async function openProject(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
}

async function openAccounts(): Promise<HTMLElement> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Einstellungen" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Konten" }));
  return screen.findByRole("dialog", { name: "Konten" });
}

function chat(): HTMLElement {
  return screen.getByRole("region", { name: "KI" });
}

test("what is typed into the address of the local server the moment it appears stays", async () => {
  await openProject(musterhausBackend(ACCOUNTS));
  typeWhenShown(() => {
    const local = screen.queryByRole("group", { name: LOCAL });
    return local && within(local).queryByLabelText("Adresse");
  }, "http://localhost:11434/v1");

  const dialog = await openAccounts();

  const local = await within(dialog).findByRole("group", { name: LOCAL });
  const address = within(local).getByLabelText("Adresse");
  await waitFor(() => expect(address).toHaveValue("http://localhost:11434/v1"), { timeout: 1000 });
});

test("Konten shows address and model name for the local server, and its key is optional", async () => {
  const backend = musterhausBackend(ACCOUNTS);
  const setServer = vi.spyOn(backend, "setAiServer");
  await openProject(backend);

  const dialog = await openAccounts();
  const local = await within(dialog).findByRole("group", { name: LOCAL });
  const claude = within(dialog).getByRole("group", { name: "Claude" });

  // Only the local server has the fields; its key is optional.
  expect(within(claude).queryByLabelText("Adresse")).toBeNull();
  expect(within(local).getByLabelText("API-Key für " + LOCAL)).toHaveAttribute(
    "placeholder",
    "API-Key (optional)",
  );
  expect(within(local).getByLabelText("Adresse")).toHaveValue("");
  expect(within(local).getByLabelText("Modellname")).toHaveValue("");

  fireEvent.change(within(local).getByLabelText("Adresse"), {
    target: { value: " http://localhost:11434/v1 " },
  });
  fireEvent.change(within(local).getByLabelText("Modellname"), { target: { value: "llama3.1" } });
  fireEvent.click(within(local).getByRole("button", { name: "Speichern" }));

  await waitFor(() =>
    expect(setServer).toHaveBeenCalledExactlyOnceWith(
      "local",
      " http://localhost:11434/v1 ",
      "llama3.1",
    ),
  );
  // The core keeps them trimmed, and the dialog shows what it keeps.
  await waitFor(() =>
    expect(within(local).getByLabelText("Adresse")).toHaveValue("http://localhost:11434/v1"),
  );
});

test("Konten shows the core's message for an address it refuses", async () => {
  const backend = musterhausBackend(ACCOUNTS);
  await openProject(backend);
  const local = await within(await openAccounts()).findByRole("group", { name: LOCAL });

  fireEvent.change(within(local).getByLabelText("Adresse"), { target: { value: "localhost:1234" } });
  fireEvent.click(within(local).getByRole("button", { name: "Speichern" }));

  expect(await within(local).findByRole("alert")).toHaveTextContent(
    "Die Adresse muss mit http:// oder https:// beginnen.",
  );
});

test("Prüfen works for the local server without a key", async () => {
  const backend = musterhausBackend(ACCOUNTS);
  await openProject(backend);
  const local = await within(await openAccounts()).findByRole("group", { name: LOCAL });

  fireEvent.click(within(local).getByRole("button", { name: "Prüfen" }));

  await waitFor(() => expect(within(local).getByRole("status")).toHaveTextContent(`✓ ${LOCAL} antwortet.`));
});

test("the chat marks the local server as experimental and sends the order to it with the typed model", async () => {
  const backend = musterhausBackend({
    ...ACCOUNTS,
    providers: [
      { id: "claude", name: "Claude" },
      { id: "local", name: LOCAL },
    ],
    replies: [{ lines: [{ kind: "ai", text: "Hallo vom lokalen Modell." }] }],
  });
  const send = vi.spyOn(backend, "sendAiOrder");
  await openProject(backend);
  const provider = await within(chat()).findByRole("combobox", { name: "Anbieter" });
  await waitFor(() => expect(provider).toHaveDisplayValue("Claude"));
  expect(within(chat()).queryByRole("note")).toBeNull();

  fireEvent.change(provider, { target: { value: "local" } });

  expect(within(chat()).getByRole("note")).toHaveTextContent(/experimentell/i);
  fireEvent.change(within(chat()).getByRole("combobox", { name: "Modell" }), {
    target: { value: "llama3.1" },
  });
  const input = within(chat()).getByRole("textbox", { name: "Nachricht an die KI" });
  fireEvent.change(input, { target: { value: "Hallo?" } });
  fireEvent.keyDown(input, { key: "Enter" });

  await waitFor(() =>
    expect(send).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ text: "Hallo?", provider: "local", model: "llama3.1" }),
    ),
  );
  expect(await within(chat()).findByText("Hallo vom lokalen Modell.")).toBeInTheDocument();

  // Back to Claude: no hint any more.
  fireEvent.change(provider, { target: { value: "claude" } });
  expect(within(chat()).queryByRole("note")).toBeNull();
});
