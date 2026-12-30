import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ParameterSetting, ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { MOCK_NEW_PROJECT_PEN_SETS } from "../src/backend/mock/Attributes";
import { mockSavedView } from "../src/backend/mock/SavedViews";
import { viewportContent } from "../src/viewport";
import { chooseFromMenu, findToolButton, showLeftPanels } from "./shellButtons";

// Das Stiftset der Saved View (#583): Unter dem Navigator stehen die Einstellungen der gewählten
// Saved View. Jede offene hat ihre eigene Szene, also ihr eigenes Stiftset; was man umstellt, ist
// ungespeichert wie der Maßstab (#581).

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The colour of pen 1 of the Pen Sets „Standard“ and „Entwurf“. */
const BLACK = "#000000";
const BLUE = "#1d4ed8";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with the four supplied Pen Sets and two Saved Views of its floor plan, 1:50. */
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
    mockSavedView("saved-view-002", "Übersicht", "view-001", 50),
  ];
  return project;
}

/** Opens Musterhaus and gives the Navigator. */
async function openMusterhaus(): Promise<{ backend: MockBackendClient; navigator: HTMLElement }> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
    attributes: { penSet: MOCK_NEW_PROJECT_PEN_SETS },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  await showLeftPanels();
  return { backend, navigator: await screen.findByRole("region", { name: "Navigator" }) };
}

/** The entry of the Saved View `name` in the Navigator. */
function entry(navigator: HTMLElement, name: string): HTMLElement {
  return within(navigator).getByRole("button", { name: new RegExp(`^${name} 1:`) });
}

/** Opens the Saved View `name` from the Navigator, which selects it too. */
async function open(navigator: HTMLElement, name: string): Promise<void> {
  fireEvent.click(entry(navigator, name));
  fireEvent.doubleClick(entry(navigator, name));
  await screen.findByRole("img", { name });
}

/** Shows the tab whose title starts with `name`. */
async function show(name: string): Promise<void> {
  fireEvent.click(screen.getByRole("tab", { name: new RegExp(`^${name} · main`) }));
  await screen.findByRole("img", { name });
}

/** The field `name` of the settings in the Navigator. */
function field(navigator: HTMLElement, name: "Maßstab" | "Stiftset"): HTMLElement {
  const settings = within(navigator).getByRole("region", { name: "Einstellungen" });
  return within(settings).getByRole("combobox", { name });
}

/** The choice „Stiftset“ at the plan shown. */
function choiceAtPlan(): HTMLElement {
  return within(screen.getByRole("main")).getByRole("combobox", { name: "Stiftset" });
}

/** The colours the lines of the plan `name` are drawn in, each once. */
function colours(name: string): string[] {
  const plan = viewportContent(screen.getByRole("img", { name }))?.plan;
  return [...new Set((plan?.lines ?? []).map(({ color }) => color))];
}

test("the settings of the selected Saved View stand below the Navigator, also of one that is not open, and none for a View", async () => {
  const { navigator } = await openMusterhaus();
  expect(within(navigator).queryByRole("region", { name: "Einstellungen" })).toBeNull();

  fireEvent.click(entry(navigator, "Umbau"));

  expect(field(navigator, "Maßstab")).toHaveDisplayValue("1:50");
  expect(field(navigator, "Stiftset")).toHaveDisplayValue("Standard");
  expect(
    within(field(navigator, "Stiftset"))
      .getAllByRole("option")
      .map((option) => option.textContent),
  ).toEqual(["Standard", "Graustufen", "Entwurf", "Umbau"]);

  fireEvent.change(field(navigator, "Stiftset"), { target: { value: "pen-set-003" } });

  await waitFor(() => expect(field(navigator, "Stiftset")).toHaveDisplayValue("Entwurf"));
  expect(entry(navigator, "Umbau")).toHaveAccessibleName("Umbau 1:50 ungespeichert");
  fireEvent.click(within(navigator).getByRole("button", { name: "Erdgeschoss" }));
  expect(within(navigator).queryByRole("region", { name: "Einstellungen" })).toBeNull();
});

test("two open Saved Views of the same Storey and its floor plan are drawn with their own Pen Sets, and nothing is written", async () => {
  const { backend, navigator } = await openMusterhaus();
  await backend.modelCommit("Start", "");
  await open(navigator, "Übersicht");
  await open(navigator, "Umbau");

  fireEvent.change(field(navigator, "Stiftset"), { target: { value: "pen-set-003" } });

  await waitFor(() => expect(colours("Umbau")).toEqual([BLUE]));
  expect(choiceAtPlan()).toHaveDisplayValue("Entwurf");
  expect(screen.getByRole("tab", { name: "Umbau · main ungespeichert" })).toBeInTheDocument();
  await show("Übersicht");
  expect(colours("Übersicht")).toEqual([BLACK]);
  expect(choiceAtPlan()).toHaveDisplayValue("Standard");
  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss · main" }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(colours("Grundriss Erdgeschoss")).toEqual([BLACK]);
  expect(await backend.workingChanges()).toMatchObject({ status: "ok", data: { entries: [] } });
});

test("the choice at the plan of a Saved View sets the same, and its standard again leaves nothing unsaved", async () => {
  const { navigator } = await openMusterhaus();
  await open(navigator, "Umbau");

  fireEvent.change(choiceAtPlan(), { target: { value: "pen-set-003" } });

  await waitFor(() => expect(field(navigator, "Stiftset")).toHaveDisplayValue("Entwurf"));
  fireEvent.change(choiceAtPlan(), { target: { value: "pen-set-001" } });
  await waitFor(() => expect(colours("Umbau")).toEqual([BLACK]));
  expect(entry(navigator, "Umbau")).toHaveAccessibleName("Umbau 1:50");
});

test("„Speichern“ keeps the Pen Set together with the scale: closed and opened again, the Saved View has both", async () => {
  const { backend, navigator } = await openMusterhaus();
  await open(navigator, "Umbau");
  fireEvent.change(field(navigator, "Stiftset"), { target: { value: "pen-set-003" } });
  await waitFor(() => expect(field(navigator, "Stiftset")).toHaveDisplayValue("Entwurf"));
  fireEvent.change(field(navigator, "Maßstab"), { target: { value: "20" } });
  await waitFor(() => expect(field(navigator, "Maßstab")).toHaveDisplayValue("1:20"));
  const settings = within(navigator).getByRole("region", { name: "Einstellungen" });

  fireEvent.click(within(settings).getByRole("button", { name: "Saved View speichern" }));

  await waitFor(() => expect(entry(navigator, "Umbau")).toHaveAccessibleName("Umbau 1:20"));
  const saved = await backend.projectState();
  expect(saved.status === "ok" && saved.data.savedViews?.[0]).toEqual(
    mockSavedView("saved-view-001", "Umbau", "view-001", 20, [
      { kind: "penSet", id: "pen-set-003" },
    ]),
  );
  fireEvent.click(screen.getByRole("button", { name: "Umbau · main schließen" }));
  await waitFor(() => expect(screen.queryByRole("tab", { name: /^Umbau/ })).toBeNull());

  await open(navigator, "Umbau");

  expect(colours("Umbau")).toEqual([BLUE]);
});

test("closing the tab drops its scene and an unsaved Pen Set", async () => {
  const { backend, navigator } = await openMusterhaus();
  const openViews = async () => {
    const state = await backend.projectState();
    return state.status === "ok" ? state.data.viewScenes?.map(({ viewId }) => viewId) : null;
  };
  expect(await openViews()).toEqual([]);
  await open(navigator, "Umbau");
  expect(await openViews()).toEqual(["saved-view-001"]);
  fireEvent.change(choiceAtPlan(), { target: { value: "pen-set-003" } });
  await waitFor(() => expect(colours("Umbau")).toEqual([BLUE]));

  fireEvent.click(
    screen.getByRole("button", { name: /^Umbau · main.* schließen/ }),
  );

  await waitFor(() => expect(entry(navigator, "Umbau")).toHaveAccessibleName("Umbau 1:50"));
  expect(await openViews()).toEqual([]);
  await open(navigator, "Umbau");
  expect(colours("Umbau")).toEqual([BLACK]);
});

test("a changed Pen Set changes every Saved View that refers to it", async () => {
  const { backend, navigator } = await openMusterhaus();
  for (const name of ["Übersicht", "Umbau"]) {
    await open(navigator, name);
    fireEvent.change(choiceAtPlan(), { target: { value: "pen-set-003" } });
    await waitFor(() => expect(colours(name)).toEqual([BLUE]));
  }
  const lists = await backend.cadAttributes();
  const pens =
    lists.status === "ok"
      ? lists.data
          .find(({ kind }) => kind === "penSet")
          ?.entries.find(({ id }) => id === "pen-set-003")
          ?.values.find(({ key }) => key === "pens")?.value
      : null;
  const red = (pens as ParameterSetting[][]).map((pen, index) =>
    index === 0
      ? pen.map((cell) => (cell.key === "color" ? { ...cell, value: "#ff0000" } : cell))
      : pen,
  );

  await backend.changeCadAttributes([
    { action: "change", id: "pen-set-003", settings: [{ key: "pens", value: red }] },
  ]);
  // Any answer brings the state to the App.
  fireEvent.change(field(navigator, "Maßstab"), { target: { value: "20" } });

  await waitFor(() => expect(colours("Umbau")).toEqual(["#ff0000"]));
  await show("Übersicht");
  expect(colours("Übersicht")).toEqual(["#ff0000"]);
});

test("„Saved View anlegen…“ keeps the Pen Set of the plan shown", async () => {
  const { backend, navigator } = await openMusterhaus();
  fireEvent.change(choiceAtPlan(), { target: { value: "pen-set-002" } });
  await waitFor(() => expect(choiceAtPlan()).toHaveDisplayValue("Graustufen"));
  const created = vi.spyOn(backend, "createSavedView");
  fireEvent.click(within(navigator).getByRole("button", { name: "Saved View anlegen…" }));
  const dialog = await screen.findByRole("dialog", { name: "Saved View anlegen" });

  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));

  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  expect(created.mock.calls[0][0].combinations).toEqual([{ kind: "penSet", id: "pen-set-002" }]);
  expect(field(navigator, "Stiftset")).toHaveDisplayValue("Graustufen");
});

test("a Pen Set that Saved Views name counts as used and cannot be deleted in the editor", async () => {
  const { backend, navigator } = await openMusterhaus();
  for (const name of ["Übersicht", "Umbau"]) {
    await open(navigator, name);
    fireEvent.change(choiceAtPlan(), { target: { value: "pen-set-003" } });
    await waitFor(() => expect(colours(name)).toEqual([BLUE]));
  }
  await backend.saveSavedView("saved-view-001");
  await backend.saveSavedView("saved-view-002");
  // Any answer brings the new counts to the App.
  fireEvent.change(field(navigator, "Maßstab"), { target: { value: "20" } });

  await chooseFromMenu("Attribute", "Stifte");
  const editor = await screen.findByRole("dialog", { name: "Stifte" });

  const used = await within(editor).findByRole("option", { name: /^Entwurf/ });
  await waitFor(() => expect(used).toHaveTextContent("Entwurf2"));
  fireEvent.click(used);
  const remove = within(editor).getByRole("button", { name: "Löschen" });
  expect(remove).toBeDisabled();
  expect(remove).toHaveAttribute(
    "title",
    "Wird von 2 Bauteilen, Attributen oder Saved Views verwendet",
  );
  fireEvent.click(within(editor).getByRole("option", { name: /^Graustufen/ }));
  expect(remove).toBeEnabled();
});

test("Umbau-Filter and Override-Regeln of the session act in an open Saved View too", async () => {
  const { backend, navigator } = await openMusterhaus();
  await open(navigator, "Umbau");
  await backend.changeCadAttributes([
    {
      action: "create",
      kind: "criteriaSet",
      settings: [
        { key: "name", value: "Wände" },
        {
          key: "criteria",
          value: [
            [
              { key: "field", value: "type" },
              { key: "operator", value: "is" },
              { key: "value", value: "wall" },
            ],
          ],
        },
      ],
    },
    {
      action: "create",
      kind: "overrideRule",
      settings: [
        { key: "name", value: "Wände grau" },
        { key: "criteriaSetRef", value: "criteria-001" },
        { key: "fill", value: "#999999" },
      ],
    },
  ]);

  const ruled = await backend.chooseOverrideRules(["override-rule-001"]);
  const filtered = await backend.chooseRenovationFilter("renovation-filter-003");

  const sceneOf = (answer: typeof ruled) =>
    answer.status === "ok" ? answer.data.viewScenes?.[0].scene : undefined;
  expect(sceneOf(ruled)?.appearances).toEqual([
    expect.objectContaining({ entityId: "wall-001", fill: "#999999" }),
  ]);
  expect(sceneOf(filtered)?.walls).toEqual([]);
});

test("a Pen Set the project no longer has leaves the standard and a warning", async () => {
  const { backend, navigator } = await openMusterhaus();
  await open(navigator, "Umbau");
  fireEvent.change(choiceAtPlan(), { target: { value: "pen-set-003" } });
  await waitFor(() => expect(colours("Umbau")).toEqual([BLUE]));
  await backend.saveSavedView("saved-view-001");

  const deleted = await backend.changeCadAttributes([{ action: "delete", id: "pen-set-003" }]);

  const state = deleted.status === "ok" ? deleted.data.state : null;
  expect(state?.viewScenes?.[0].scene.penSetId).toBe("pen-set-001");
  expect(state?.diagnostics).toContainEqual(
    expect.objectContaining({
      severity: "warning",
      code: "combinationMissing",
      message:
        "Saved View saved-view-001 references missing Pen Set pen-set-003; the standard counts",
    }),
  );
});
