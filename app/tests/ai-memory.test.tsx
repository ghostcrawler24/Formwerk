import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { AiChatLine, AiChatRecord } from "../src/backend/BackendClient";
import type { MockAiState } from "../src/backend/MockAi";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { findToolButton } from "./shellButtons";

/*
 * Gedächtnis (#517): schlägt die KI eine Vorgabe vor, fragt der Chat mit dem vollen Wortlaut,
 * „Merken“ und „Verwerfen“. Erst „Merken“ ruft `remember_ai_directive`; danach sagt die Zeile,
 * was aus der Frage wurde, auch im gespeicherten Gespräch. In einem früheren Gespräch gibt es
 * nichts mehr zu entscheiden.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const WALLS = "Innenwände immer 12,5 cm";
const DOORS = "Türen immer 2,10 m hoch";

afterEach(() => {
  vi.restoreAllMocks();
});

function question(id: string, text: string): AiChatLine {
  return { kind: "directive", id, text, state: "open" };
}

const ANSWER: AiChatLine = { kind: "ai", text: "Soll ich mir das merken?" };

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

function chat(): HTMLElement {
  return screen.getByRole("region", { name: "KI" });
}

/** Opens Musterhaus and sends an order; the questions of its end. */
async function ask(backend: MockBackendClient): Promise<HTMLElement[]> {
  await openProject(backend);
  fireEvent.change(within(chat()).getByRole("textbox", { name: "Nachricht an die KI" }), {
    target: { value: "Merke dir das." },
  });
  fireEvent.click(within(chat()).getByRole("button", { name: "Senden" }));
  return within(chat()).findAllByRole("group", { name: "Vorgabe merken?" });
}

/** The states of the questions in the saved conversation. */
async function savedStates(backend: MockBackendClient): Promise<string[]> {
  const saved = await backend.aiChat();
  return saved.status === "ok"
    ? saved.data.lines.flatMap((line) => (line.kind === "directive" ? [line.state] : []))
    : [];
}

test("Merken keeps the directive the question shows, and the line says so", async () => {
  const backend = musterhausBackend({ replies: [{ lines: [ANSWER, question("d-1", WALLS)] }] });
  const remember = vi.spyOn(backend, "rememberAiDirective");
  const [asked] = await ask(backend);
  expect(asked).toHaveTextContent(WALLS);
  expect(backend.aiDirectives()).toEqual([]);

  fireEvent.click(within(asked).getByRole("button", { name: "Merken" }));

  const kept = await within(chat()).findByRole("group", { name: "✓ Vorgabe gemerkt" });
  expect(kept).toHaveTextContent(WALLS);
  expect(within(kept).queryByRole("button")).toBeNull();
  // The focus of the button that is gone stays at the line.
  expect(kept).toContainElement(document.activeElement as HTMLElement);
  expect(remember).toHaveBeenCalledExactlyOnceWith("d-1");
  expect(backend.aiDirectives()).toEqual([WALLS]);
  await waitFor(async () => expect(await savedStates(backend)).toEqual(["remembered"]));
});

test("Merken works the moment the question appears, before the chat was saved by itself", async () => {
  const backend = musterhausBackend({ replies: [{ lines: [ANSWER, question("d-1", WALLS)] }] });
  // As soon as the button is in the document, before React runs the effects of that render.
  const observer = new MutationObserver(() => {
    const button = within(chat()).queryByRole("button", { name: "Merken" });
    if (button !== null) {
      observer.disconnect();
      button.click();
    }
  });
  await openProject(backend);
  observer.observe(chat(), { childList: true, subtree: true });
  fireEvent.change(within(chat()).getByRole("textbox", { name: "Nachricht an die KI" }), {
    target: { value: "Merke dir das." },
  });
  fireEvent.click(within(chat()).getByRole("button", { name: "Senden" }));

  await within(chat()).findByRole("group", { name: "✓ Vorgabe gemerkt" });
  expect(backend.aiDirectives()).toEqual([WALLS]);
  await waitFor(async () => expect(await savedStates(backend)).toEqual(["remembered"]));
});

test("Verwerfen keeps nothing, and the line says so", async () => {
  const backend = musterhausBackend({ replies: [{ lines: [ANSWER, question("d-1", WALLS)] }] });
  const remember = vi.spyOn(backend, "rememberAiDirective");
  const [asked] = await ask(backend);

  fireEvent.click(within(asked).getByRole("button", { name: "Verwerfen" }));

  const rejected = await within(chat()).findByRole("group", { name: "✗ Vorgabe verworfen" });
  expect(rejected).toHaveTextContent(WALLS);
  expect(remember).not.toHaveBeenCalled();
  expect(backend.aiDirectives()).toEqual([]);
  await waitFor(async () => expect(await savedStates(backend)).toEqual(["rejected"]));
});

test("several questions are decided one by one", async () => {
  const backend = musterhausBackend({
    replies: [{ lines: [ANSWER, question("d-1", WALLS), question("d-2", DOORS)] }],
  });
  const asked = await ask(backend);
  expect(asked).toHaveLength(2);

  fireEvent.click(within(asked[1]).getByRole("button", { name: "Merken" }));

  await within(chat()).findByRole("group", { name: "✓ Vorgabe gemerkt" });
  expect(backend.aiDirectives()).toEqual([DOORS]);
  const left = within(chat()).getAllByRole("group", { name: "Vorgabe merken?" });
  expect(left).toHaveLength(1);
  expect(left[0]).toHaveTextContent(WALLS);
});

test("a directive that cannot be kept says why, and the question stays open", async () => {
  const backend = musterhausBackend({
    replies: [{ lines: [question("d-1", WALLS)] }],
    memoryFailure: "global.json stammt aus einer neueren Version von Formwerk.",
  });
  const [asked] = await ask(backend);

  fireEvent.click(within(asked).getByRole("button", { name: "Merken" }));

  expect(await within(asked).findByRole("alert")).toHaveTextContent("neueren Version");
  expect(within(asked).getByRole("button", { name: "Merken" })).toBeEnabled();
  expect(await savedStates(backend)).toEqual(["open"]);
});

test("in an earlier conversation there is nothing left to decide", async () => {
  const earlier: AiChatRecord = {
    id: "20261101-093000-0a1b2c",
    started: "2026-11-01T09:30:00Z",
    lines: [{ kind: "user", text: "Merke dir das." }, question("d-1", WALLS)],
  };
  await openProject(musterhausBackend({ chats: { [FOLDER]: [earlier] } }));

  fireEvent.click(within(chat()).getByRole("button", { name: "Verlauf" }));
  fireEvent.click(await within(chat()).findByRole("button", { name: /Gespräch vom .* lesen/ }));

  const line = await within(chat()).findByRole("group", { name: "Vorgabe nicht entschieden" });
  expect(line).toHaveTextContent(WALLS);
  expect(within(line).queryByRole("button")).toBeNull();
});
