import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { branchMenu, expectCurrentBranch, newBranchButton, switchToBranch } from "./branchSupport";
import { findToolButton } from "./shellButtons";

// Merge nach main mit Wechsel auf die Main ID (#458, ADR 0019): der Tab Merge zeigt bis zum
// Abschluss nur die Branch IDs; erst der Abschluss gibt der Wand aus `variante` ihre Main ID,
// und der Merge-Commit nennt sie.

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

test("the merge into main shows the Branch IDs until the finish gives the Main ID", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  const accepted = async (result: Promise<{ status: string }>) =>
    expect((await result).status).toBe("ok");
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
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
  await expectCurrentBranch("variante");
  await accepted(
    backend.createWall({ baseStorey: "storey-ground", start: [0, 3], end: [4, 3], parameters: [] }),
  );
  await accepted(backend.modelCommit("Nordwand", ""));
  await switchToBranch("main");
  await expectCurrentBranch("main");

  await branchMenu("variante", "In main mergen");

  await waitFor(() =>
    expect(screen.getByRole("tab", { name: TAB })).toHaveAttribute("aria-selected", "true"),
  );
  const tab = screen.getByRole("region", { name: TAB });
  fireEvent.click(within(tab).getByRole("button", { name: /^Schritt 2/ }));
  expect(rows(tab, "Schritt 2")).toEqual(["Wand wall~VA-m23ynw erstellt (offen)"]);
  fireEvent.click(within(tab).getByRole("button", { name: "Alle ohne Widerspruch übernehmen" }));
  await within(tab).findByRole("list", { name: "Ergebnis" });
  expect(within(tab).queryByText(/wall-002/)).toBeNull();

  fireEvent.click(within(tab).getByRole("button", { name: "Merge abschließen" }));
  await waitFor(() => expect(screen.queryByRole("tab", { name: TAB })).toBeNull());

  const history = await backend.history(0, 1);
  expect(history.status === "ok" && history.data.map(({ title, description }) => ({ title, description }))).toEqual([
    { title: "Merge variante in main", description: "- wall~VA-m23ynw heißt jetzt wall-002" },
  ]);
  const main = await backend.branchScene("main", "storey-ground", null);
  expect(main.status === "ok" && main.data.walls.map(({ entityId }) => entityId)).toEqual([
    "wall-001",
    "wall-002",
  ]);
});
