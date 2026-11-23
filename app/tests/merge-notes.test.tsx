import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { branchMenu, newBranchButton, switchToBranch } from "./branchSupport";
import { findToolButton } from "./shellButtons";

// Notizen im Merge (#384): eine Notiz ist eine Zeile ohne Host („Notiz note-002 …“); legen beide
// Branches eine neue Notiz an, bleiben beide Notizen: die aus `variante` hat bis zum Abschluss
// ihre Branch ID und bekommt dann note-003 (#458).

const FOLDER = "C:\\Projekte\\Musterhaus";

const TAB = "Merge variante → main";

afterEach(() => {
  vi.restoreAllMocks();
});

/** The project Musterhaus with the wall wall-001, as last committed on `main`. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return project;
}

/** The first line of each row of the list `name` in the merge tab `tab`. */
function rows(tab: HTMLElement, name: string): (string | null | undefined)[] {
  const list = within(tab).getByRole("list", { name });
  return Array.from(list.children, (row) => row.firstElementChild?.textContent);
}

test("a new note on each branch keeps both notes, the incoming one with its Main ID at the finish", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  const accepted = async (result: Promise<{ status: string }>) =>
    expect((await result).status).toBe("ok");
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  await accepted(backend.createNote("Start", ""));
  await accepted(backend.modelCommit("Start", ""));
  fireEvent.click(newBranchButton());
  const dialog = await screen.findByRole("dialog", { name: "Neuer Branch" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "variante" },
  });
  await waitFor(() =>
    expect(within(dialog).getByRole("button", { name: "Anlegen" })).toBeEnabled(),
  );
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  await screen.findByRole("button", { name: "Branch variante" });
  await accepted(backend.createNote("Ortstermin", "Zufahrt vermessen"));
  await accepted(backend.modelCommit("Notiz", ""));
  await switchToBranch("main");
  await screen.findByRole("button", { name: "Branch main" });
  await accepted(backend.createNote("Besprechung", "Brüstung klären"));
  await accepted(backend.modelCommit("Notiz auf main", ""));

  await branchMenu("variante", "In main mergen");

  await waitFor(() =>
    expect(screen.getByRole("tab", { name: TAB })).toHaveAttribute("aria-selected", "true"),
  );
  const tab = screen.getByRole("region", { name: TAB });
  expect(rows(tab, "Schritt 1")).toEqual(["Notiz note-002 erstellt (offen)"]);

  fireEvent.click(within(tab).getByRole("button", { name: "Alle behalten" }));
  await within(tab).findByRole("list", { name: "Schritt 2" });
  expect(rows(tab, "Schritt 2")).toEqual(["Notiz note~VA-m23ynw erstellt (offen)"]);

  fireEvent.click(within(tab).getByRole("button", { name: "Alle ohne Widerspruch übernehmen" }));
  await within(tab).findByRole("list", { name: "Ergebnis" });
  fireEvent.click(within(tab).getByRole("button", { name: "Merge abschließen" }));
  await waitFor(() => expect(screen.queryByRole("tab", { name: TAB })).toBeNull());

  const notes = await backend.notes();
  expect(
    notes.status === "ok" ? notes.data.map(({ id, title }) => ({ id, title })) : notes,
  ).toEqual([
    { id: "note-001", title: "Start" },
    { id: "note-002", title: "Besprechung" },
    { id: "note-003", title: "Ortstermin" },
  ]);
});
