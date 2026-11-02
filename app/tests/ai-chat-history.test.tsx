import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import type { MockAiProvider, MockAiReply } from "../src/backend/MockAi";
import { findToolButton } from "./shellButtons";

/*
 * Verlauf im Chat-Tab (#282): *Verlauf* zeigt die früheren Gespräche des Projekts, ein Eintrag
 * öffnet eines nur zum Lesen, *Löschen* fragt nach. Der Knopf *Verlauf* und die Liste der
 * Zeilen des Chats (`list` „Verlauf“) sind durch ihre Rollen getrennt.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const CLAUDE: MockAiProvider = {
  id: "claude",
  name: "Claude",
  models: [{ id: "claude-opus-5-5", name: "Claude Opus 5.5", images: true, pdfs: true }],
  modelsAsOf: "2026-10-24",
};

function musterhausBackend(replies: MockAiReply[]): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
    ai: { providers: [CLAUDE], replies },
  });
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

/** Zwei Gespräche im Archiv, das zweite ist das aktuelle. */
async function twoConversations(): Promise<MockBackendClient> {
  const backend = musterhausBackend([
    { lines: [{ kind: "ai", text: "Eins." }] },
    { lines: [{ kind: "ai", text: "Zwei." }] },
  ]);
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  await waitFor(() =>
    expect(within(chat()).getByRole("combobox", { name: "Anbieter" })).toHaveDisplayValue("Claude"),
  );
  send("Erstes Gespräch");
  await within(chat()).findByText("Eins.");
  await waitFor(async () => {
    const list = await backend.aiChats();
    expect(list.status === "ok" && list.data.length).toBe(1);
  });
  fireEvent.click(within(chat()).getByRole("button", { name: "Neuer Chat" }));
  send("Zweites Gespräch");
  await within(chat()).findByText("Zwei.");
  await waitFor(async () => {
    const list = await backend.aiChats();
    expect(list.status === "ok" && list.data.length).toBe(2);
  });
  return backend;
}

function openHistory() {
  fireEvent.click(within(chat()).getByRole("button", { name: "Verlauf" }));
}

test("Verlauf lists the earlier conversations, the newest first, in place of the lines", async () => {
  await twoConversations();

  openHistory();

  const list = await within(chat()).findByRole("list", { name: "Frühere Gespräche" });
  const entries = within(list).getAllByRole("listitem");
  expect(entries).toHaveLength(2);
  expect(entries[0]).toHaveTextContent("Zweites Gespräch");
  expect(entries[0]).toHaveTextContent("2 Zeilen");
  expect(entries[1]).toHaveTextContent("Erstes Gespräch");
  expect(entries[1]).toHaveTextContent("claude");
  // The lines of the chat and the field to write in are gone; the button stays.
  expect(within(chat()).queryByRole("list", { name: "Verlauf" })).toBeNull();
  expect(within(chat()).queryByRole("textbox", { name: "Nachricht an die KI" })).toBeNull();
  expect(within(chat()).getByRole("button", { name: "Verlauf" })).toBeInTheDocument();
});

test("an entry opens the conversation to read only, and Zurück zum Chat shows the current one", async () => {
  await twoConversations();
  openHistory();
  const list = await within(chat()).findByRole("list", { name: "Frühere Gespräche" });

  fireEvent.click(within(list).getAllByRole("button", { name: /lesen$/ })[1]);

  const lines = await within(chat()).findByRole("list", { name: "Verlauf" });
  expect(lines).toHaveTextContent("Erstes Gespräch");
  expect(lines).toHaveTextContent("Eins.");
  expect(lines).not.toHaveTextContent("Zweites Gespräch");
  expect(within(chat()).queryByRole("textbox", { name: "Nachricht an die KI" })).toBeNull();
  expect(within(chat()).queryByRole("combobox", { name: "Modus" })).toBeNull();
  expect(within(chat()).queryByRole("combobox", { name: "Anbieter" })).toBeNull();
  expect(within(chat()).queryByRole("textbox", { name: "Modell" })).toBeNull();
  expect(within(chat()).queryByRole("button", { name: "Senden" })).toBeNull();

  fireEvent.click(within(chat()).getByRole("button", { name: "Zurück zum Chat" }));

  expect(within(chat()).getByRole("list", { name: "Verlauf" })).toHaveTextContent("Zwei.");
  expect(within(chat()).getByRole("textbox", { name: "Nachricht an die KI" })).toBeInTheDocument();
});

test("Löschen asks first; Abbrechen keeps the conversation, Löschen removes it", async () => {
  const backend = await twoConversations();
  openHistory();
  const list = await within(chat()).findByRole("list", { name: "Frühere Gespräche" });

  fireEvent.click(within(list).getAllByRole("button", { name: /löschen$/ })[1]);

  const question = within(list).getByRole("group", { name: "Löschen bestätigen" });
  expect(question).toHaveTextContent(/Gespräch vom .* löschen\?/);
  fireEvent.click(within(question).getByRole("button", { name: "Abbrechen" }));
  expect(within(list).getAllByRole("listitem")).toHaveLength(2);

  fireEvent.click(within(list).getAllByRole("button", { name: /löschen$/ })[1]);
  fireEvent.click(
    within(within(list).getByRole("group", { name: "Löschen bestätigen" })).getByRole("button", {
      name: "Löschen",
    }),
  );

  await waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(1));
  expect(list).toHaveTextContent("Zweites Gespräch");
  expect(list).not.toHaveTextContent("Erstes Gespräch");
  const rest = await backend.aiChats();
  expect(rest.status === "ok" && rest.data.length).toBe(1);
});

test("deleting the current conversation empties the chat", async () => {
  await twoConversations();
  openHistory();
  const list = await within(chat()).findByRole("list", { name: "Frühere Gespräche" });

  fireEvent.click(within(list).getAllByRole("button", { name: /löschen$/ })[0]);
  fireEvent.click(
    within(within(list).getByRole("group", { name: "Löschen bestätigen" })).getByRole("button", {
      name: "Löschen",
    }),
  );
  await waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(1));

  fireEvent.click(within(chat()).getByRole("button", { name: "Zurück zum Chat" }));

  await waitFor(() =>
    expect(within(chat()).getByRole("list", { name: "Verlauf" })).toBeEmptyDOMElement(),
  );
});

test("without earlier conversations the list says so", async () => {
  const backend = musterhausBackend([]);
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");

  openHistory();

  expect(await within(chat()).findByText("Noch keine früheren Gespräche.")).toBeInTheDocument();
});
