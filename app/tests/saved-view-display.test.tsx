import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { AiOpenSet, ProjectState } from "../src/backend/BackendClient";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  type MockAttributeEntry,
} from "../src/backend/MockBackendClient";
import { MOCK_NEW_PROJECT_PEN_SETS } from "../src/backend/mock/Attributes";
import { mockSavedView } from "../src/backend/mock/SavedViews";
import { modelViewportContent, viewportContent } from "../src/viewport";
import { clientPoint } from "./planSupport";
import { findToolButton, showLeftPanels } from "./shellButtons";

// Umbau-Filter, Modellansichtsoptionen, Override-Regeln und Stil der Saved View (#593): Sie stehen
// unter dem Navigator und am Grundriss. Jede View hat ihre eigenen; was man an einer Saved View
// umstellt, ist ungespeichert, „Zurücksetzen“ nimmt alles zurück.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

const WALLS: MockAttributeEntry = {
  id: "criteria-001",
  values: {
    name: "Wände",
    criteria: [
      [
        { key: "field", value: "type" },
        { key: "operator", value: "is" },
        { key: "value", value: "wall" },
      ],
    ],
  },
};

const rule = (id: string, name: string, color: string): MockAttributeEntry => ({
  id,
  values: { name, criteriaSetRef: WALLS.id, color },
});

/** Musterhaus with wall-001 (new) and wall-002 (demolish) and two Saved Views of its floor plan. */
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

/** Opens Musterhaus, wall-002 marked as demolition, and gives the Navigator. */
async function openMusterhaus(
  openSet?: AiOpenSet,
): Promise<{ backend: MockBackendClient; navigator: HTMLElement }> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
    ai: { replies: [{ lines: [{ kind: "ai", text: "Vorschlag fertig." }], openSet }] },
    attributes: {
      penSet: MOCK_NEW_PROJECT_PEN_SETS,
      criteriaSet: [WALLS],
      overrideRule: [
        rule("override-rule-001", "Rot", "#ff0000"),
        rule("override-rule-002", "Blau", "#0000ff"),
      ],
    },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  await showLeftPanels();
  await backend.changeObjectParameters(
    ["wall-002"],
    [{ key: "renovationStatus", value: "demolish" }],
  );
  return { backend, navigator: await screen.findByRole("region", { name: "Navigator" }) };
}

/** The entry of the Saved View `name` in the Navigator. */
function entry(navigator: HTMLElement, name: string): HTMLElement {
  return within(navigator).getByRole("button", { name: new RegExp(`^${name} 1:`) });
}

/** Opens the Saved View `name` from the Navigator, which selects it too. */
async function open(navigator: HTMLElement, name: string): Promise<HTMLElement> {
  fireEvent.click(entry(navigator, name));
  fireEvent.doubleClick(entry(navigator, name));
  return screen.findByRole("img", { name });
}

/** Shows the tab whose title starts with `title` and gives its drawing. */
async function show(title: string): Promise<HTMLElement> {
  fireEvent.click(screen.getByRole("tab", { name: new RegExp(`^${title}`) }));
  return screen.findByRole("img", { name: title });
}

function settingsOf(navigator: HTMLElement): HTMLElement {
  return within(navigator).getByRole("region", { name: "Einstellungen" });
}

/** The field `name` of the settings in the Navigator. */
function field(navigator: HTMLElement, name: string): HTMLElement {
  return within(settingsOf(navigator)).getByRole("combobox", { name });
}

/** The choice `name` at the view shown. */
function choiceAtPlan(name: string): HTMLElement {
  return within(screen.getByRole("main")).getByRole("combobox", { name });
}

function choose(choice: HTMLElement, value: string): void {
  fireEvent.change(choice, { target: { value } });
}

/** The components the drawing `name` shows, a floor plan or 3D. */
function shown(name: string): readonly string[] | undefined {
  const drawing = screen.getByRole("img", { name });
  return (viewportContent(drawing) ?? modelViewportContent(drawing))?.objectIds;
}

/** The colours of the lines of the wall `entityId` in the plan `name`, each once. */
function colours(name: string, entityId = "wall-001"): string[] {
  const lines = viewportContent(screen.getByRole("img", { name }))?.plan?.lines ?? [];
  return [...new Set(lines.filter((line) => line.entityId === entityId).map(({ color }) => color))];
}

/** The rules of the settings from top to bottom, those that draw with a tick. */
function listed(navigator: HTMLElement): string[] {
  return within(settingsOf(navigator))
    .getAllByRole<HTMLInputElement>("checkbox")
    .map((box) => `${box.checked ? "✓ " : ""}${box.closest("label")?.textContent ?? ""}`);
}

test("the Navigator sets every setting of the Saved View, „Zurücksetzen“ takes them back, „Speichern“ keeps them", async () => {
  const { backend, navigator } = await openMusterhaus();
  await open(navigator, "Umbau");
  expect(field(navigator, "Umbau-Filter")).toHaveDisplayValue("Alle");
  expect(field(navigator, "Modellansichtsoptionen")).toHaveDisplayValue("Detailliert");
  expect(field(navigator, "Stil")).toHaveDisplayValue("Flächen und Schraffuren");
  expect(listed(navigator)).toEqual(["Rot", "Blau"]);

  const setAll = async () => {
    choose(field(navigator, "Umbau-Filter"), "renovation-filter-002");
    await waitFor(() => expect(shown("Umbau")).toEqual(["wall-001"]));
    choose(field(navigator, "Modellansichtsoptionen"), "model-view-options-002");
    await waitFor(() =>
      expect(field(navigator, "Modellansichtsoptionen")).toHaveDisplayValue("Übersicht"),
    );
    choose(field(navigator, "Stil"), "wireframe");
    await waitFor(() => expect(field(navigator, "Stil")).toHaveDisplayValue("Nur Linien"));
    // Two clicks one after the other: the second does not lose the first.
    fireEvent.click(within(settingsOf(navigator)).getByRole("checkbox", { name: "Rot" }));
    fireEvent.click(within(settingsOf(navigator)).getByRole("checkbox", { name: "Blau" }));
    await waitFor(() => expect(colours("Umbau")).toEqual(["#0000ff"]));
    fireEvent.click(within(settingsOf(navigator)).getByRole("button", { name: "Rot nach unten" }));
    await waitFor(() => expect(colours("Umbau")).toEqual(["#ff0000"]));
    expect(listed(navigator)).toEqual(["✓ Blau", "✓ Rot"]);
    expect(entry(navigator, "Umbau")).toHaveAccessibleName("Umbau 1:50 ungespeichert");
  };
  await setAll();
  // The choices at the plan show the same.
  expect(choiceAtPlan("Umbau-Filter")).toHaveDisplayValue("Neu und Bestand");
  expect(choiceAtPlan("Darstellungsstil")).toHaveDisplayValue("Nur Linien");
  expect(
    within(screen.getByRole("main")).getByRole("button", { name: "Override-Regeln (2)" }),
  ).toBeInTheDocument();

  fireEvent.click(within(settingsOf(navigator)).getByRole("button", { name: /zurücksetzen/i }));
  await waitFor(() => expect(entry(navigator, "Umbau")).toHaveAccessibleName("Umbau 1:50"));
  expect(field(navigator, "Umbau-Filter")).toHaveDisplayValue("Alle");
  expect(field(navigator, "Modellansichtsoptionen")).toHaveDisplayValue("Detailliert");
  expect(field(navigator, "Stil")).toHaveDisplayValue("Flächen und Schraffuren");
  expect(listed(navigator)).toEqual(["Rot", "Blau"]);
  expect(shown("Umbau")).toEqual(["wall-001", "wall-002"]);

  await setAll();
  fireEvent.click(
    within(settingsOf(navigator)).getByRole("button", { name: "Saved View speichern" }),
  );
  await waitFor(() => expect(entry(navigator, "Umbau")).toHaveAccessibleName("Umbau 1:50"));
  const saved = await backend.projectState();
  expect(saved.status === "ok" && saved.data.savedViews?.[0].saved).toEqual({
    scale: 50,
    combinations: [
      { kind: "renovationFilter", id: "renovation-filter-002" },
      { kind: "modelViewOptions", id: "model-view-options-002" },
    ],
    overrideRules: ["override-rule-002", "override-rule-001"],
    displayStyle: "wireframe",
  });
});

test("two open Saved Views, the floor plan and 3D each keep their own Umbau-Filter, and searches follow the view", async () => {
  const { backend, navigator } = await openMusterhaus();
  const search = vi.spyOn(backend, "selectByCriteria");
  await open(navigator, "Übersicht");
  await open(navigator, "Umbau");
  choose(choiceAtPlan("Umbau-Filter"), "renovation-filter-002");
  await waitFor(() => expect(shown("Umbau")).toEqual(["wall-001"]));

  await show("Übersicht");
  choose(choiceAtPlan("Umbau-Filter"), "renovation-filter-003");
  await waitFor(() => expect(shown("Übersicht")).toEqual(["wall-002"]));
  await show("Umbau");
  expect(shown("Umbau")).toEqual(["wall-001"]);
  await show("Grundriss Erdgeschoss");
  expect(shown("Grundriss Erdgeschoss")).toEqual(["wall-001", "wall-002"]);
  expect(choiceAtPlan("Umbau-Filter")).toHaveDisplayValue("Alle");
  await show("3D");
  expect(shown("3D")).toEqual(["wall-001", "wall-002"]);
  expect(choiceAtPlan("Umbau-Filter")).toHaveDisplayValue("Alle");

  const hits = async (storey: string | null, savedView: string | null) => {
    const found = await backend.selectByCriteria([], storey, savedView);
    return found.status === "ok" ? found.data : found.error.message;
  };
  expect(await hits("storey-ground", "saved-view-001")).toEqual(["wall-001"]);
  expect(await hits("storey-ground", "saved-view-002")).toEqual(["wall-002"]);
  expect(await hits("storey-ground", null)).toEqual(["wall-001", "wall-002"]);
  expect(await hits(null, null)).toEqual(["wall-001", "wall-002"]);
  expect(search).toHaveBeenCalled();
});

test("the choices at the floor plan of a Storey hold for the session, and „Saved View anlegen…“ keeps them all", async () => {
  const { backend, navigator } = await openMusterhaus();
  const name = "Grundriss Erdgeschoss";
  choose(choiceAtPlan("Umbau-Filter"), "renovation-filter-002");
  await waitFor(() => expect(shown(name)).toEqual(["wall-001"]));
  choose(choiceAtPlan("Darstellungsstil"), "wireframe");
  await waitFor(() =>
    expect(choiceAtPlan("Darstellungsstil")).toHaveDisplayValue("Nur Linien"),
  );
  fireEvent.click(
    within(screen.getByRole("main")).getByRole("button", { name: /^Override-Regeln/ }),
  );
  const popup = screen.getByRole("dialog", { name: "Override-Regeln" });
  fireEvent.click(within(popup).getByRole("checkbox", { name: "Blau" }));
  await waitFor(() => expect(colours(name)).toEqual(["#0000ff"]));
  expect(entry(navigator, "Umbau")).toHaveAccessibleName("Umbau 1:50");

  const created = vi.spyOn(backend, "createSavedView");
  fireEvent.click(within(navigator).getByRole("button", { name: "Saved View anlegen…" }));
  const dialog = await screen.findByRole("dialog", { name: "Saved View anlegen" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());

  expect(created.mock.calls[0][0]).toMatchObject({
    viewId: "view-001",
    combinations: [{ kind: "renovationFilter", id: "renovation-filter-002" }],
    overrideRules: ["override-rule-002"],
    displayStyle: "wireframe",
  });
  expect(field(navigator, "Umbau-Filter")).toHaveDisplayValue("Neu und Bestand");
  expect(listed(navigator)).toEqual(["✓ Blau", "Rot"]);
});

test("a rule the project no longer has draws nothing, stands in no list and is gone with the next change", async () => {
  const { backend, navigator } = await openMusterhaus();
  await open(navigator, "Umbau");
  fireEvent.click(within(settingsOf(navigator)).getByRole("checkbox", { name: "Rot" }));
  await waitFor(() => expect(colours("Umbau")).toEqual(["#ff0000"]));
  await backend.saveSavedView("saved-view-001");
  const deleted = await backend.changeCadAttributes([
    { action: "delete", id: "override-rule-001" },
  ]);
  expect(deleted.status === "ok" && deleted.data.state.diagnostics).toContainEqual(
    expect.objectContaining({
      code: "combinationMissing",
      message:
        "Saved View saved-view-001 references missing Override Rule override-rule-001; " +
        "it is drawn without it",
    }),
  );
  // Any answer brings the state to the App.
  choose(field(navigator, "Maßstab"), "20");
  await waitFor(() => expect(listed(navigator)).toEqual(["Blau"]));

  fireEvent.click(within(settingsOf(navigator)).getByRole("checkbox", { name: "Blau" }));

  await waitFor(() => expect(colours("Umbau")).toEqual(["#0000ff"]));
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.savedViews?.[0].shown.overrideRules).toEqual([
    "override-rule-002",
  ]);
});

test("the preview of the AI in a Saved View is the one of that view", async () => {
  // The core shows of the set in „Umbau“ what that shows, here only wall-003.
  const preview = (...ids: string[]) => {
    const walls = ids.map((entityId, index) => ({
      entityId,
      start: { x: 0, y: 6 + index },
      end: { x: 4, y: 6 + index },
    }));
    const scene = mockStoreyScene("storey-ground", walls);
    scene.walls = scene.walls.map((wall) => ({ ...wall, proposed: "created" }));
    scene.meshes = scene.meshes.map((mesh) => ({ ...mesh, proposed: "created" }));
    return scene;
  };
  const { navigator } = await openMusterhaus({
    order: "Zwei Wände",
    entries: ["wall-003", "wall-004"].map((entityId, index) => ({
      number: index + 1,
      title: "Wand anlegen",
      status: "open",
      acceptable: true,
      dependsOn: [],
      changes: [{ entityId, label: `Wand ${entityId}`, operation: "created" }],
      warnings: [],
    })),
    preview: {
      scenes: [preview("wall-003", "wall-004")],
      viewScenes: [{ viewId: "saved-view-001", scene: preview("wall-003") }],
      allStoreysScene: { meshes: [], surfaces: [] },
    },
  });
  const chat = screen.getByRole("region", { name: "KI" });
  const input = within(chat).getByRole("textbox", { name: "Nachricht an die KI" });
  fireEvent.change(input, { target: { value: "Zwei Wände" } });
  fireEvent.keyDown(input, { key: "Enter" });
  await within(chat).findByText("Vorschlag fertig.");
  const proposed = (name: string) =>
    viewportContent(screen.getByRole("img", { name }))?.proposed?.map(({ entityId }) => entityId);
  await waitFor(() =>
    expect(proposed("Grundriss Erdgeschoss")).toEqual(["wall-003", "wall-004"]),
  );

  await open(navigator, "Umbau");

  await waitFor(() => expect(proposed("Umbau")).toEqual(["wall-003"]));
});

test("a wall drawn in a Saved View names it to the backend, one drawn in the floor plan names none", async () => {
  const { backend, navigator } = await openMusterhaus();
  const createWall = vi.spyOn(backend, "createWall");
  const draw = async (plan: HTMLElement, y: number) => {
    const tool = await findToolButton("Wand");
    if (tool.getAttribute("aria-pressed") !== "true") {
      fireEvent.click(tool);
    }
    const centre = { x: 2, y: 1.5 };
    fireEvent.click(plan, clientPoint(plan, { x: 1, y }, centre));
    fireEvent.click(plan, clientPoint(plan, { x: 3, y }, centre));
  };

  await draw(screen.getByRole("img", { name: "Grundriss Erdgeschoss" }), 1);
  await waitFor(() => expect(createWall).toHaveBeenCalledTimes(1));
  await draw(await open(navigator, "Umbau"), 2);
  await waitFor(() => expect(createWall).toHaveBeenCalledTimes(2));

  expect(createWall.mock.calls.map(([, savedView]) => savedView)).toEqual([
    undefined,
    "saved-view-001",
  ]);
});

test("a new wall on a Layer that only the Saved View hides says so", async () => {
  const { backend, navigator } = await openMusterhaus();
  const layers = await backend.cadAttributes();
  const layer =
    layers.status === "ok"
      ? layers.data.find(({ kind }) => kind === "layer")?.entries[0]
      : undefined;
  await backend.changeCadAttributes([
    {
      action: "create",
      kind: "layerCombination",
      settings: [
        { key: "name", value: "Leer" },
        {
          key: "layers",
          value: [
            [
              { key: "layerRef", value: layer?.id ?? "" },
              { key: "visible", value: false },
              { key: "locked", value: false },
              { key: "wireframe", value: false },
              { key: "intersectionGroup", value: 1 },
            ],
          ],
        },
      ],
    },
  ]);
  await open(navigator, "Umbau");
  await backend.changeSavedView("saved-view-001", [
    { setting: "combination", kind: "layerCombination", id: "layer-combination-001" },
  ]);
  const wall = {
    baseStorey: "storey-ground",
    start: [0, 6] as [number, number],
    end: [4, 6] as [number, number],
    parameters: [{ key: "layerRef", value: layer?.id ?? "" }],
    connections: { start: [], end: [] },
  };

  const inPlan = await backend.createWall(wall);
  const inView = await backend.createWall({ ...wall, start: [0, 9], end: [4, 9] }, "saved-view-001");
  const unknown = await backend.createWall(wall, "saved-view-009");

  expect(inPlan.status === "ok" && (inPlan.data.notice ?? null)).toBeNull();
  expect(inView.status === "ok" && inView.data.notice).toMatch(
    /^Die neue Wand liegt auf dem ausgeblendeten Layer „.+“ und ist nicht zu sehen\.$/,
  );
  expect(unknown).toMatchObject({ status: "error" });
});
