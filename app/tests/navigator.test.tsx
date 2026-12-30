import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, ViewRegion } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSavedView } from "../src/backend/mock/SavedViews";
import { roundCoordinate } from "../src/plan/WallPlan";
import { viewportContent } from "../src/viewport";
import { newBranchButton, switchToBranch } from "./branchSupport";
import { centerTabs, findToolButton, showLeftPanels } from "./shellButtons";
import { VIEWPORT_SIZE } from "./viewportSize";

// Der Navigator (#580): die Abschnitte *Views* und *Saved Views* im linken Panel, „Saved View
// anlegen…“ für den gezeigten Grundriss, und jede Saved View in einem eigenen Tab mit ihrem
// Maßstab.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with a wall on each of its two Storeys and the floor plan View of each. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys.push({ id: "storey-001", name: "Obergeschoss", elevation: 3, height: 3 });
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
    mockStoreyScene("storey-001", [
      { entityId: "wall-002", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  project.views = [
    { id: "view-001", viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
    { id: "view-002", viewType: "floorPlan", name: "Obergeschoss", storeyId: "storey-001" },
  ];
  return project;
}

function backendWith(project: ProjectState): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** Opens Musterhaus from the start screen, shows the tab „Panels“ and gives the Navigator. */
async function openNavigator(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  await showLeftPanels();
  return screen.findByRole("region", { name: "Navigator" });
}

/** Shows the tab „Git“ of the left side. */
function showGit(): void {
  const left = screen.getByRole("complementary", { name: "Linkes Panel" });
  fireEvent.click(within(left).getByRole("tab", { name: "Git" }));
}

/** The names of the entries of the section `name` of the Navigator, from top to bottom. */
function entries(navigator: HTMLElement, name: "Views" | "Saved Views"): string[] {
  const list = within(navigator).queryByRole("list", { name });
  return list === null
    ? []
    : within(list)
        .getAllByRole("button")
        .map((entry) => entry.textContent ?? "");
}

/** The entry of the Navigator whose text is `text`. */
function entry(navigator: HTMLElement, text: string): HTMLElement {
  return within(navigator).getByRole("button", { name: text });
}

/** Creates a Saved View of the plan shown with the dialog „Saved View anlegen“. */
async function createWithDialog(navigator: HTMLElement, name: string, scale: string) {
  fireEvent.click(within(navigator).getByRole("button", { name: "Saved View anlegen…" }));
  const dialog = await screen.findByRole("dialog", { name: "Saved View anlegen" });
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Maßstab" }), {
    target: { value: scale },
  });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: name },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
}

/** The tabs of the middle. */
function viewTabs(): (string | null)[] {
  return centerTabs().map((tab) => tab.textContent);
}

/** The choice „Maßstab“ in the status bar. */
function paperScale(): HTMLElement {
  return within(screen.getByRole("contentinfo")).getByRole("combobox", { name: "Maßstab" });
}

/** The width of each line of the plan `name` in the model, in m, once it is drawn. */
async function lineWidths(name: string): Promise<number[]> {
  const plan = await screen.findByRole("img", { name });
  await waitFor(() => expect(viewportContent(plan)?.plan?.lines.length).toBeGreaterThan(0));
  return (viewportContent(plan)?.plan?.lines ?? []).map((line) => line.width);
}

test("the Navigator lists the floor plan of each Storey, the highest first, and 3D under Views, and none under Saved Views", async () => {
  const navigator = await openNavigator(backendWith(musterhaus()));

  expect(entries(navigator, "Views")).toEqual(["Obergeschoss", "Erdgeschoss", "3D"]);
  expect(entries(navigator, "Saved Views")).toEqual([]);
  expect(navigator).toHaveTextContent("Keine Saved Views.");
});

test("a click selects a View, a double click opens its tab, also a closed one", async () => {
  const navigator = await openNavigator(backendWith(musterhaus()));
  const upper = entry(navigator, "Obergeschoss");

  fireEvent.click(upper);

  expect(upper).toHaveAttribute("aria-pressed", "true");
  expect(screen.getByRole("img", { name: "Grundriss Erdgeschoss" })).toBeVisible();

  fireEvent.click(screen.getByRole("button", { name: "Grundriss Obergeschoss · main schließen" }));
  expect(screen.queryByRole("tab", { name: "Grundriss Obergeschoss · main" })).toBeNull();
  fireEvent.doubleClick(upper);

  await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  expect(upper).toHaveAttribute("aria-current", "true");
  expect(entry(navigator, "Erdgeschoss")).not.toHaveAttribute("aria-current");
});

test("„Saved View anlegen…“ keeps the plan shown with a name, its region and a scale; opened as a tab, its scale holds for the pens, and the plan itself stays at 1:100", async () => {
  const backend = backendWith(musterhaus());
  const navigator = await openNavigator(backend);
  const atHundred = await lineWidths("Grundriss Erdgeschoss");
  expect(paperScale()).toHaveDisplayValue("1:100");
  // The whole plan as wide as the window (#584).
  const { centre, pixelsPerMetre } = viewportContent(
    screen.getByRole("img", { name: "Grundriss Erdgeschoss" }),
  )!;
  const shownRegion: ViewRegion = {
    center: [centre.x, centre.y],
    width: roundCoordinate(VIEWPORT_SIZE.width / pixelsPerMetre),
  };

  await createWithDialog(navigator, "Umbau", "50");

  await waitFor(() => expect(entries(navigator, "Saved Views")).toEqual(["Umbau 1:50"]));
  expect(entry(navigator, "Umbau 1:50")).toHaveAttribute("aria-pressed", "true");
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.savedViews).toEqual([
    mockSavedView("saved-view-001", "Umbau", "view-001", 50, [], { region: shownRegion }),
  ]);
  // Creating opens no tab; the double click does.
  expect(viewTabs()).not.toContain("Umbau · main");
  fireEvent.doubleClick(entry(navigator, "Umbau 1:50"));

  const atFifty = await lineWidths("Umbau");
  expect(screen.getByRole("tab", { name: "Umbau · main" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  expect(paperScale()).toHaveDisplayValue("1:50");
  expect(atFifty).toHaveLength(atHundred.length);
  atFifty.forEach((width, index) => expect(width * 2).toBeCloseTo(atHundred[index], 9));

  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss · main" }));
  expect(await lineWidths("Grundriss Erdgeschoss")).toEqual(atHundred);
  expect(paperScale()).toHaveDisplayValue("1:100");
});

/** Musterhaus with two Saved Views of the floor plan of the Erdgeschoss, 1:50 and 1:200. */
function withTwoSavedViews(): ProjectState {
  return {
    ...musterhaus(),
    savedViews: [
      mockSavedView("saved-view-001", "Umbau", "view-001", 50),
      mockSavedView("saved-view-002", "Übersicht", "view-001", 200),
    ],
  };
}

test("two Saved Views of the same View are open at once, each with its own scale; a scale chosen in one holds until its tab is closed", async () => {
  const navigator = await openNavigator(backendWith(withTwoSavedViews()));
  // Of a project opened again they stand in the Navigator, not among the tabs.
  expect(entries(navigator, "Saved Views")).toEqual(["Umbau 1:50", "Übersicht 1:200"]);
  expect(viewTabs()).toEqual([
    "Grundriss Erdgeschoss · main",
    "Grundriss Obergeschoss · main",
    "3D · main",
  ]);

  fireEvent.doubleClick(entry(navigator, "Umbau 1:50"));
  const atFifty = await lineWidths("Umbau");
  fireEvent.doubleClick(entry(navigator, "Übersicht 1:200"));
  const atTwoHundred = await lineWidths("Übersicht");

  expect(viewTabs()).toEqual(expect.arrayContaining(["Umbau · main", "Übersicht · main"]));
  atTwoHundred.forEach((width, index) => expect(width).toBeCloseTo(atFifty[index] * 4, 9));

  fireEvent.change(paperScale(), { target: { value: "20" } });
  fireEvent.click(screen.getByRole("tab", { name: "Umbau · main" }));
  await screen.findByRole("img", { name: "Umbau" });
  expect(paperScale()).toHaveDisplayValue("1:50");
  // Its tab says that the scale chosen is not saved (#581).
  fireEvent.click(screen.getByRole("tab", { name: "Übersicht · main ungespeichert" }));
  await screen.findByRole("img", { name: "Übersicht" });
  expect(paperScale()).toHaveDisplayValue("1:20");

  fireEvent.click(screen.getByRole("button", { name: "Übersicht · main schließen" }));
  expect(screen.queryByRole("tab", { name: "Übersicht · main" })).toBeNull();
  await waitFor(() =>
    expect(entries(navigator, "Saved Views")).toEqual(["Umbau 1:50", "Übersicht 1:200"]),
  );
  fireEvent.keyDown(entry(navigator, "Übersicht 1:200"), { key: "Enter" });

  await screen.findByRole("img", { name: "Übersicht" });
  expect(paperScale()).toHaveDisplayValue("1:200");
});

test("the dialog starts with the plan shown: its Storey, its scale and a name of both, which follows the scale until it is typed", async () => {
  const navigator = await openNavigator(backendWith(musterhaus()));
  fireEvent.doubleClick(entry(navigator, "Obergeschoss"));
  await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  fireEvent.change(paperScale(), { target: { value: "20" } });

  fireEvent.click(within(navigator).getByRole("button", { name: "Saved View anlegen…" }));

  const dialog = await screen.findByRole("dialog", { name: "Saved View anlegen" });
  const name = within(dialog).getByRole("textbox", { name: "Name" });
  const scale = within(dialog).getByRole("combobox", { name: "Maßstab" });
  expect(dialog).toHaveTextContent("Grundriss Obergeschoss");
  expect(scale).toHaveDisplayValue("1:20");
  expect(name).toHaveValue("Obergeschoss 1:20");
  fireEvent.change(scale, { target: { value: "25" } });
  expect(name).toHaveValue("Obergeschoss 1:25");
  fireEvent.change(name, { target: { value: "Bad" } });
  fireEvent.change(scale, { target: { value: "10" } });
  expect(name).toHaveValue("Bad");
  fireEvent.change(name, { target: { value: "  " } });
  expect(within(dialog).getByRole("button", { name: "Anlegen" })).toBeDisabled();
});

test("when the core refuses, the dialog stays open with its message", async () => {
  const backend = backendWith(musterhaus());
  const navigator = await openNavigator(backend);
  vi.spyOn(backend, "createSavedView").mockResolvedValue({
    status: "error",
    error: { message: "invalid change: view-001 is no View" },
  });
  fireEvent.click(within(navigator).getByRole("button", { name: "Saved View anlegen…" }));
  const dialog = await screen.findByRole("dialog", { name: "Saved View anlegen" });

  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));

  expect(await within(dialog).findByRole("alert")).toHaveTextContent("view-001 is no View");
  expect(entries(navigator, "Saved Views")).toEqual([]);
});

test("Rückgängig of „Saved View anlegen“ closes its tab; Wiederholen lists it again, at its saved scale", async () => {
  const navigator = await openNavigator(backendWith(musterhaus()));
  await createWithDialog(navigator, "Umbau", "50");
  fireEvent.doubleClick(await within(navigator).findByRole("button", { name: "Umbau 1:50" }));
  await screen.findByRole("img", { name: "Umbau" });
  fireEvent.change(paperScale(), { target: { value: "10" } });
  const command = (name: string) => within(screen.getByRole("banner")).getByRole("button", { name });

  fireEvent.click(command("Rückgängig"));

  await waitFor(() => expect(screen.queryByRole("tab", { name: "Umbau · main" })).toBeNull());
  expect(entries(navigator, "Saved Views")).toEqual([]);

  fireEvent.click(command("Wiederholen"));

  fireEvent.doubleClick(await within(navigator).findByRole("button", { name: "Umbau 1:50" }));
  await screen.findByRole("img", { name: "Umbau" });
  expect(paperScale()).toHaveDisplayValue("1:50");
});

test("F2 in 3D goes back to the Saved View shown last, and to the plan of its Storey once its tab is closed", async () => {
  const navigator = await openNavigator(backendWith(withTwoSavedViews()));
  fireEvent.doubleClick(entry(navigator, "Umbau 1:50"));
  await screen.findByRole("img", { name: "Umbau" });
  fireEvent.click(screen.getByRole("tab", { name: "3D · main" }));
  await screen.findByRole("img", { name: "3D" });

  fireEvent.keyDown(document.body, { key: "F2" });

  await screen.findByRole("img", { name: "Umbau" });
  fireEvent.click(screen.getByRole("tab", { name: "3D · main" }));
  await screen.findByRole("img", { name: "3D" });
  fireEvent.click(screen.getByRole("button", { name: "Umbau · main schließen" }));

  fireEvent.keyDown(document.body, { key: "F2" });

  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
});

test("a scale the choice does not offer, e.g. 1:75 of a file, holds and stands in the choice", async () => {
  const project = musterhaus();
  project.savedViews = [mockSavedView("saved-view-001", "Druck", "view-001", 75)];
  const navigator = await openNavigator(backendWith(project));

  fireEvent.doubleClick(entry(navigator, "Druck 1:75"));

  await screen.findByRole("img", { name: "Druck" });
  expect(paperScale()).toHaveDisplayValue("1:75");
  const offered = within(paperScale())
    .getAllByRole("option")
    .map((option) => option.textContent);
  expect(offered.slice(5, 9)).toEqual(["1:25", "1:50", "1:75", "1:100"]);
});

test("a Saved View whose View is missing cannot be opened, and a project without Views offers none to keep", async () => {
  const project = musterhaus();
  project.savedViews = [mockSavedView("saved-view-001", "Alt", "view-009", 50)];
  const navigator = await openNavigator(backendWith(project));

  const old = entry(navigator, "Alt 1:50");
  expect(old).toHaveAttribute("title", "Alt: Die View, die sie zeigt, fehlt im Projekt.");
  fireEvent.doubleClick(old);

  expect(viewTabs()).not.toContain("Alt · main");
});

test("a project from before the Views names why no Saved View can be created", async () => {
  const project = musterhaus();
  project.views = [];
  const navigator = await openNavigator(backendWith(project));

  const create = within(navigator).getByRole("button", { name: "Saved View anlegen…" });
  expect(create).toHaveAttribute("aria-disabled", "true");
  expect(create.title).toContain("keine gespeicherte View");
  // The floor plans are there all the same.
  fireEvent.doubleClick(entry(navigator, "Obergeschoss"));
  await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
});

test("a Saved View created on a branch belongs to it: after the switch back its tab is closed and the Navigator no longer lists it", async () => {
  const backend = backendWith(withTwoSavedViews());
  const navigator = await openNavigator(backend);
  await backend.modelCommit("Start", "");
  showGit();
  fireEvent.click(newBranchButton());
  const dialog = await screen.findByRole("dialog", { name: "Neuer Branch" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "variante" },
  });
  await waitFor(() =>
    expect(within(dialog).getByRole("button", { name: "Anlegen" })).toBeEnabled(),
  );
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
  await screen.findByRole("button", { name: "Branch variante" });
  await showLeftPanels();
  await createWithDialog(navigator, "Variante", "50");
  fireEvent.doubleClick(await within(navigator).findByRole("button", { name: "Variante 1:50" }));
  await screen.findByRole("tab", { name: "Variante · variante" });
  await backend.modelCommit("Variante", "");

  showGit();
  await switchToBranch("main");

  await waitFor(() => expect(screen.queryByRole("tab", { name: /^Variante/ })).toBeNull());
  await showLeftPanels();
  expect(entries(navigator, "Saved Views")).toEqual(["Umbau 1:50", "Übersicht 1:200"]);
});

test("the tab of a Saved View compares with the last commit like the plan of its Storey", async () => {
  const backend = backendWith(withTwoSavedViews());
  const navigator = await openNavigator(backend);
  await backend.modelCommit("Start", "");
  const compared = vi.spyOn(backend, "compareScene");
  fireEvent.doubleClick(entry(navigator, "Umbau 1:50"));
  await screen.findByRole("img", { name: "Umbau" });

  fireEvent.click(screen.getByRole("button", { name: "Vergleich" }));

  await screen.findByRole("region", { name: "Änderungen" });
  await waitFor(() => expect(compared).toHaveBeenCalledTimes(1));
  expect(compared.mock.calls[0][0]).toBe("storey-ground");
});
