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
