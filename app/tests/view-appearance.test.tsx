import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ParameterSetting, ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSavedView } from "../src/backend/mock/SavedViews";
import { viewportContent } from "../src/viewport";
import { branchMenu, createBranch, expectCurrentBranch, switchToBranch } from "./branchSupport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, showLeftPanels } from "./shellButtons";

/*
 * Die View Overrides in der Oberfläche (#592) an Seam C: „Darstellung in dieser View…“ im
 * Kontextmenü des Grundrisses setzt sie für die Auswahl und nimmt sie zurück, der Navigator nennt
 * die der gewählten View, auch die ausgeblendeter und fehlender Bauteile, und setzt sie dort
 * zurück. Was sie zeichnen, prüft `view-overrides.test.ts`.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const ENTRY = "Darstellung in dieser View…";
const DIALOG = "Darstellung in dieser View";
const ON_WALL_001: Metres = { x: 2, y: -0.04 };
const ON_WALL_002: Metres = { x: 2, y: 2.96 };

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001 and wall-002 on the ground floor and wall-003 on the upper one. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys.push({ id: "storey-001", name: "Obergeschoss", elevation: 3, height: 3 });
  project.views = [
    { id: "view-001", viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
    { id: "view-002", viewType: "floorPlan", name: "Obergeschoss", storeyId: "storey-001" },
  ];
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
    mockStoreyScene("storey-001", [
      { entityId: "wall-003", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return project;
}

function backendWith(project: ProjectState = musterhaus()): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** The Navigator, with the tab „Panels“ of the left side shown. */
async function openNavigator(): Promise<HTMLElement> {
  await showLeftPanels();
  return screen.findByRole("region", { name: "Navigator" });
}

function at(plan: HTMLElement, point: Metres) {
  return clientPoint(plan, point, viewportContent(plan)?.centre);
}

/** Opens the context menu at `point` of `plan`; its entry „Darstellung in dieser View…“. */
async function menuEntry(plan: HTMLElement, point: Metres): Promise<HTMLElement> {
  fireEvent.contextMenu(plan, { button: 2, ...at(plan, point) });
  return within(await screen.findByRole("menu")).getByRole("menuitem", { name: ENTRY });
}

/** The open dialog, once its fields are there. */
async function appearanceDialog(): Promise<HTMLElement> {
  const dialog = await screen.findByRole("dialog", { name: DIALOG });
  await within(dialog).findByRole("combobox", { name: "Sichtbarkeit" });
  return dialog;
}

async function openDialog(plan: HTMLElement, point: Metres): Promise<HTMLElement> {
  fireEvent.click(await menuEntry(plan, point));
  return appearanceDialog();
}

function choose(dialog: HTMLElement, field: string, value: string): void {
  fireEvent.change(within(dialog).getByRole("combobox", { name: field }), { target: { value } });
}

function setColor(dialog: HTMLElement, field: "Farbe" | "Füllung", value: string): void {
  fireEvent.click(within(dialog).getByRole("checkbox", { name: `${field} festlegen` }));
  fireEvent.change(within(dialog).getByLabelText(field, { selector: "input[type=color]" }), {
    target: { value },
  });
}

async function press(dialog: HTMLElement, button: string): Promise<void> {
  fireEvent.click(within(dialog).getByRole("button", { name: button }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
}

/** The colours of the lines of the component `entityId` in the plan, each once. */
function colours(plan: HTMLElement, entityId: string): string[] {
  const lines = viewportContent(plan)?.plan?.lines ?? [];
  return [...new Set(lines.filter((line) => line.entityId === entityId).map((line) => line.color))];
}

/** The rows of the section „View Overrides“ of the Navigator, each as its text. */
function overrides(navigator: HTMLElement): string[] {
  const list = within(navigator).queryByRole("list", { name: "View Overrides" });
  return list === null
    ? []
    : within(list)
        .getAllByRole("listitem")
        .map((row) => row.textContent ?? "");
}

function undoButton(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" });
}

const set = (key: string, value: ParameterSetting["value"]): ParameterSetting => ({ key, value });

/** What the core holds for the components of the View `viewId`, by their IDs. */
async function held(backend: MockBackendClient): Promise<Record<string, ParameterSetting[]>> {
  const state = await backend.projectState();
  if (state.status !== "ok") {
    throw new Error(state.error.message);
  }
  return Object.fromEntries(
    (state.data.viewOverrides ?? []).map(({ entityId, values }) => [entityId ?? "", values]),
  );
}

test("„Darstellung in dieser View…“ sets pen, colour, fill and Line Type of the wall, one Undo Step", async () => {
  const backend = backendWith();
  const setOverride = vi.spyOn(backend, "setViewOverride");
  const plan = await openPlan(backend);
  const own = colours(plan, "wall-001");

  const dialog = await openDialog(plan, ON_WALL_001);
  expect(dialog).toHaveTextContent("Erdgeschoss");
  expect(within(dialog).getByRole("button", { name: "Zurücksetzen" })).toBeDisabled();
  for (const field of ["Sichtbarkeit", "Stift", "Linientyp"]) {
    expect(within(dialog).getByRole("combobox", { name: field })).toHaveValue("");
  }
  setColor(dialog, "Farbe", "#ff0000");
  setColor(dialog, "Füllung", "#eeeeee");
  choose(dialog, "Linientyp", "line-type-002");
  await press(dialog, "OK");

  expect(setOverride).toHaveBeenCalledExactlyOnceWith("view-001", ["wall-001"], [
    set("color", "#ff0000"),
    set("fill", "#eeeeee"),
    set("lineTypeRef", "line-type-002"),
  ]);
  await waitFor(() => expect(colours(plan, "wall-001")).toEqual(["#ff0000"]));
  expect(colours(plan, "wall-002")).toEqual(own);
  expect(undoButton()).toHaveAttribute(
    "title",
    "Rückgängig: Darstellung in View ändern (Strg+Z)",
  );
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(colours(plan, "wall-001")).toEqual(own));
});

test("the dialog starts with what the view says, OK without a change calls nothing, an emptied field goes", async () => {
  const backend = backendWith();
  const plan = await openPlan(backend);
  let dialog = await openDialog(plan, ON_WALL_001);
  setColor(dialog, "Farbe", "#ff0000");
  choose(dialog, "Linientyp", "line-type-002");
  await press(dialog, "OK");
  const setOverride = vi.spyOn(backend, "setViewOverride");

  dialog = await openDialog(plan, ON_WALL_001);
  expect(within(dialog).getByRole("checkbox", { name: "Farbe festlegen" })).toBeChecked();
  expect(within(dialog).getByRole("combobox", { name: "Linientyp" })).toHaveValue("line-type-002");
  await press(dialog, "OK");
  expect(setOverride).not.toHaveBeenCalled();

  dialog = await openDialog(plan, ON_WALL_001);
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Farbe festlegen" }));
  await press(dialog, "OK");
  expect(setOverride).toHaveBeenCalledExactlyOnceWith("view-001", ["wall-001"], [
    set("color", null),
  ]);
  expect(await held(backend)).toEqual({ "wall-001": [set("lineTypeRef", "line-type-002")] });
});

test("several components at once: what they do not share is „verschieden“ and stays unless it is set", async () => {
  const backend = backendWith();
  const plan = await openPlan(backend);
  let dialog = await openDialog(plan, ON_WALL_001);
  setColor(dialog, "Farbe", "#ff0000");
  choose(dialog, "Linientyp", "line-type-002");
  await press(dialog, "OK");

  fireEvent.click(plan, { ...at(plan, ON_WALL_002), shiftKey: true });
  dialog = await openDialog(plan, ON_WALL_002);
  expect(dialog).toHaveTextContent("2 Bauteile");
  expect(within(dialog).getByRole("combobox", { name: "Linientyp" })).toHaveDisplayValue(
    "verschieden",
  );
  expect(within(dialog).getAllByText("verschieden").length).toBeGreaterThanOrEqual(2);
  choose(dialog, "Stift", "2");
  await press(dialog, "OK");
  expect(await held(backend)).toEqual({
    "wall-001": [set("pen", 2), set("color", "#ff0000"), set("lineTypeRef", "line-type-002")],
    "wall-002": [set("pen", 2)],
  });

  // Set and emptied again, the colour goes from both.
  dialog = await openDialog(plan, ON_WALL_002);
  const color = within(dialog).getByRole("checkbox", { name: "Farbe festlegen" });
  fireEvent.click(color);
  fireEvent.click(color);
  await press(dialog, "OK");
  expect(await held(backend)).toEqual({
    "wall-001": [set("pen", 2), set("lineTypeRef", "line-type-002")],
    "wall-002": [set("pen", 2)],
  });

  // „Zurücksetzen“ removes those of both in one Undo Step.
  dialog = await openDialog(plan, ON_WALL_002);
  await press(dialog, "Zurücksetzen");
  expect(await held(backend)).toEqual({});
  await waitFor(() =>
    expect(undoButton()).toHaveAttribute(
      "title",
      "Rückgängig: Darstellung in View zurücksetzen (Strg+Z)",
    ),
  );
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(async () => expect(Object.keys(await held(backend))).toHaveLength(2));
});

test("a hidden wall is found in the Navigator, which opens its dialog and shows it again", async () => {
  const backend = backendWith();
  const plan = await openPlan(backend);
  const navigator = await openNavigator();
  expect(within(navigator).getByRole("region", { name: "View Overrides" })).toHaveTextContent(
    "Erdgeschoss",
  );
  expect(navigator).toHaveTextContent("Keine View Overrides.");

  const dialog = await openDialog(plan, ON_WALL_001);
  choose(dialog, "Sichtbarkeit", "hidden");
  await press(dialog, "OK");
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-002"]));
  await waitFor(() =>
    expect(overrides(navigator)).toEqual(["wall-001 Sichtbarkeit: Ausgeblendet"]),
  );

  fireEvent.click(within(navigator).getByRole("button", { name: /^wall-001 Sichtbarkeit/ }));
  const again = await appearanceDialog();
  expect(within(again).getByRole("combobox", { name: "Sichtbarkeit" })).toHaveValue("hidden");
  await press(again, "Abbrechen");

  fireEvent.click(within(navigator).getByRole("button", { name: "wall-001 zurücksetzen" }));
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );
  expect(overrides(navigator)).toEqual([]);
});

test("the Navigator lists those of the View chosen last, all of them go at once", async () => {
  const project = musterhaus();
  project.viewOverrides = [
    { id: "override-001", viewId: "view-001", entityId: "wall-001", values: [set("pen", 2)] },
    { id: "override-002", viewId: "view-001", entityId: "wall-002", values: [set("pen", 3)] },
    {
      id: "override-003",
      viewId: "view-002",
      entityId: "wall-003",
      values: [set("lineTypeRef", "line-type-002")],
    },
  ];
  const backend = backendWith(project);
  const reset = vi.spyOn(backend, "resetViewOverrides");
  await openPlan(backend);
  const navigator = await openNavigator();
  await waitFor(() =>
    expect(overrides(navigator)).toEqual(["wall-001 Stift: 2", "wall-002 Stift: 3"]),
  );

  const viewList = within(navigator).getByRole("list", { name: "Views" });
  fireEvent.click(within(viewList).getByRole("button", { name: "Obergeschoss" }));
  expect(overrides(navigator)).toEqual([expect.stringMatching(/^wall-003 Linientyp: .+/)]);
  fireEvent.click(within(viewList).getByRole("button", { name: "3D" }));
  expect(overrides(navigator)).toEqual([]);
  expect(navigator).toHaveTextContent("3D hat keine View Overrides.");

  // Another tab is a choice, too.
  fireEvent.doubleClick(within(viewList).getByRole("button", { name: "Obergeschoss" }));
  await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss · main" }));
  await waitFor(() => expect(overrides(navigator)).toHaveLength(2));
  fireEvent.click(within(navigator).getByRole("button", { name: "Alle zurücksetzen" }));
  await waitFor(() => expect(overrides(navigator)).toEqual([]));
  expect(reset).toHaveBeenCalledExactlyOnceWith("view-001", ["override-001", "override-002"]);
  expect(Object.keys(await held(backend))).toEqual(["wall-003"]);
});

test("an orphaned one and one of a component on another Storey stand there with the reason and can be reset", async () => {
  const project = musterhaus();
  project.viewOverrides = [
    { id: "override-001", viewId: "view-001", entityId: "wall-009", values: [set("pen", 2)] },
    { id: "override-002", viewId: "view-001", entityId: "wall-003", values: [set("pen", 2)] },
    { id: "override-003", viewId: "view-001", entityId: null, values: [set("pen", 2)] },
  ];
  const backend = backendWith(project);
  await openPlan(backend);
  const navigator = await openNavigator();

  await waitFor(() =>
    expect(overrides(navigator)).toEqual([
      "wall-009 (fehlt) Stift: 2",
      "wall-003 (anderes Geschoss) Stift: 2",
      "override-003 (ohne Bauteil) Stift: 2",
    ]),
  );
  const orphan = within(navigator).getByRole("button", { name: /^wall-009 \(fehlt\)/ });
  expect(orphan).toHaveAttribute(
    "title",
    "wall-009: Das Bauteil fehlt im Projekt, der View Override wirkt nicht.",
  );
  fireEvent.click(orphan);
  expect(screen.queryByRole("dialog", { name: DIALOG })).toBeNull();

  for (const name of ["wall-009", "wall-003", "override-003"]) {
    fireEvent.click(within(navigator).getByRole("button", { name: `${name} zurücksetzen` }));
    await waitFor(() => expect(overrides(navigator).join()).not.toContain(name));
  }
  expect(await held(backend)).toEqual({});
});

test("what the core refuses stays in the dialog", async () => {
  const backend = backendWith();
  const plan = await openPlan(backend);
  vi.spyOn(backend, "setViewOverride").mockResolvedValue({
    status: "error",
    error: { message: "Die Darstellung wurde nicht geändert." },
  });
  const dialog = await openDialog(plan, ON_WALL_001);
  choose(dialog, "Sichtbarkeit", "hidden");
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    "Die Darstellung wurde nicht geändert.",
  );
  expect(within(dialog).getByRole("combobox", { name: "Sichtbarkeit" })).toHaveValue("hidden");
});

test("a view on another branch is only to look at: the entry and the Navigator say why", async () => {
  const backend = backendWith();
  const setOverride = vi.spyOn(backend, "setViewOverride");
  await openPlan(backend);
  await createBranch("variante");
  await switchToBranch("main");
  await expectCurrentBranch("main");
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: "Grundriss Erdgeschoss · variante" });
  await waitFor(() => expect(viewportContent(view)?.objectIds).toContain("wall-001"));

  const entry = await menuEntry(view, ON_WALL_001);
  expect(entry).toHaveAttribute("aria-disabled", "true");
  expect(entry).toHaveAttribute("title", "Nur lesbar: variante");
  fireEvent.click(entry);
  expect(screen.queryByRole("dialog", { name: DIALOG })).toBeNull();
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });

  const navigator = await openNavigator();
  const section = within(navigator).getByRole("region", { name: "View Overrides" });
  expect(section).toHaveTextContent("Nur lesbar: variante");
  expect(within(section).queryByRole("button", { name: "Alle zurücksetzen" })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
  expect(setOverride).not.toHaveBeenCalled();
});

test("the Navigator falls back on the view on another branch, only to look at, once the Saved View chosen is gone", async () => {
  const project = musterhaus();
  project.savedViews = [mockSavedView("saved-view-001", "Umbau", "view-002", 50)];
  const backend = backendWith(project);
  await openPlan(backend);
  await createBranch("variante");
  await switchToBranch("main");
  await expectCurrentBranch("main");
  await branchMenu("variante", "View auf Branch öffnen");
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss · variante" });
  const navigator = await openNavigator();
  const section = within(navigator).getByRole("region", { name: "View Overrides" });
  const umbau = within(navigator).getByRole("button", { name: /^Umbau 1:50/ });
  fireEvent.click(umbau);
  expect(section).toHaveTextContent("Keine View Overrides.");

  fireEvent.contextMenu(umbau);
  fireEvent.click(await screen.findByRole("menuitem", { name: "Löschen" }));

  await waitFor(() => expect(umbau).not.toBeInTheDocument());
  expect(section).toHaveTextContent("Nur lesbar: variante");
});

test("a project whose Storey has no View yet greys the entry out with the reason", async () => {
  const project = musterhaus();
  project.views = [];
  const plan = await openPlan(backendWith(project));

  const entry = await menuEntry(plan, ON_WALL_001);

  expect(entry).toHaveAttribute("aria-disabled", "true");
  expect(entry).toHaveAttribute("title", "Das Geschoss hat noch keine View im Projekt.");
  await act(async () => fireEvent.click(entry));
  expect(screen.queryByRole("dialog", { name: DIALOG })).toBeNull();
});
