import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import {
  branchMenu,
  branchOption,
  createBranch,
  expectCurrentBranch,
  switchToBranch,
} from "./branchSupport";
import { findToolButton } from "./shellButtons";

// „Branch aktualisieren“ im Kontextmenü des aktuellen Branch (#459, ADR 0019): mergt `main`
// in den Branch; die Wand, die inzwischen mit Main ID in `main` angekommen ist, erkennt der
// Merge über ihre Branch ID, ohne Dublette. Auf `main` gibt es den Eintrag nicht, und eine
// Ablehnung des Kerns steht unter dem Branch-Knopf.

const FOLDER = "C:\\Projekte\\Musterhaus";

const TAB = "Merge main → variante";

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

async function accepted(result: Promise<{ status: string }>) {
  expect((await result).status).toBe("ok");
}

/**
 * The mock with Musterhaus open: the branch `variante` (code VA) drew wall~VA-m23ynw, which
 * the merge into `main` gave wall-002; `main` then drew wall-003. The panel Git shows `main`;
 * the branches change through it, so its list knows them.
 */
async function variantArrivedInMain(): Promise<MockBackendClient> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  await createBranch("variante");
  await expectCurrentBranch("variante");
  await accepted(
    backend.createWall({ baseStorey: "storey-ground", start: [0, 3], end: [4, 3], parameters: [] }),
  );
  await accepted(backend.modelCommit("Nordwand", ""));
  await switchToBranch("main");
  await expectCurrentBranch("main");
  await accepted(backend.mergeStart("variante"));
  await accepted(backend.mergeKeepAll());
  await accepted(backend.mergeTakeAllWithoutConflict());
  await accepted(backend.mergeFinish());
  await accepted(
    backend.createWall({ baseStorey: "storey-ground", start: [0, 6], end: [4, 6], parameters: [] }),
  );
  await accepted(backend.modelCommit("Südwand", ""));
  return backend;
}

test("„Branch aktualisieren“ merges main into the branch and recognises the wall by its Branch ID", async () => {
  const backend = await variantArrivedInMain();
  await switchToBranch("variante");
  await expectCurrentBranch("variante");

  await branchMenu("variante", "Branch aktualisieren");

  await waitFor(() =>
    expect(screen.getByRole("tab", { name: TAB })).toHaveAttribute("aria-selected", "true"),
  );
  const tab = screen.getByRole("region", { name: TAB });
  fireEvent.click(within(tab).getByRole("button", { name: /^Schritt 2/ }));
  expect(rows(tab, "Schritt 2")).toEqual(["Wand wall-003 erstellt (offen)"]);
  fireEvent.click(within(tab).getByRole("button", { name: "Alle ohne Widerspruch übernehmen" }));
  await within(tab).findByRole("list", { name: "Ergebnis" });
  fireEvent.click(within(tab).getByRole("button", { name: "Merge abschließen" }));
  await waitFor(() => expect(screen.queryByRole("tab", { name: TAB })).toBeNull());

  const history = await backend.history(0, 1);
  expect(history.status === "ok" && history.data.map(({ title }) => title)).toEqual([
    "main in variante aktualisiert",
  ]);
  const variante = await backend.branchScene("variante", "storey-ground", null);
  expect(variante.status === "ok" && variante.data.walls.map(({ entityId }) => entityId)).toEqual([
    "wall-001",
    "wall-002",
    "wall-003",
  ]);
});

test("on main „Branch aktualisieren“ is greyed out", async () => {
  await variantArrivedInMain();
  await expectCurrentBranch("main");

  fireEvent.contextMenu(await branchOption("main"));

  expect(await screen.findByRole("menuitem", { name: "Branch aktualisieren" })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
});

test("Working Changes refuse „Branch aktualisieren“ with the message of the core", async () => {
  const backend = await variantArrivedInMain();
  await switchToBranch("variante");
  await expectCurrentBranch("variante");
  await accepted(
    backend.createWall({ baseStorey: "storey-ground", start: [0, 9], end: [4, 9], parameters: [] }),
  );

  await branchMenu("variante", "Branch aktualisieren");

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Branch aktualisieren braucht einen Stand ohne Working Changes: Erst committen oder verwerfen.",
  );
  expect(screen.queryByRole("tab", { name: TAB })).toBeNull();
});

test("after „Branch aktualisieren“ and a merge the project loads anew: the core may have migrated a branch (#682)", async () => {
  const backend = await variantArrivedInMain();
  await switchToBranch("variante");
  await expectCurrentBranch("variante");
  const refused = { status: "error", error: { message: "Abgelehnt" } } as const;
  vi.spyOn(backend, "updateBranch").mockResolvedValue(refused);
  vi.spyOn(backend, "mergeStart").mockResolvedValue(refused);
  const state = vi.spyOn(backend, "projectState");

  await branchMenu("variante", "Branch aktualisieren");
  await waitFor(() => expect(state).toHaveBeenCalledTimes(1));

  await branchMenu("main", "In variante mergen");
  await waitFor(() => expect(state).toHaveBeenCalledTimes(2));
});
