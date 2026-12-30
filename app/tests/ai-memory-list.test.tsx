import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { AiChatLine, AiDirective, AiDirectiveScope } from "../src/backend/BackendClient";
import { ACTION_TEXTS } from "../src/backend/BackendGuard";
import type { MockAiState } from "../src/backend/MockAi";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { chooseFromMenu, findToolButton } from "./shellButtons";

/*
 * Vorgaben im Chat-Panel (#518): der Knopf „Vorgaben“ zeigt statt des Chats, was sich die KI
 * gemerkt hat, in den Listen „Dieses Projekt“ und „Alle Projekte“. Jede lässt sich bearbeiten,
 * löschen und in die andere Liste setzen; nach jeder Änderung zeigt die Liste den Stand des
 * Backends. Der Fokus bleibt dabei in der Liste.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const EMPTY = "C:\\Projekte\\Klon";
const WALLS = "Innenwände immer 12,5 cm";
const DOORS = "Türen immer 2,10 m hoch";
const METRES = "Antworte immer mit Maßen in Metern";

afterEach(() => {
  vi.restoreAllMocks();
});

function directive(id: string, text: string, scope: AiDirectiveScope = "project"): AiDirective {
  return { id, text, scope, source: "20261101-092000-0a1b2c", created: "2026-11-01T09:30:00Z" };
}

/** Two directives of Musterhaus and one for all projects. */
const KEPT: MockAiState = {
  directives: {
    projects: { [FOLDER]: [directive("d-1", WALLS), directive("d-2", DOORS)] },
    global: [directive("d-3", METRES, "global")],
  },
};

function musterhausBackend(ai: MockAiState): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: {
      [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") },
      [EMPTY]: { files: [] },
    },
    folderDialog: () => EMPTY,
    ai,
  });
}

function chat(): HTMLElement {
  return screen.getByRole("region", { name: "KI" });
}

async function openProject(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
}

/** The group of a scope: its heading and its list. */
function group(name: "Dieses Projekt" | "Alle Projekte"): HTMLElement {
  return within(chat()).getByRole("region", { name });
}

/** The texts shown in a group. */
function shown(name: "Dieses Projekt" | "Alle Projekte"): string[] {
  return within(group(name))
    .queryAllByRole("listitem")
    .map((row) => row.querySelector(".ai-memory-text")?.textContent ?? "(in Arbeit)");
}

function press(name: string | RegExp, within_: HTMLElement = chat()) {
  fireEvent.click(within(within_).getByRole("button", { name }));
}

async function openList(): Promise<void> {
  press("Vorgaben");
  await within(chat()).findByRole("region", { name: "Dieses Projekt" });
}

/** Opens Musterhaus with the directives of `ai` and shows their list. */
async function listOf(ai: MockAiState): Promise<MockBackendClient> {
  const backend = musterhausBackend(ai);
  await openProject(backend);
  await openList();
  return backend;
}

/** The row of the directive with `text`. */
function row(text: string): HTMLElement {
  return within(chat()).getByText(text).closest("li")!;
}

test("Vorgaben shows both groups in place of the chat, and Zurück zum Chat the chat", async () => {
  await listOf(KEPT);

  expect(shown("Dieses Projekt")).toEqual([WALLS, DOORS]);
  expect(shown("Alle Projekte")).toEqual([METRES]);
  expect(row(WALLS)).toHaveTextContent("gemerkt am 01.11.2026");
  expect(within(chat()).getByRole("button", { name: "Vorgaben" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  expect(within(chat()).getByRole("button", { name: "Verlauf" })).toHaveAttribute(
    "aria-pressed",
    "false",
  );
  expect(within(chat()).queryByRole("textbox", { name: "Nachricht an die KI" })).toBeNull();

  press("Zurück zum Chat");

  expect(within(chat()).getByRole("textbox", { name: "Nachricht an die KI" })).toBeInTheDocument();
  expect(within(chat()).queryByRole("region", { name: "Dieses Projekt" })).toBeNull();
});

test("without directives each group says so, and the panel how one comes about", async () => {
  await listOf({});

  expect(group("Dieses Projekt")).toHaveTextContent("Keine Vorgaben für dieses Projekt.");
  expect(group("Alle Projekte")).toHaveTextContent("Keine Vorgaben für alle Projekte.");
  expect(chat()).toHaveTextContent("Merke dir");
});

test("Bearbeiten changes the text: Enter saves, and the focus goes back to the button", async () => {
  const backend = await listOf(KEPT);
  const edit = vi.spyOn(backend, "editAiDirective");

  press(/^Vorgabe „Innenwände.*“ bearbeiten$/);
  const field = within(chat()).getByRole("textbox", { name: "Wortlaut der Vorgabe" });
  expect(field).toHaveValue(WALLS);
  expect(field).toHaveFocus();
  fireEvent.change(field, { target: { value: "  Innenwände immer\n15 cm " } });
  fireEvent.keyDown(field, { key: "Enter" });

  await waitFor(() => expect(shown("Dieses Projekt")).toEqual(["Innenwände immer 15 cm", DOORS]));
  expect(edit).toHaveBeenCalledExactlyOnceWith("project", "d-1", "  Innenwände immer\n15 cm ");
  expect(
    within(chat()).getByRole("button", { name: "Vorgabe „Innenwände immer 15 cm“ bearbeiten" }),
  ).toHaveFocus();
});

test("Escape and an unchanged text change nothing", async () => {
  const backend = await listOf(KEPT);
  const edit = vi.spyOn(backend, "editAiDirective");
  const field = () => within(chat()).getByRole("textbox", { name: "Wortlaut der Vorgabe" });

  press(/^Vorgabe „Innenwände.*“ bearbeiten$/);
  fireEvent.change(field(), { target: { value: "Etwas anderes" } });
  fireEvent.keyDown(field(), { key: "Escape" });
  expect(shown("Dieses Projekt")).toEqual([WALLS, DOORS]);
  expect(
    within(chat()).getByRole("button", { name: `Vorgabe „${WALLS}“ bearbeiten` }),
  ).toHaveFocus();

  // It starts again from what is kept, not from what was thrown away.
  press(/^Vorgabe „Innenwände.*“ bearbeiten$/);
  expect(field()).toHaveValue(WALLS);
  press("Speichern");

  expect(shown("Dieses Projekt")).toEqual([WALLS, DOORS]);
  expect(edit).not.toHaveBeenCalled();
});

test("a text that is refused says why, and what was typed stays", async () => {
  await listOf(KEPT);
  press(/^Vorgabe „Innenwände.*“ bearbeiten$/);
  const field = within(chat()).getByRole("textbox", { name: "Wortlaut der Vorgabe" });

  fireEvent.change(field, { target: { value: " " } });
  expect(within(chat()).getByRole("button", { name: "Speichern" })).toBeDisabled();
  fireEvent.change(field, { target: { value: DOORS } });
  press("Speichern");

  expect(await within(chat()).findByRole("alert")).toHaveTextContent("gibt es schon");
  expect(within(chat()).getByRole("textbox", { name: "Wortlaut der Vorgabe" })).toHaveValue(DOORS);
});

test("Löschen asks first; the focus goes to the next one, and after the last to the heading", async () => {
  await listOf(KEPT);

  press(`Vorgabe „${WALLS}“ löschen`);
  let question = within(chat()).getByRole("group", { name: "Löschen bestätigen" });
  expect(question).toHaveTextContent(WALLS);
  expect(within(question).getByRole("button", { name: "Abbrechen" })).toHaveFocus();
  fireEvent.keyDown(within(question).getByRole("button", { name: "Abbrechen" }), { key: "Escape" });
  expect(shown("Dieses Projekt")).toEqual([WALLS, DOORS]);
  expect(within(chat()).getByRole("button", { name: `Vorgabe „${WALLS}“ löschen` })).toHaveFocus();

  press(`Vorgabe „${WALLS}“ löschen`);
  question = within(chat()).getByRole("group", { name: "Löschen bestätigen" });
  press("Löschen", question);
  await waitFor(() => expect(shown("Dieses Projekt")).toEqual([DOORS]));
  expect(row(DOORS)).toHaveFocus();

  press(`Vorgabe „${DOORS}“ löschen`);
  press("Löschen", within(chat()).getByRole("group", { name: "Löschen bestätigen" }));
  await waitFor(() => expect(shown("Dieses Projekt")).toEqual([]));
  expect(group("Dieses Projekt")).toHaveTextContent("Keine Vorgaben für dieses Projekt.");
  expect(within(chat()).getByRole("heading", { name: "Dieses Projekt" })).toHaveFocus();
  expect(shown("Alle Projekte")).toEqual([METRES]);
});

test("a directive goes to all projects and back, with the focus on it", async () => {
  await listOf(KEPT);

  press(`Vorgabe „${WALLS}“ für alle Projekte setzen`);
  await waitFor(() => expect(shown("Alle Projekte")).toEqual([METRES, WALLS]));
  expect(shown("Dieses Projekt")).toEqual([DOORS]);
  expect(row(WALLS)).toHaveFocus();

  press(`Vorgabe „${WALLS}“ nur für dieses Projekt setzen`);
  await waitFor(() => expect(shown("Dieses Projekt")).toEqual([DOORS, WALLS]));
  expect(shown("Alle Projekte")).toEqual([METRES]);
  expect(row(WALLS)).toHaveFocus();
});

test("while a project opens, a directive cannot change its list: it would go to the new project", async () => {
  const backend = await listOf(KEPT);
  const move = vi.spyOn(backend, "moveAiDirective");
  const name = `Vorgabe „${METRES}“ nur für dieses Projekt setzen`;
  const button = within(chat()).getByRole("button", { name });
  vi.spyOn(backend, "cloneProject").mockReturnValue(new Promise(() => {}));

  await chooseFromMenu("Projekt", "Von GitHub öffnen…");
  const dialog = await screen.findByRole("dialog", { name: "Von GitHub öffnen" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Adresse" }), {
    target: { value: "https://github.com/erika/musterhaus.git" },
  });
  press("Ordner wählen…", dialog);
  const open = within(dialog).getByRole("button", { name: "Öffnen" });
  await waitFor(() => expect(open).toBeEnabled());
  fireEvent.click(open);
  press("Abbrechen", dialog);

  await waitFor(() => expect(button).toHaveAttribute("aria-disabled", "true"));
  expect(button.title).toContain(ACTION_TEXTS.openProject.reason);
  fireEvent.click(button);
  expect(move).not.toHaveBeenCalled();
});

test("a memory that cannot be read says why, and a change that needs it is refused", async () => {
  const reason = "global.json stammt aus einer neueren Version von Formwerk.";
  await listOf({ ...KEPT, globalMemoryFailure: reason });

  expect(within(group("Alle Projekte")).getByRole("note")).toHaveTextContent(reason);
  expect(group("Alle Projekte")).not.toHaveTextContent("Keine Vorgaben");
  expect(shown("Dieses Projekt")).toEqual([WALLS, DOORS]);

  press(`Vorgabe „${WALLS}“ für alle Projekte setzen`);

  expect(await within(row(WALLS)).findByRole("alert")).toHaveTextContent(reason);
  expect(shown("Dieses Projekt")).toEqual([WALLS, DOORS]);
});

test("a directive that is gone meanwhile leaves the list with the reason", async () => {
  const backend = await listOf(KEPT);
  await backend.deleteAiDirective("project", "d-1");

  press(`Vorgabe „${WALLS}“ für alle Projekte setzen`);

  expect(await within(chat()).findByRole("alert")).toHaveTextContent("gibt es nicht mehr");
  expect(shown("Dieses Projekt")).toEqual([DOORS]);
});

/** Sends an order whose end asks about `text`, and keeps it with *Merken*. */
async function rememberInChat(): Promise<void> {
  fireEvent.change(within(chat()).getByRole("textbox", { name: "Nachricht an die KI" }), {
    target: { value: "Merke dir das." },
  });
  press("Senden");
  press("Merken", await within(chat()).findByRole("group", { name: "Vorgabe merken?" }));
}

const QUESTION: AiChatLine = { kind: "directive", id: "d-9", text: WALLS, state: "open" };

test("what Merken keeps while the list is open appears in it", async () => {
  const backend = musterhausBackend({ replies: [{ lines: [QUESTION] }] });
  // Merken is still on its way when the list opens.
  const remember = backend.rememberAiDirective.bind(backend);
  let go = () => {};
  const gate = new Promise<void>((resolve) => (go = resolve));
  vi.spyOn(backend, "rememberAiDirective").mockImplementation(async (id) => {
    await gate;
    return remember(id);
  });
  await openProject(backend);
  await rememberInChat();
  await openList();
  expect(shown("Dieses Projekt")).toEqual([]);

  go();

  await waitFor(() => expect(shown("Dieses Projekt")).toEqual([WALLS]));
});

test("the question in the chat stays, but does not say that a deleted directive holds", async () => {
  await openProject(musterhausBackend({ replies: [{ lines: [QUESTION] }] }));
  await rememberInChat();
  await within(chat()).findByRole("group", { name: "✓ Vorgabe gemerkt" });

  // In the other group it still holds as it was remembered.
  await openList();
  press(`Vorgabe „${WALLS}“ für alle Projekte setzen`);
  await waitFor(() => expect(shown("Alle Projekte")).toEqual([WALLS]));
  press("Zurück zum Chat");
  expect(within(chat()).getByRole("group", { name: "✓ Vorgabe gemerkt" })).toBeInTheDocument();

  await openList();
  press(`Vorgabe „${WALLS}“ löschen`);
  press("Löschen", within(chat()).getByRole("group", { name: "Löschen bestätigen" }));
  await waitFor(() => expect(shown("Alle Projekte")).toEqual([]));
  press("Zurück zum Chat");

  const line = within(chat()).getByRole("group", { name: "Vorgabe gemerkt, gilt so nicht mehr" });
  expect(line).toHaveTextContent(WALLS);
  expect(within(line).queryByRole("button")).toBeNull();
});
