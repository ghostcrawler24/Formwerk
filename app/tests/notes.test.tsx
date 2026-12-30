import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { showOtherPanels } from "./shellButtons";
import { typeWhenShown } from "./typeWhenShown";

/*
 * Notizblock (#384, Seam C): das Panel *Notizblock* rechts (Tab Panels, eigener Schalter in
 * der Titelleiste) listet die Notizen und hat einen Editor für Titel und Text. Gespeichert
 * wird beim Verlassen des Felds, als ein Undo Step, nicht pro Buchstabe.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

function musterhausBackend(state: { missingAuthorSettings?: string[] } = {}): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
    ...state,
  });
}

/** Opens Musterhaus; returns the panel „Notizblock“ in the tab „Panels“ of the right side. */
async function notesPanel(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await showOtherPanels();
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  return within(right).getByRole("region", { name: "Notizblock" });
}

function undoButton(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" });
}

test("the title bar has a switch „Notizblock“ and without notes the panel says so", async () => {
  const panel = await notesPanel(musterhausBackend());

  expect(within(screen.getByRole("banner")).getByRole("button", { name: "Notizblock" })).toBeVisible();
  expect(await within(panel).findByText("Keine Notizen.")).toBeVisible();
});

test("„Neue Notiz“ lists a note and opens its editor; the text is saved when the field is left, as one Undo Step", async () => {
  const backend = musterhausBackend();
  const changeNote = vi.spyOn(backend, "changeNote");
  const panel = await notesPanel(backend);

  fireEvent.click(await within(panel).findByRole("button", { name: "Neue Notiz" }));

  const item = await within(panel).findByRole("listitem", { name: "note-001" });
  expect(within(item).getByRole("button", { name: "note-001 · Neue Notiz" })).toBeVisible();
  const text = within(panel).getByRole("textbox", { name: "Text" });
  // Typing saves nothing, leaving the field saves once.
  fireEvent.change(text, { target: { value: "E" } });
  fireEvent.change(text, { target: { value: "Ent" } });
  fireEvent.change(text, { target: { value: "Entwurf" } });
  expect(changeNote).not.toHaveBeenCalled();
  fireEvent.blur(text);

  await waitFor(() =>
    expect(changeNote).toHaveBeenCalledExactlyOnceWith("note-001", "Neue Notiz", "Entwurf"),
  );
  await waitFor(() =>
    expect(undoButton()).toHaveAttribute("title", "Rückgängig: Notiz ändern (Strg+Z)"),
  );
  fireEvent.click(undoButton());
  await waitFor(() => expect(within(panel).getByRole("textbox", { name: "Text" })).toHaveValue(""));
});

test("a second click while the core still creates or deletes a note sends nothing more (#501)", async () => {
  const backend = musterhausBackend();
  const createNote = vi.spyOn(backend, "createNote");
  const deleteNote = vi.spyOn(backend, "deleteNote");
  const panel = await notesPanel(backend);
  const add = await within(panel).findByRole("button", { name: "Neue Notiz" });

  fireEvent.click(add);
  fireEvent.click(add);

  await within(panel).findByRole("listitem", { name: "note-001" });
  expect(createNote).toHaveBeenCalledOnce();
  const remove = await within(panel).findByRole("button", { name: "Löschen" });
  fireEvent.click(remove);
  fireEvent.click(remove);
  expect(await within(panel).findByText("Keine Notizen.")).toBeVisible();
  expect(deleteNote).toHaveBeenCalledOnce();

  // Once it is done, the next click counts again.
  fireEvent.click(add);
  await within(panel).findByRole("listitem");
  expect(createNote).toHaveBeenCalledTimes(2);
});

test("the title is saved when its field is left, and an empty title is refused and shown as it was", async () => {
  const backend = musterhausBackend();
  const panel = await notesPanel(backend);
  fireEvent.click(await within(panel).findByRole("button", { name: "Neue Notiz" }));
  const title = await within(panel).findByRole("textbox", { name: "Titel" });

  fireEvent.change(title, { target: { value: "Besprechung" } });
  fireEvent.blur(title);

  expect(
    await within(panel).findByRole("button", { name: "note-001 · Besprechung" }),
  ).toBeVisible();
  fireEvent.change(title, { target: { value: "" } });
  fireEvent.blur(title);
  await waitFor(() => expect(title).toHaveValue("Besprechung"));
});

test("what is typed into a field the moment the editor appears stays", async () => {
  const backend = musterhausBackend();
  const panel = await notesPanel(backend);
  typeWhenShown(() => within(panel).queryByRole("textbox", { name: "Titel" }), "Besprechung");

  fireEvent.click(within(panel).getByRole("button", { name: "Neue Notiz" }));

  const title = await within(panel).findByRole("textbox", { name: "Titel" });
  await waitFor(() => expect(title).toHaveValue("Besprechung"), { timeout: 1000 });
  fireEvent.blur(title);
  expect(
    await within(panel).findByRole("button", { name: "note-001 · Besprechung" }),
  ).toBeVisible();
});

const refusedOnce = { status: "error", error: { message: "Der Ordner ist gesperrt." } } as const;

test("a refused saving keeps what was typed, says why, and a later one succeeds (#502)", async () => {
  const backend = musterhausBackend();
  const panel = await notesPanel(backend);
  fireEvent.click(await within(panel).findByRole("button", { name: "Neue Notiz" }));
  const title = await within(panel).findByRole("textbox", { name: "Titel" });
  const text = within(panel).getByRole("textbox", { name: "Text" });
  const changeNote = vi.spyOn(backend, "changeNote").mockResolvedValueOnce(refusedOnce);

  fireEvent.change(title, { target: { value: "Besprechung" } });
  fireEvent.change(text, { target: { value: "Entwurf" } });
  fireEvent.blur(text);

  expect(await screen.findByText("Der Ordner ist gesperrt.")).toBeVisible();
  expect(title).toHaveValue("Besprechung");
  expect(text).toHaveValue("Entwurf");
  fireEvent.blur(text);
  expect(
    await within(panel).findByRole("button", { name: "note-001 · Besprechung" }),
  ).toBeVisible();
  expect(changeNote).toHaveBeenLastCalledWith("note-001", "Besprechung", "Entwurf");
  expect(text).toHaveValue("Entwurf");
});

test("a refused empty title shows the stored one again, but the text stays as typed (#502)", async () => {
  const backend = musterhausBackend();
  const panel = await notesPanel(backend);
  fireEvent.click(await within(panel).findByRole("button", { name: "Neue Notiz" }));
  const title = await within(panel).findByRole("textbox", { name: "Titel" });
  const text = within(panel).getByRole("textbox", { name: "Text" });

  fireEvent.change(text, { target: { value: "Entwurf" } });
  fireEvent.change(title, { target: { value: "" } });
  fireEvent.blur(title);

  await waitFor(() => expect(title).toHaveValue("Neue Notiz"));
  expect(text).toHaveValue("Entwurf");
});

test("choosing another note while the saving is refused changes nothing there, and the first keeps what was typed (#502)", async () => {
  const backend = musterhausBackend();
  const panel = await notesPanel(backend);
  const add = await within(panel).findByRole("button", { name: "Neue Notiz" });
  fireEvent.click(add);
  await within(panel).findByRole("listitem", { name: "note-001" });
  fireEvent.click(add);
  const second = await within(panel).findByRole("listitem", { name: "note-002" });
  const choose = (item: HTMLElement) => fireEvent.click(within(item).getByRole("button"));
  const text = () => within(panel).getByRole("textbox", { name: "Text" });
  choose(within(panel).getByRole("listitem", { name: "note-001" }));
  let refuse: () => void = () => {};
  vi.spyOn(backend, "changeNote").mockReturnValueOnce(
    new Promise((resolve) => {
      refuse = () => resolve(refusedOnce);
    }),
  );

  fireEvent.change(text(), { target: { value: "Entwurf" } });
  fireEvent.blur(text());
  choose(second);
  fireEvent.change(text(), { target: { value: "Zweite" } });
  refuse();

  expect(await screen.findByText("Der Ordner ist gesperrt.")).toBeVisible();
  expect(text()).toHaveValue("Zweite");
  choose(within(panel).getByRole("listitem", { name: "note-001" }));
  expect(text()).toHaveValue("Entwurf");
  fireEvent.blur(text());
  await waitFor(async () =>
    expect(await backend.notes()).toMatchObject({
      data: [{ id: "note-001", text: "Entwurf" }, { id: "note-002", text: "" }],
    }),
  );
  // Saved: Rückgängig shows the stored text, not the draft.
  await waitFor(() =>
    expect(undoButton()).toHaveAttribute("title", "Rückgängig: Notiz ändern (Strg+Z)"),
  );
  fireEvent.click(undoButton());
  await waitFor(() => expect(text()).toHaveValue(""));
  choose(within(panel).getByRole("listitem", { name: "note-002" }));
  choose(within(panel).getByRole("listitem", { name: "note-001" }));
  expect(text()).toHaveValue("");
});

/**
 * Lets the calls of `method` of `backend` wait until the returned function is called; then they
 * run in their order, as in the core (#501).
 */
function hold(backend: MockBackendClient, method: "createNote" | "changeNote"): () => void {
  let release: () => void = () => {};
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  if (method === "createNote") {
    const create = backend.createNote.bind(backend);
    vi.spyOn(backend, method).mockImplementation((...note) => held.then(() => create(...note)));
  } else {
    const change = backend.changeNote.bind(backend);
    vi.spyOn(backend, method).mockImplementation((...note) => held.then(() => change(...note)));
  }
  return release;
}

test("what is typed into the old note while the core still creates the new one is saved (#600)", async () => {
  const backend = musterhausBackend();
  const panel = await notesPanel(backend);
  const add = await within(panel).findByRole("button", { name: "Neue Notiz" });
  fireEvent.click(add);
  await within(panel).findByRole("listitem", { name: "note-001" });
  const text = () => within(panel).getByRole("textbox", { name: "Text" });
  const release = hold(backend, "createNote");

  fireEvent.click(add);
  fireEvent.change(text(), { target: { value: "Entwurf" } });
  release();

  // The new note takes the place of the old one, whose field nobody has left.
  await within(panel).findByRole("listitem", { name: "note-002" });
  await waitFor(() => expect(text()).toHaveValue(""));
  await waitFor(async () =>
    expect(await backend.notes()).toMatchObject({
      data: [{ id: "note-001", text: "Entwurf" }, { id: "note-002", text: "" }],
    }),
  );
  fireEvent.click(within(panel).getByRole("button", { name: /^note-001/ }));
  expect(text()).toHaveValue("Entwurf");
});

test("what is typed on while the core still saves the note stays, and Rückgängig goes back step by step (#600)", async () => {
  const backend = musterhausBackend();
  const panel = await notesPanel(backend);
  fireEvent.click(await within(panel).findByRole("button", { name: "Neue Notiz" }));
  const title = await within(panel).findByRole("textbox", { name: "Titel" });
  const text = within(panel).getByRole("textbox", { name: "Text" });
  const release = hold(backend, "changeNote");

  fireEvent.change(title, { target: { value: "Besprechung" } });
  fireEvent.change(text, { target: { value: "Ent" } });
  fireEvent.blur(text);
  fireEvent.change(text, { target: { value: "Entwurf" } });
  release();

  // The list shows the first saving; the field still has all that was typed.
  await within(panel).findByRole("button", { name: "note-001 · Besprechung" });
  expect(text).toHaveValue("Entwurf");
  fireEvent.blur(text);
  await waitFor(async () =>
    expect(await backend.notes()).toMatchObject({ data: [{ title: "Besprechung", text: "Entwurf" }] }),
  );
  fireEvent.click(undoButton());
  await waitFor(() => expect(text).toHaveValue("Ent"));
  fireEvent.click(undoButton());
  await waitFor(() => expect(text).toHaveValue(""));
  expect(title).toHaveValue("Neue Notiz");
});

test("typing back what the note had while the core still saves the change is saved too (#600)", async () => {
  const backend = musterhausBackend();
  const panel = await notesPanel(backend);
  fireEvent.click(await within(panel).findByRole("button", { name: "Neue Notiz" }));
  const text = await within(panel).findByRole("textbox", { name: "Text" });
  const release = hold(backend, "changeNote");

  fireEvent.change(text, { target: { value: "Entwurf" } });
  fireEvent.blur(text);
  fireEvent.change(text, { target: { value: "" } });
  fireEvent.blur(text);
  release();

  await waitFor(() => expect(backend.changeNote).toHaveBeenCalledTimes(2));
  await waitFor(async () => expect(await backend.notes()).toMatchObject({ data: [{ text: "" }] }));
  expect(text).toHaveValue("");
});

test("„Löschen“ removes the chosen note and Rückgängig brings it back", async () => {
  const backend = musterhausBackend();
  const panel = await notesPanel(backend);
  fireEvent.click(await within(panel).findByRole("button", { name: "Neue Notiz" }));
  await within(panel).findByRole("listitem", { name: "note-001" });

  fireEvent.click(within(panel).getByRole("button", { name: "Löschen" }));

  expect(await within(panel).findByText("Keine Notizen.")).toBeVisible();
  fireEvent.click(undoButton());
  expect(await within(panel).findByRole("listitem", { name: "note-001" })).toBeVisible();
});

test("without a name in the Git configuration no note is made and the core's message appears", async () => {
  const backend = musterhausBackend({ missingAuthorSettings: ["user.name"] });
  const panel = await notesPanel(backend);

  fireEvent.click(await within(panel).findByRole("button", { name: "Neue Notiz" }));

  expect(
    await screen.findByText("Für den Autor fehlt in der Git-Konfiguration user.name."),
  ).toBeVisible();
  expect(await backend.notes()).toEqual({ status: "ok", data: [] });
});
