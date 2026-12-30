import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSavedView } from "../src/backend/mock/SavedViews";
import { createBranch, expectCurrentBranch, switchToBranch } from "./branchSupport";
import { findToolButton, showLeftPanels } from "./shellButtons";

// Das Kontextmenü des Navigators (#582): eine Saved View umbenennen, duplizieren und löschen, je
// ein Undo Step. Ihr offener Tab trägt den neuen Namen und schließt, wenn sie gelöscht wird; ein
// Grundriss und 3D lassen sich nicht löschen, der Eintrag nennt den Grund.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with the Saved Views „Umbau“ at 1:50 and „Übersicht“ at 1:200 of its floor plan. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  project.views = [
    { id: "view-001", viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
  ];
  project.savedViews = [
    mockSavedView("saved-view-001", "Umbau", "view-001", 50),
    mockSavedView("saved-view-002", "Übersicht", "view-001", 200),
  ];
  return project;
}

/** Opens `project` and gives the backend and the Navigator. */
async function openNavigator(
  project = musterhaus(),
): Promise<{ backend: MockBackendClient; navigator: HTMLElement }> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  await showLeftPanels();
  return { backend, navigator: await screen.findByRole("region", { name: "Navigator" }) };
}

function entry(navigator: HTMLElement, name: string): HTMLElement {
  return within(navigator).getByRole("button", { name });
}

/** The names of the Saved Views in the Navigator, from top to bottom. */
function savedViews(navigator: HTMLElement): (string | null)[] {
  const list = within(navigator).queryByRole("list", { name: "Saved Views" });
  return list === null
    ? []
    : within(list)
        .getAllByRole("button")
        .map((button) => button.textContent);
}

/** Shows the tab „Git“ of the left side. */
function showGit(): void {
  const left = screen.getByRole("complementary", { name: "Linkes Panel" });
  fireEvent.click(within(left).getByRole("tab", { name: "Git" }));
}

/** Opens the context menu of the entry `name` and gives its item `item`. */
function menuItem(navigator: HTMLElement, name: string, item: string): HTMLElement {
  fireEvent.contextMenu(entry(navigator, name));
  return within(screen.getByRole("menu")).getByRole("menuitem", { name: item });
}

/** Opens the Saved View `name` from the Navigator, saved at 1:`scale`. */
async function open(navigator: HTMLElement, name: string, scale: string): Promise<void> {
  fireEvent.doubleClick(entry(navigator, `${name} 1:${scale}`));
  await screen.findByRole("img", { name });
}

function paperScale(): HTMLElement {
  return within(screen.getByRole("contentinfo")).getByRole("combobox", { name: "Maßstab" });
}

function command(name: "Rückgängig" | "Wiederholen"): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name });
}

/** Opens „Umbenennen…“ of the entry `entryName` and types `name`. */
async function rename(navigator: HTMLElement, entryName: string, name: string) {
  fireEvent.click(menuItem(navigator, entryName, "Umbenennen…"));
  const dialog = await screen.findByRole("dialog", { name: "Saved View umbenennen" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: name },
  });
  return { dialog, ok: within(dialog).getByRole("button", { name: "Umbenennen" }) };
}

test("„Umbenennen…“ gives the Saved View another name, also in its open tab, which keeps what is unsaved; Rückgängig brings the old name back", async () => {
  const { navigator } = await openNavigator();
  await open(navigator, "Umbau", "50");
  fireEvent.change(paperScale(), { target: { value: "20" } });
  await screen.findByRole("tab", { name: "Umbau · main ungespeichert" });

  const { dialog, ok } = await rename(navigator, "Umbau 1:50 ungespeichert", " Bad ");
  fireEvent.click(ok);

  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  const tab = await screen.findByRole("tab", { name: "Bad · main ungespeichert" });
  expect(tab).toHaveAttribute("aria-selected", "true");
  expect(await screen.findByRole("img", { name: "Bad" })).toBeInTheDocument();
  expect(paperScale()).toHaveDisplayValue("1:20");
  expect(entry(navigator, "Bad 1:50 ungespeichert")).toHaveAttribute("aria-pressed", "true");
  expect(command("Rückgängig").title).toContain("Saved View umbenennen");

  fireEvent.click(command("Rückgängig"));

  await screen.findByRole("tab", { name: "Umbau · main ungespeichert" });
  expect(savedViews(navigator)).toEqual(["Umbau 1:50 ●", "Übersicht 1:200"]);
});

test("the dialog starts with the name, takes none without letters and not the same, and shows a refusal of the core", async () => {
  const { backend, navigator } = await openNavigator();
  fireEvent.click(menuItem(navigator, "Umbau 1:50", "Umbenennen…"));
  const dialog = await screen.findByRole("dialog", { name: "Saved View umbenennen" });
  const name = within(dialog).getByRole("textbox", { name: "Name" });
  const ok = within(dialog).getByRole("button", { name: "Umbenennen" });
  expect(name).toHaveValue("Umbau");
  expect(ok).toBeDisabled();
  fireEvent.change(name, { target: { value: "  " } });
  expect(ok).toBeDisabled();
  vi.spyOn(backend, "renameSavedView").mockResolvedValue({
    status: "error",
    error: { message: "invalid change: saved-view-001 is no Saved View" },
  });
  fireEvent.change(name, { target: { value: "Bad" } });

  fireEvent.click(ok);

  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    "saved-view-001 is no Saved View",
  );
  expect(savedViews(navigator)).toEqual(["Umbau 1:50", "Übersicht 1:200"]);
});

test("„Duplizieren“ makes one with an ID and a name of its own, as the original is saved, and selects it without opening it", async () => {
  const { backend, navigator } = await openNavigator();
  await open(navigator, "Umbau", "50");
  fireEvent.change(paperScale(), { target: { value: "20" } });
  await screen.findByRole("tab", { name: "Umbau · main ungespeichert" });

  fireEvent.click(menuItem(navigator, "Umbau 1:50 ungespeichert", "Duplizieren"));

  await waitFor(() =>
    expect(savedViews(navigator)).toEqual([
      "Umbau 1:50 ●",
      "Übersicht 1:200",
      "Umbau Kopie 1:50",
    ]),
  );
  expect(entry(navigator, "Umbau Kopie 1:50")).toHaveAttribute("aria-pressed", "true");
  expect(screen.queryByRole("tab", { name: /^Umbau Kopie/ })).toBeNull();
  expect(command("Rückgängig").title).toContain("Saved View duplizieren");
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.savedViews?.at(-1)).toEqual(
    mockSavedView("saved-view-003", "Umbau Kopie", "view-001", 50),
  );

  fireEvent.click(command("Rückgängig"));

  await waitFor(() =>
    expect(savedViews(navigator)).toEqual(["Umbau 1:50 ●", "Übersicht 1:200"]),
  );
});

test("„Löschen“ closes the tab of the Saved View; Rückgängig lists it again, and it opens as it was saved", async () => {
  const { navigator } = await openNavigator();
  await open(navigator, "Übersicht", "200");
  await open(navigator, "Umbau", "50");
  fireEvent.change(paperScale(), { target: { value: "20" } });
  await screen.findByRole("tab", { name: "Umbau · main ungespeichert" });

  fireEvent.click(menuItem(navigator, "Umbau 1:50 ungespeichert", "Löschen"));

  await waitFor(() => expect(screen.queryByRole("tab", { name: /^Umbau/ })).toBeNull());
  expect(screen.getByRole("tab", { name: "Übersicht · main" })).toBeInTheDocument();
  expect(savedViews(navigator)).toEqual(["Übersicht 1:200"]);
  expect(command("Rückgängig").title).toContain("Saved View löschen");

  fireEvent.click(command("Rückgängig"));

  await waitFor(() => expect(savedViews(navigator)).toEqual(["Umbau 1:50", "Übersicht 1:200"]));
  expect(screen.queryByRole("tab", { name: /^Umbau/ })).toBeNull();
  await open(navigator, "Umbau", "50");
  expect(paperScale()).toHaveDisplayValue("1:50");
});

test("a floor plan and 3D open from their menu, but „Löschen“ is greyed out and says why", async () => {
  const { navigator } = await openNavigator();

  const plan = menuItem(navigator, "Erdgeschoss", "Löschen");
  expect(plan).toHaveAttribute("aria-disabled", "true");
  expect(plan.title).toBe(
    "Der Grundriss gehört zum Geschoss „Erdgeschoss“ und wird nur mit ihm gelöscht",
  );
  fireEvent.click(plan);
  expect(entry(navigator, "Erdgeschoss")).toBeInTheDocument();
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });

  const threeD = menuItem(navigator, "3D", "Löschen");
  expect(threeD).toHaveAttribute("aria-disabled", "true");
  expect(threeD.title).toBe("Die 3D-Ansicht gehört zum Projekt");
  fireEvent.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: "Öffnen" }));

  await screen.findByRole("img", { name: "3D" });
  expect(screen.queryByRole("menu")).toBeNull();
});

test("the menu opens a Saved View; one whose View is missing neither opens nor is duplicated, but can be deleted", async () => {
  const project = musterhaus();
  project.savedViews?.push(mockSavedView("saved-view-003", "Alt", "view-009", 50));
  const { navigator } = await openNavigator(project);

  fireEvent.click(menuItem(navigator, "Umbau 1:50", "Öffnen"));
  await screen.findByRole("img", { name: "Umbau" });

  const broken = menuItem(navigator, "Alt 1:50", "Öffnen");
  expect(broken).toHaveAttribute("aria-disabled", "true");
  expect(broken.title).toBe("Die View, die sie zeigt, fehlt im Projekt");
  expect(
    within(screen.getByRole("menu")).getByRole("menuitem", { name: "Duplizieren" }),
  ).toHaveAttribute("aria-disabled", "true");
  fireEvent.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: "Löschen" }));

  await waitFor(() => expect(savedViews(navigator)).toEqual(["Umbau 1:50", "Übersicht 1:200"]));
});

test("deleted on a branch, the Saved View is still there on main", async () => {
  const { backend, navigator } = await openNavigator();
  await backend.modelCommit("Start", "");
  showGit();
  await createBranch("variante");
  await expectCurrentBranch("variante");
  await showLeftPanels();
  fireEvent.click(menuItem(navigator, "Umbau 1:50", "Löschen"));
  await waitFor(() => expect(savedViews(navigator)).toEqual(["Übersicht 1:200"]));
  await backend.modelCommit("Ohne Umbau", "");

  showGit();
  await switchToBranch("main");
  await expectCurrentBranch("main");
  await showLeftPanels();

  await waitFor(() => expect(savedViews(navigator)).toEqual(["Umbau 1:50", "Übersicht 1:200"]));
});
