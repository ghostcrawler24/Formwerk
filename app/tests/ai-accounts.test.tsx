import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import type { MockAiState } from "../src/backend/MockAi";
import { findToolButton } from "./shellButtons";

/*
 * Konten der KI-Anbieter (#218): der Dialog *Einstellungen › Konten* zeigt den API-Key je
 * Anbieter nur maskiert (die letzten vier Zeichen), setzt, ersetzt und entfernt ihn (Entfernen
 * fragt nach) und *Prüfen* zeigt Erfolg oder die Meldung der Fehlerart. Ohne Key zeigt der Chat
 * die Meldung mit dem Weg zu *Konten*; im Kopf des Chats steht aufklappbar der Zustand der
 * Verbindung mit dem Key-Feld.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const KEY = "sk-ant-geheim-0123-abcd";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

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

function claudeIn(dialog: HTMLElement): HTMLElement {
  return within(dialog).getByRole("group", { name: "Claude" });
}

function chat(): HTMLElement {
  return screen.getByRole("region", { name: "KI" });
}

test("Konten shows a set key only masked and replaces it with a new one", async () => {
  const backend = musterhausBackend({
    accounts: [{ provider: "claude", name: "Claude", keyRequired: true, key: KEY }],
  });
  const setKey = vi.spyOn(backend, "setAiKey");
  await openProject(backend);

  const claude = claudeIn(await openAccounts());

  expect(await within(claude).findByText("API-Key gesetzt: ••••abcd")).toBeInTheDocument();
  expect(document.body.textContent).not.toContain("geheim");
  const field = within(claude).getByLabelText("API-Key für Claude");
  expect(field).toHaveAttribute("type", "password");
  expect(field).toHaveValue("");

  fireEvent.change(field, { target: { value: "sk-ant-neu-4567-wxyz" } });
  fireEvent.click(within(claude).getByRole("button", { name: "Ersetzen" }));

  expect(await within(claude).findByText("API-Key gesetzt: ••••wxyz")).toBeInTheDocument();
  expect(setKey).toHaveBeenCalledExactlyOnceWith("claude", "sk-ant-neu-4567-wxyz");
  expect(field).toHaveValue("");
});

test("Entfernen asks first: Behalten keeps the key, Entfernen removes it", async () => {
  const backend = musterhausBackend({
    accounts: [{ provider: "claude", name: "Claude", keyRequired: true, key: KEY }],
  });
  const removeKey = vi.spyOn(backend, "removeAiKey");
  await openProject(backend);
  const claude = claudeIn(await openAccounts());
  await within(claude).findByText("API-Key gesetzt: ••••abcd");

  fireEvent.click(within(claude).getByRole("button", { name: "Entfernen" }));
  expect(within(claude).getByText("API-Key für Claude entfernen?")).toBeInTheDocument();
  fireEvent.click(within(claude).getByRole("button", { name: "Behalten" }));

  expect(removeKey).not.toHaveBeenCalled();
  expect(within(claude).getByText("API-Key gesetzt: ••••abcd")).toBeInTheDocument();
  expect(within(claude).queryByText("API-Key für Claude entfernen?")).toBeNull();

  fireEvent.click(within(claude).getByRole("button", { name: "Entfernen" }));
  fireEvent.click(within(claude).getByRole("button", { name: "Ja, entfernen" }));

  expect(await within(claude).findByText("Kein API-Key gesetzt")).toBeInTheDocument();
  expect(removeKey).toHaveBeenCalledExactlyOnceWith("claude");
  expect(within(claude).queryByRole("button", { name: "Entfernen" })).toBeNull();
});

test("Prüfen shows the success or the message of the kind of failure", async () => {
  const backend = musterhausBackend({
    accounts: [
      { provider: "claude", name: "Claude", keyRequired: true, key: KEY },
      {
        provider: "openai",
        name: "OpenAI",
        keyRequired: true,
        key: "sk-proj-abgelehnt-9999",
        check: { ok: false, message: "Der Anbieter lehnt den API-Key ab: invalid api key" },
      },
    ],
  });
  await openProject(backend);
  const dialog = await openAccounts();
  const claude = claudeIn(dialog);
  const openai = within(dialog).getByRole("group", { name: "OpenAI" });

  fireEvent.click(within(claude).getByRole("button", { name: "Prüfen" }));
  fireEvent.click(within(openai).getByRole("button", { name: "Prüfen" }));

  await waitFor(() =>
    expect(within(claude).getByRole("status")).toHaveTextContent(
      "✓ Claude antwortet, der API-Key funktioniert.",
    ),
  );
  await waitFor(() =>
    expect(within(openai).getByRole("status")).toHaveTextContent(
      "✗ Der Anbieter lehnt den API-Key ab: invalid api key",
    ),
  );
});

test("without a key the chat shows the message with the way to Einstellungen › Konten", async () => {
  const backend = musterhausBackend({
    accounts: [{ provider: "claude", name: "Claude", keyRequired: true }],
    replies: [
      {
        status: "failed",
        lines: [
          {
            kind: "account",
            text: "Für Claude ist kein API-Key gesetzt (Einstellungen › Konten).",
          },
        ],
      },
    ],
  });
  await openProject(backend);
  const input = within(chat()).getByRole("textbox", { name: "Nachricht an die KI" });
  fireEvent.change(input, { target: { value: "Hallo?" } });
  fireEvent.keyDown(input, { key: "Enter" });

  const history = within(chat()).getByRole("list", { name: "Verlauf" });
  const line = await within(history).findByText(
    "✗ Für Claude ist kein API-Key gesetzt (Einstellungen › Konten).",
    { exact: false },
  );
  fireEvent.click(within(line).getByRole("button", { name: "Einstellungen › Konten" }));

  const dialog = await screen.findByRole("dialog", { name: "Konten" });
  expect(await within(claudeIn(dialog)).findByText("Kein API-Key gesetzt")).toBeInTheDocument();
});

test("the head of the chat shows the connection unfolded with a key field that sets the key", async () => {
  const backend = musterhausBackend({
    accounts: [{ provider: "claude", name: "Claude", keyRequired: true }],
  });
  const setKey = vi.spyOn(backend, "setAiKey");
  await openProject(backend);
  const connection = await within(chat()).findByRole("button", { name: /Verbindung/ });
  expect(connection).toHaveAttribute("aria-expanded", "false");
  expect(connection).toHaveTextContent("Claude: kein API-Key");
  expect(within(chat()).queryByLabelText("API-Key für Claude")).toBeNull();

  fireEvent.click(connection);
  const field = within(chat()).getByLabelText("API-Key für Claude");
  fireEvent.change(field, { target: { value: "sk-ant-chat-1111-wxyz" } });
  fireEvent.click(within(chat()).getByRole("button", { name: "Setzen" }));

  await waitFor(() => expect(connection).toHaveTextContent("Claude: API-Key ••••wxyz"));
  expect(setKey).toHaveBeenCalledExactlyOnceWith("claude", "sk-ant-chat-1111-wxyz");
});
