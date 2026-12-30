import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSavedView } from "../src/backend/mock/SavedViews";
import { viewportContent } from "../src/viewport";
import { compareSwitch } from "./compareSupport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, showLeftPanels, showOtherPanels } from "./shellButtons";

// Die Layer-Kombination der Saved View (#599): Ihr Grundriss zeigt das Modell, als wäre sie
// angewendet. Was sie ausblendet, ist dort weder zu sehen noch auszuwählen, auch nicht im
// Vergleich; in die Layer schreibt sie nichts, und die Sperre bleibt die des Projekts.

const FOLDER = "C:\\Projekte\\Musterhaus";
const STRUCTURE = "layer-combination-001";
const EVERYTHING = "layer-combination-002";

/** On the bodies of wall-001 and wall-002, beside their axes, and the middle of the plan. */
const ON_WALL_001: Metres = { x: 2, y: 0.04 };
const ON_WALL_002: Metres = { x: 2, y: 3.04 };

/** Musterhaus with wall-001 on „Tragwerk“, wall-002 on „Möbel“ and two Saved Views. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  project.views = [
    { id: "view-001", viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
  ];
  project.savedViews = [
    mockSavedView("saved-view-001", "Umbau", "view-001", 50),
    mockSavedView("saved-view-002", "Übersicht", "view-001", 50),
  ];
  return project;
}

/** The value `layers` of a combination: „Tragwerk“ shown, „Möbel“ as `visible` says. */
function rows(visible: boolean) {
  return [
    ["layer-001", true],
    ["layer-002", visible],
  ].map(([layer, shown]) => [
    { key: "layerRef", value: layer },
    { key: "visible", value: shown },
    { key: "locked", value: false },
    { key: "wireframe", value: false },
    { key: "intersectionGroup", value: 1 },
  ]);
}

/** Opens Musterhaus with a Model Commit of it and gives the Navigator. */
async function openMusterhaus(): Promise<{ backend: MockBackendClient; navigator: HTMLElement }> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
    attributes: {
      layer: [
        { id: "layer-001", values: { name: "Tragwerk", visible: true } },
        { id: "layer-002", values: { name: "Möbel", visible: true } },
      ],
      layerCombination: [
        { id: STRUCTURE, values: { name: "Rohbau", layers: rows(false) } },
        { id: EVERYTHING, values: { name: "Alles", layers: rows(true) } },
      ],
    },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  await backend.changeObjectParameters(["wall-002"], [{ key: "layerRef", value: "layer-002" }]);
  await backend.modelCommit("Start", "");
  await showLeftPanels();
  return { backend, navigator: await screen.findByRole("region", { name: "Navigator" }) };
}

/** The entry of the Saved View `name` in the Navigator. */
function entry(navigator: HTMLElement, name: string): HTMLElement {
  return within(navigator).getByRole("button", { name: new RegExp(`^${name} 1:`) });
}

/** Opens the Saved View `name` from the Navigator, which selects it too; its plan. */
async function open(navigator: HTMLElement, name: string): Promise<HTMLElement> {
  fireEvent.click(entry(navigator, name));
  fireEvent.doubleClick(entry(navigator, name));
  return screen.findByRole("img", { name });
}

/** Shows the tab whose title starts with `name`; its plan. */
async function show(name: string): Promise<HTMLElement> {
  fireEvent.click(screen.getByRole("tab", { name: new RegExp(`^${name} · main`) }));
  return screen.findByRole("img", { name });
}

/** The choice „Layer-Kombination“ of the settings in the Navigator. */
function field(navigator: HTMLElement): HTMLElement {
  const settings = within(navigator).getByRole("region", { name: "Einstellungen" });
  return within(settings).getByRole("combobox", { name: "Layer-Kombination" });
}

/** Chooses the combination `id` for the Saved View selected; `""` for none. */
async function choose(navigator: HTMLElement, id: string): Promise<void> {
  fireEvent.change(field(navigator), { target: { value: id } });
  await waitFor(() => expect(field(navigator)).toHaveValue(id));
}

/** The components the plan `name` shows. */
function shown(name: string): readonly string[] | undefined {
  return viewportContent(screen.getByRole("img", { name }))?.objectIds;
}

/** The components selected after a click at `at` in `plan`. */
function selectedAt(plan: HTMLElement, at: Metres): readonly string[] | undefined {
  fireEvent.click(plan, clientPoint(plan, at, viewportContent(plan)?.centre));
  return viewportContent(plan)?.highlightedIds;
}

test("the settings of a Saved View offer the Layer Combinations of the project and none, which is the standard", async () => {
  const { navigator } = await openMusterhaus();
  fireEvent.click(entry(navigator, "Umbau"));

  expect(field(navigator)).toHaveDisplayValue("keine (Layer wie im Projekt)");
  expect(
    within(field(navigator))
      .getAllByRole("option")
      .map((option) => option.textContent),
  ).toEqual(["keine (Layer wie im Projekt)", "Rohbau", "Alles"]);

  await choose(navigator, STRUCTURE);

  expect(entry(navigator, "Umbau")).toHaveAccessibleName("Umbau 1:50 ungespeichert");
  await choose(navigator, "");
  expect(entry(navigator, "Umbau")).toHaveAccessibleName("Umbau 1:50");
});

test("what the combination hides is neither shown nor selectable in that Saved View alone, and no Layer changes", async () => {
  const { backend, navigator } = await openMusterhaus();
  await open(navigator, "Übersicht");
  await choose(navigator, EVERYTHING);
  const umbau = await open(navigator, "Umbau");
  expect(selectedAt(umbau, ON_WALL_002)).toEqual(["wall-002"]);

  await choose(navigator, STRUCTURE);

  await waitFor(() => expect(shown("Umbau")).toEqual(["wall-001"]));
  expect(selectedAt(umbau, ON_WALL_002)).toEqual([]);
  expect(selectedAt(umbau, ON_WALL_001)).toEqual(["wall-001"]);
  const overview = await show("Übersicht");
  expect(shown("Übersicht")).toEqual(["wall-001", "wall-002"]);
  expect(selectedAt(overview, ON_WALL_002)).toEqual(["wall-002"]);
  expect(await backend.workingChanges()).toMatchObject({ status: "ok", data: { entries: [] } });
});

test("„Suchen & Auswählen“ finds in a Saved View what that shows", async () => {
  const { navigator } = await openMusterhaus();
  await open(navigator, "Umbau");
  await choose(navigator, STRUCTURE);
  await waitFor(() => expect(shown("Umbau")).toEqual(["wall-001"]));
  await showOtherPanels();
  const panel = screen.getByRole("region", { name: "Suchen & Auswählen" });

  fireEvent.click(within(panel).getByRole("button", { name: "Auswählen" }));

  await waitFor(() => expect(within(panel).getByRole("status")).toHaveTextContent("1 Treffer"));
});

test("the lock is that of the project in every Saved View, whatever its combination says", async () => {
  const { backend, navigator } = await openMusterhaus();
  await open(navigator, "Übersicht");
  const umbau = await open(navigator, "Umbau");
  await backend.changeCadAttributes([
    { action: "change", id: "layer-002", settings: [{ key: "locked", value: true }] },
  ]);

  await choose(navigator, EVERYTHING);

  expect(shown("Umbau")).toEqual(["wall-001", "wall-002"]);
  expect(selectedAt(umbau, ON_WALL_002)).toEqual([]);
  expect(selectedAt(await show("Übersicht"), ON_WALL_002)).toEqual([]);
});

test("a Saved View shows a Layer hidden in the project, and its components can be selected there", async () => {
  const { backend, navigator } = await openMusterhaus();
  const umbau = await open(navigator, "Umbau");
  await backend.changeCadAttributes([
    { action: "change", id: "layer-002", settings: [{ key: "visible", value: false }] },
  ]);

  await choose(navigator, EVERYTHING);

  await waitFor(() => expect(shown("Umbau")).toEqual(["wall-001", "wall-002"]));
  expect(selectedAt(umbau, ON_WALL_002)).toEqual(["wall-002"]);
  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss · main" }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(shown("Grundriss Erdgeschoss")).toEqual(["wall-001"]);
});

test("„Speichern“ keeps the combination: closed and opened again, the Saved View has it", async () => {
  const { backend, navigator } = await openMusterhaus();
  await open(navigator, "Umbau");
  await choose(navigator, STRUCTURE);
  const settings = within(navigator).getByRole("region", { name: "Einstellungen" });

  fireEvent.click(within(settings).getByRole("button", { name: "Saved View speichern" }));

  await waitFor(() => expect(entry(navigator, "Umbau")).toHaveAccessibleName("Umbau 1:50"));
  const saved = await backend.projectState();
  expect(saved.status === "ok" && saved.data.savedViews?.[0].saved.combinations).toEqual([
    { kind: "layerCombination", id: STRUCTURE },
  ]);
  fireEvent.click(screen.getByRole("button", { name: "Umbau · main schließen" }));
  await waitFor(() => expect(screen.queryByRole("tab", { name: /^Umbau/ })).toBeNull());

  await open(navigator, "Umbau");

  expect(field(navigator)).toHaveDisplayValue("Rohbau");
  expect(shown("Umbau")).toEqual(["wall-001"]);
});

test("a changed combination changes every Saved View that names it", async () => {
  const { backend, navigator } = await openMusterhaus();
  for (const name of ["Übersicht", "Umbau"]) {
    await open(navigator, name);
    await choose(navigator, EVERYTHING);
    expect(shown(name)).toEqual(["wall-001", "wall-002"]);
  }

  await backend.changeCadAttributes([
    { action: "change", id: EVERYTHING, settings: [{ key: "layers", value: rows(false) }] },
  ]);
  // Any answer brings the state to the App.
  const settings = within(navigator).getByRole("region", { name: "Einstellungen" });
  fireEvent.change(within(settings).getByRole("combobox", { name: "Maßstab" }), {
    target: { value: "20" },
  });

  await waitFor(() => expect(shown("Umbau")).toEqual(["wall-001"]));
  await show("Übersicht");
  expect(shown("Übersicht")).toEqual(["wall-001"]);
});

test("the comparison in a Saved View leaves out what the view hides", async () => {
  const { backend, navigator } = await openMusterhaus();
  await backend.deleteObjects(["wall-001", "wall-002"]);
  const marks = (plan: HTMLElement) =>
    viewportContent(plan)?.comparison?.marks.map(({ entityId }) => entityId);
  const overview = await open(navigator, "Übersicht");
  fireEvent.click(compareSwitch(overview));
  await waitFor(() => expect(marks(overview)).toEqual(["wall-001", "wall-002"]));

  const umbau = await open(navigator, "Umbau");
  await choose(navigator, STRUCTURE);
  fireEvent.click(compareSwitch(umbau));

  await waitFor(() => expect(marks(umbau)).toEqual(["wall-001"]));
  expect(viewportContent(umbau)?.comparison?.fromBase).toEqual(["wall-001"]);
});

test("a branch laid over a Saved View leaves out what the view hides", async () => {
  const { backend, navigator } = await openMusterhaus();
  await backend.createBranch("variante", null);
  await backend.switchBranch("main");
  const umbau = await open(navigator, "Umbau");
  await choose(navigator, STRUCTURE);
  const group = await screen.findByRole("group", { name: "Überlagern" });

  fireEvent.click(await within(group).findByRole("checkbox", { name: "variante" }));

  await waitFor(() =>
    expect(viewportContent(umbau)?.overlays.map(({ entityIds }) => entityIds)).toEqual([
      ["wall-001"],
    ]),
  );
});
