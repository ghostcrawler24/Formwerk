import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import type { MockAiProvider, MockAiReply } from "../src/backend/MockAi";
import { findToolButton } from "./shellButtons";

/*
 * Gesprächsarchiv (#281): *Neuer Chat* ruft `new_ai_chat` und lässt das Gespräch im Archiv,
 * und jede gesendete Nachricht trägt den Modus, in dem sie geschickt wurde.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const CLAUDE: MockAiProvider = {
  id: "claude",
  name: "Claude",
  models: [{ id: "claude-opus-5-5", name: "Claude Opus 5.5", images: true, pdfs: true }],
  modelsAsOf: "2026-10-24",
};

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhausBackend(replies: MockAiReply[]): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
    ai: { providers: [CLAUDE], replies },
  });
}

async function openProject(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  await waitFor(() =>
    expect(within(chat()).getByRole("combobox", { name: "Anbieter" })).toHaveDisplayValue("Claude"),
  );
}

function chat(): HTMLElement {
  return screen.getByRole("region", { name: "KI" });
}

function send(text: string) {
  fireEvent.change(within(chat()).getByRole("textbox", { name: "Nachricht an die KI" }), {
    target: { value: text },
  });
  fireEvent.click(within(chat()).getByRole("button", { name: "Senden" }));
}

test("Neuer Chat calls new_ai_chat and the next message begins another conversation", async () => {
  const backend = musterhausBackend([
    { lines: [{ kind: "ai", text: "Eins." }] },
    { lines: [{ kind: "ai", text: "Zwei." }] },
  ]);
  const newChat = vi.spyOn(backend, "newAiChat");
  await openProject(backend);
  send("Erstes Gespräch");
  await within(chat()).findByText("Eins.");

  fireEvent.click(within(chat()).getByRole("button", { name: "Neuer Chat" }));

  expect(newChat).toHaveBeenCalledTimes(1);
  send("Zweites Gespräch");
  await within(chat()).findByText("Zwei.");
  await waitFor(async () => {
    const saved = await backend.aiChat();
    expect(saved).toEqual({
      status: "ok",
      data: expect.objectContaining({
        lines: [
          expect.objectContaining({ kind: "user", text: "Zweites Gespräch" }),
          expect.objectContaining({ kind: "ai", text: "Zwei." }),
        ],
      }),
    });
  });
});

test("a message carries the mode it was sent in", async () => {
  const backend = musterhausBackend([{ lines: [{ kind: "ai", text: "Ok." }] }]);
  await openProject(backend);
  fireEvent.change(within(chat()).getByRole("combobox", { name: "Modus" }), {
    target: { value: "ask" },
  });

  send("Wie dick ist die Wand?");
  await within(chat()).findByText("Ok.");

  await waitFor(async () => {
    const saved = await backend.aiChat();
    expect(saved).toEqual({
      status: "ok",
      data: expect.objectContaining({
        lines: [
          { kind: "user", text: "Wie dick ist die Wand?", mode: "ask" },
          { kind: "ai", text: "Ok." },
        ],
      }),
    });
  });
});

test("a message sent before the conversation of the project has loaded stays in the chat (#466)", async () => {
  const backend = musterhausBackend([{ lines: [{ kind: "ai", text: "Ok." }] }]);
  // The conversation of the project comes from the backend only after the first message.
  const loaded = backend.aiChat.bind(backend);
  let release: () => void = () => undefined;
  const late = new Promise<void>((resolve) => {
    release = resolve;
  });
  vi.spyOn(backend, "aiChat").mockImplementationOnce(async () => {
    // The conversation as it was when the chat asked for it: empty.
    const record = await loaded();
    await late;
    return record;
  });
  await openProject(backend);

  const order = vi.spyOn(backend, "sendAiOrder");
  send("Eine Wand an der Nordseite");
  expect(within(chat()).getByText("Eine Wand an der Nordseite")).toBeInTheDocument();
  // The order waits: the core takes the earlier ones from the saved conversation (#565).
  await act(async () => {});
  expect(order).not.toHaveBeenCalled();
  release();
  await within(chat()).findByText("Ok.");

  // Loaded late, the empty conversation takes neither the order nor the answer away.
  expect(within(chat()).getByText("Eine Wand an der Nordseite")).toBeInTheDocument();
});
