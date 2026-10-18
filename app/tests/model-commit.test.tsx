import { fireEvent, render, screen, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import { App } from "../src/App";
import {
  MockBackendClient,
  mockProject,
  type MockBackendState,
} from "../src/backend/MockBackendClient";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** A backend with the project Musterhaus among the recently used ones, with Working Changes. */
function musterhausBackend(state: MockBackendState = {}): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus"), workingChanges: true } },
    ...state,
  });
}

/** Opens Musterhaus from the start screen and then the dialog „Model Commit“ from the topbar. */
async function openCommitDialog(): Promise<HTMLElement> {
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  // The topbar shows an action only once it is offered, after the topbar itself.
  const topbar = await screen.findByRole("banner");
  fireEvent.click(await within(topbar).findByRole("button", { name: "Model Commit" }));
  return screen.getByRole("dialog", { name: "Model Commit" });
}

test("a message and „Commit“ make a Model Commit with the message; the dialog closes with a confirmation", async () => {
  const backend = musterhausBackend();
  const modelCommit = vi.spyOn(backend, "modelCommit");
  render(<App backend={backend} />);
  const dialog = await openCommitDialog();

  fireEvent.change(within(dialog).getByRole("textbox", { name: "Nachricht" }), {
    target: { value: "Erste Wand" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Commit" }));

  expect(await screen.findByRole("alert")).toHaveTextContent("Model Commit „Erste Wand“ erstellt.");
  expect(modelCommit).toHaveBeenCalledExactlyOnceWith("Erste Wand");
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});

test("without a message there is no Model Commit, also not with only spaces", async () => {
  const backend = musterhausBackend();
  const modelCommit = vi.spyOn(backend, "modelCommit");
  render(<App backend={backend} />);
  const dialog = await openCommitDialog();
  const field = within(dialog).getByRole<HTMLInputElement>("textbox", { name: "Nachricht" });
  const commit = within(dialog).getByRole("button", { name: "Commit" });

  for (const message of ["", "   "]) {
    fireEvent.change(field, { target: { value: message } });
    expect(commit).toBeDisabled();
    // As Enter in the field does.
    fireEvent.submit(field.form as HTMLFormElement);
  }

  expect(modelCommit).not.toHaveBeenCalled();
  expect(screen.getByRole("dialog", { name: "Model Commit" })).toBeInTheDocument();
});

const invalidMusterhaus = {
  ...mockProject(FOLDER, "Musterhaus"),
  diagnostics: [
    {
      severity: "error" as const,
      entityId: "wall-001",
      recordPath: "objects/wall-001.json",
      message: "wall axis must have a length greater than zero",
    },
  ],
};

// Result of the core, what the backend starts with, and the message of the core.
test.each<[string, MockBackendState, string]>([
  [
    "Keine Änderungen",
    { folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } } },
    "Keine Änderungen",
  ],
  [
    "blockiert",
    { folders: { [FOLDER]: { project: invalidMusterhaus, workingChanges: true } } },
    "Kein Model Commit möglich: Das Projekt hat 1 Fehler.",
  ],
  [
    "Autor fehlt",
    { missingAuthorSettings: ["user.name", "user.email"] },
    "Für den Autor des Model Commits fehlen in der Git-Konfiguration user.name und user.email.",
  ],
])("„%s“: the dialog shows the message of the core and stays open", async (_, state, message) => {
  const backend = musterhausBackend(state);
  const modelCommit = vi.spyOn(backend, "modelCommit");
  render(<App backend={backend} />);
  const dialog = await openCommitDialog();

  fireEvent.change(within(dialog).getByRole("textbox", { name: "Nachricht" }), {
    target: { value: "Erste Wand" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Commit" }));

  expect(await within(dialog).findByRole("alert")).toHaveTextContent(message);
  expect(modelCommit).toHaveBeenCalledExactlyOnceWith("Erste Wand");
  expect(screen.getByRole("dialog", { name: "Model Commit" })).toBe(dialog);
  expect(within(dialog).getByRole("textbox", { name: "Nachricht" })).toHaveValue("Erste Wand");
  expect(within(dialog).getByRole("button", { name: "Commit" })).toBeEnabled();
});

test("„Abbrechen“ closes the dialog without a Model Commit", async () => {
  const backend = musterhausBackend();
  const modelCommit = vi.spyOn(backend, "modelCommit");
  render(<App backend={backend} />);
  const dialog = await openCommitDialog();
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Nachricht" }), {
    target: { value: "Erste Wand" },
  });

  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));

  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(modelCommit).not.toHaveBeenCalled();
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
});
