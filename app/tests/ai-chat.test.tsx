import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import type { MockAiReply } from "../src/backend/MockAi";
import { chooseFromMenu, findToolButton } from "./shellButtons";

/*
 * KI-Chat im Ask Mode (#217): das Panel „KI“ rechts, über den Layout-Vertrag angemeldet und
 * per Symbol in der Topbar ein- und ausblendbar; Enter schickt den Auftrag ab, Shift+Enter
 * macht einen Zeilenumbruch; der Nutzer rechts, die KI links, System-Zeilen mit ✓/✗; während
 * des Auftrags „arbeitet …“ mit *Abbrechen*.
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

function musterhausBackend(replies: MockAiReply[] = []): MockBackendClient {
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

function input(): HTMLElement {
  return within(chat()).getByRole("textbox", { name: "Nachricht an die KI" });
}

/** The lines of the chat, each as its side (the class `ai-chat-…`) and its text. */
function lines(): [string, string][] {
  return within(within(chat()).getByRole("list", { name: "Verlauf" }))
    .queryAllByRole("listitem")
    .map((line) => [
      [...line.classList].find((name) => name.startsWith("ai-chat-from-"))!,
      line.textContent!,
    ]);
}

test("the panel KI stands on the right; its switch in the topbar hides and shows it, the menu Einstellungen shows it", async () => {
  await openProject(musterhausBackend());
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  expect(within(right).getByRole("heading", { name: "KI" })).toBeInTheDocument();
  const banner = screen.getByRole("banner");
  const toggle = within(banner).getByRole("button", { name: "KI" });
  expect(toggle).toHaveAttribute("aria-pressed", "true");

  fireEvent.click(toggle);

  expect(toggle).toHaveAttribute("aria-pressed", "false");
  expect(screen.queryByRole("region", { name: "KI" })).toBeNull();

  fireEvent.click(within(banner).getByRole("button", { name: "Einstellungen" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "KI" }));

  expect(toggle).toHaveAttribute("aria-pressed", "true");
  expect(chat()).toBeInTheDocument();
});

test("Enter sends the message, Shift+Enter breaks the line; the user stands right, the AI left, system lines with ✓ and ✗", async () => {
  const backend = musterhausBackend([
    {
      lines: [
        { kind: "system", ok: true, text: "Bauteil wall-001 gelesen" },
        { kind: "system", ok: false, text: "Bauteil wall-099 nicht gelesen: unknown object" },
        { kind: "ai", text: "Die Wand ist 0,24 m dick." },
      ],
    },
  ]);
  const send = vi.spyOn(backend, "sendAiOrder");
  await openProject(backend);
  fireEvent.change(input(), { target: { value: "Wie dick ist" } });

  // Not prevented: the textarea breaks the line itself.
  expect(fireEvent.keyDown(input(), { key: "Enter", shiftKey: true })).toBe(true);
  expect(send).not.toHaveBeenCalled();

  fireEvent.change(input(), { target: { value: "Wie dick ist\n#wall-001?" } });
  expect(fireEvent.keyDown(input(), { key: "Enter" })).toBe(false);

  expect(send).toHaveBeenCalledExactlyOnceWith({ text: "Wie dick ist\n#wall-001?", mode: "approval" });
  expect(input()).toHaveValue("");
  await waitFor(() => expect(lines()).toHaveLength(4));
  expect(lines()).toEqual([
    ["ai-chat-from-user", "Wie dick ist\n#wall-001?"],
    ["ai-chat-from-system", "✓ Bauteil wall-001 gelesen"],
    ["ai-chat-from-system", "✗ Bauteil wall-099 nicht gelesen: unknown object"],
    ["ai-chat-from-ai", "Die Wand ist 0,24 m dick."],
  ]);
  expect(within(chat()).getByRole("status")).toHaveTextContent("");
});

test("while the order runs, the chat says „arbeitet …“; Abbrechen ends it and its late answer is not shown", async () => {
  let answer = () => {};
  const answered = new Promise<void>((resolve) => (answer = resolve));
  const backend = musterhausBackend([
    { lines: [{ kind: "ai", text: "Zu spät." }], until: answered },
    { lines: [{ kind: "ai", text: "Zwei Wände." }] },
  ]);
  const cancel = vi.spyOn(backend, "cancelAiOrder");
  await openProject(backend);
  fireEvent.change(input(), { target: { value: "Wie viele Wände?" } });
  fireEvent.click(within(chat()).getByRole("button", { name: "Senden" }));

  const status = within(chat()).getByRole("status");
  await waitFor(() => expect(status).toHaveTextContent("arbeitet …"));
  expect(within(chat()).getByRole("button", { name: "Senden" })).toBeDisabled();

  fireEvent.click(within(chat()).getByRole("button", { name: "Abbrechen" }));

  expect(cancel).toHaveBeenCalledExactlyOnceWith(1);
  expect(status).toHaveTextContent("");
  expect(within(chat()).queryByRole("button", { name: "Abbrechen" })).toBeNull();
  expect(lines()).toEqual([
    ["ai-chat-from-user", "Wie viele Wände?"],
    ["ai-chat-from-system", "✗ Abgebrochen"],
  ]);

  answer();
  fireEvent.change(input(), { target: { value: "Und jetzt?" } });
  fireEvent.keyDown(input(), { key: "Enter" });

  await waitFor(() => expect(lines()).toHaveLength(4));
  expect(lines().slice(2)).toEqual([
    ["ai-chat-from-user", "Und jetzt?"],
    ["ai-chat-from-ai", "Zwei Wände."],
  ]);
});

test("closing the project cancels the running order, which belongs to it", async () => {
  const backend = musterhausBackend([
    { lines: [{ kind: "ai", text: "Zu spät." }], until: new Promise(() => {}) },
  ]);
  const cancel = vi.spyOn(backend, "cancelAiOrder");
  await openProject(backend);
  fireEvent.change(input(), { target: { value: "Wie viele Wände?" } });
  fireEvent.click(within(chat()).getByRole("button", { name: "Senden" }));
  await waitFor(() => expect(within(chat()).getByRole("status")).toHaveTextContent("arbeitet …"));

  await chooseFromMenu("Projekt", "Projekt schließen");

  expect(await screen.findByRole("heading", { name: "Zuletzt verwendet" })).toBeInTheDocument();
  expect(cancel).toHaveBeenCalledExactlyOnceWith(1);
});
