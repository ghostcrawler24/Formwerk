import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { findToolButton } from "./shellButtons";

// Gelöscht gegen geändert (#366): löscht main eine Wand, in der variante ein Fenster verschoben
// und ein zweites gesetzt hat, zeigt Schritt 2 eine Zeile an der Wand mit dem, was darin
// sitzt, und den zwei Wahlen „Gelöscht lassen“ und „Wiederherstellen wie variante“.

const FOLDER = "C:\\Projekte\\Musterhaus";

const TAB = "Merge variante → main";

afterEach(() => {
  vi.restoreAllMocks();
});

/** The project Musterhaus with the wall wall-001 on y = 0, 4 m along x. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return project;
}

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/** The part „Branches“ of the panel Git. */
function branchesPart(): HTMLElement {
  return within(screen.getByRole("region", { name: "Git" })).getByRole("region", {
    name: "Branches",
  });
}

/** The entry `name` of the context menu of the branch `branch`. */
async function branchMenu(branch: string, name: string): Promise<void> {
  const list = await within(branchesPart()).findByRole("list", { name: "Branches" });
  fireEvent.contextMenu(await within(list).findByRole("button", { name: branch }));
  fireEvent.click(await screen.findByRole("menuitem", { name }));
}

/** „Fenster anlegen“ in wall-001, 1 m wide, with its centre at `distance`. */
async function addWindow(backend: MockBackendClient, distance: number): Promise<void> {
  const result = await backend.createWindow({
    hostRef: "wall-001",
    distance,
    anchor: "center",
    exteriorSide: "left",
    parameters: [{ key: "width", value: 1.0 }],
  });
  expect(result.status).toBe("ok");
}

/**
 * Musterhaus opened with the window window-001 in wall-001, committed; on the branch `variante`
 * the window moved and a second one, window-002, set into the wall, on `main` the wall deleted,
 * each committed; `main` is current.
 */
async function deletedAgainstChanged(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  await addWindow(backend, 1.5);
  expect((await backend.modelCommit("Fenster", "")).status).toBe("ok");
  fireEvent.click(within(branchesPart()).getByRole("button", { name: "Neuer Branch…" }));
  const dialog = await screen.findByRole("dialog", { name: "Neuer Branch" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "variante" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  expect(
    (await backend.moveOpenings([{ entityId: "window-001", centerDistance: 1.0 }])).status,
  ).toBe("ok");
  await addWindow(backend, 3.0);
  expect((await backend.modelCommit("Fenster verschoben, zweites Fenster", "")).status).toBe("ok");
  await branchMenu("main", "Wechseln");
  await waitFor(() =>
    expect(within(branchesPart()).getByRole("button", { name: "main" })).toHaveAttribute(
      "aria-current",
      "true",
    ),
  );
  expect((await backend.deleteObjects(["wall-001"])).status).toBe("ok");
  expect((await backend.modelCommit("Wand gelöscht", "")).status).toBe("ok");
}

/** The tab Merge, once it is shown. */
async function findMergeTab(): Promise<HTMLElement> {
  await waitFor(() =>
    expect(screen.getByRole("tab", { name: TAB })).toHaveAttribute("aria-selected", "true"),
  );
  return screen.getByRole("region", { name: TAB });
}

test("a wall main deleted and variante changed inside is one row in step 2 with what sits in it and two choices", async () => {
  const backend = musterhausBackend();
  const answer = vi.spyOn(backend, "mergeAnswer");
  await deletedAgainstChanged(backend);
  await branchMenu("variante", "In main mergen");
  const tab = await findMergeTab();
  fireEvent.click(within(tab).getByRole("button", { name: "Alle behalten" }));
  await waitFor(() =>
    expect(within(tab).getByRole("button", { name: "Schritt 2 · 0/1" })).toHaveAttribute(
      "aria-current",
      "step",
    ),
  );

  const step2 = within(tab).getByRole("list", { name: "Schritt 2" });
  expect(step2.children).toHaveLength(1);
  const row = step2.children[0] as HTMLElement;
  expect(row.firstElementChild?.textContent).toBe("Wand wall-001 gelöscht (offen)");
  expect(
    within(within(row).getByRole("list", { name: "In wall-001" }))
      .getAllByRole("listitem")
      .map((item) => item.textContent),
  ).toEqual([
    "window-001 (in variante geändert oder neu)",
    "window-002 (in variante geändert oder neu)",
  ]);
  const choices = within(row).getByRole("group", { name: "Gelöscht gegen geändert: wall-001" });
  const keepDeleted = within(choices).getByRole("button", { name: "Gelöscht lassen" });
  const restore = within(choices).getByRole("button", { name: "Wiederherstellen wie variante" });
  expect(keepDeleted).toHaveAttribute("aria-pressed", "false");
  expect(restore).toHaveAttribute("aria-pressed", "false");

  // „Alle ohne Widerspruch übernehmen“ leaves the question open.
  fireEvent.click(within(tab).getByRole("button", { name: "Alle ohne Widerspruch übernehmen" }));
  await waitFor(() => expect(within(tab).queryByRole("alert")).toBeNull());
  expect(within(tab).getByRole("button", { name: "Ergebnis" })).toBeDisabled();

  fireEvent.click(restore);

  await waitFor(() =>
    expect(within(tab).getByRole("button", { name: "Ergebnis" })).toHaveAttribute(
      "aria-current",
      "step",
    ),
  );
  expect(answer).toHaveBeenCalledExactlyOnceWith("res:wall-001", "take");
  expect(
    [...within(tab).getByRole("list", { name: "Ergebnis" }).children].map(
      (item) => item.firstElementChild?.textContent,
    ),
  ).toEqual([
    "Wand wall-001 gleich geblieben",
    "Fenster window-001 geändert",
    "Fenster window-002 erstellt",
  ]);
  fireEvent.click(within(tab).getByRole("button", { name: "Schritt 2 · 1/1" }));
  expect(within(tab).getByText("Wand wall-001 gelöscht (wiederhergestellt)")).toBeInTheDocument();
  expect(within(tab).getByRole("button", { name: "Wiederherstellen wie variante" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});
