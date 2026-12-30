import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  type MockAttributeEntry,
} from "../src/backend/MockBackendClient";
import { MOCK_NEW_PROJECT_PEN_SETS } from "../src/backend/mock/Attributes";
import { mockSavedView } from "../src/backend/mock/SavedViews";
import { modelViewportContent, viewportContent } from "../src/viewport";
import { choiceAtPlan, openViewDisplay } from "./planSupport";
import { findToolButton, showLeftPanels } from "./shellButtons";

// „Eigene Einstellungen“ einer Saved View (#594): Statt auf eine Kombination zu verweisen, hat sie
// eigene Werte, die nur für sie gelten. Der Dialog bearbeitet sie, „Als Kombination speichern…“
// macht einen Eintrag des Projekts daraus.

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
async function openMusterhaus(): Promise<{
  backend: MockBackendClient;
  navigator: HTMLElement;
}> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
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

/** The button of the settings in the Navigator with exactly the name `name`. */
function button(navigator: HTMLElement, name: string): HTMLElement {
  return within(settingsOf(navigator)).getByRole("button", { name });
}

/** Clicks the button `name` of the settings and gives the dialog `title` it opens. */
async function openDialog(
  navigator: HTMLElement,
  name: string,
  title: string,
): Promise<HTMLElement> {
  fireEvent.click(button(navigator, name));
  return screen.findByRole("dialog", { name: title });
}

test("an own Umbau-Filter starts with the one chosen, is edited for its Saved View only and becomes an entry", async () => {
  const { backend, navigator } = await openMusterhaus();
  await open(navigator, "Übersicht");
  await open(navigator, "Umbau");
  choose(field(navigator, "Umbau-Filter"), "renovation-filter-002");
  await waitFor(() => expect(shown("Umbau")).toEqual(["wall-001"]));

  fireEvent.click(button(navigator, "Umbau-Filter: Eigene Einstellungen"));
  await waitFor(() =>
    expect(field(navigator, "Umbau-Filter")).toHaveDisplayValue("Eigene Einstellungen"),
  );
  expect(choiceAtPlan("Umbau-Filter")).toHaveDisplayValue("Eigene Einstellungen");
  expect(entry(navigator, "Umbau")).toHaveAccessibleName("Umbau 1:50");
  expect(shown("Umbau")).toEqual(["wall-001"]);

  const edit = "Umbau-Filter: Eigene Einstellungen bearbeiten…";
  const dialog = await openDialog(navigator, edit, "Eigene Einstellungen");
  const visible = await within(dialog).findByRole("checkbox", { name: "Abbruch sichtbar" });
  expect(visible).not.toBeChecked();
  expect(within(dialog).queryByLabelText("Name")).toBeNull();
  fireEvent.click(visible);
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Neu sichtbar" }));
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(shown("Umbau")).toEqual(["wall-002"]));
  expect(dialog).not.toBeInTheDocument();
  expect(entry(navigator, "Umbau")).toHaveAccessibleName("Umbau 1:50 ungespeichert");
  await show("Übersicht");
  expect(shown("Übersicht")).toEqual(["wall-001", "wall-002"]);
  await show("Umbau");

  const save = "Umbau-Filter: Als Kombination speichern…";
  const named = await openDialog(navigator, save, "Als Kombination speichern");
  const name = within(named).getByRole("textbox", { name: "Name" });
  expect(name).toHaveValue("Umbau");
  fireEvent.change(name, { target: { value: "" } });
  expect(within(named).getByRole("button", { name: "Speichern" })).toBeDisabled();
  fireEvent.change(name, { target: { value: "Nur Abbruch" } });
  fireEvent.click(within(named).getByRole("button", { name: "Speichern" }));
  await waitFor(() => expect(field(navigator, "Umbau-Filter")).toHaveDisplayValue("Nur Abbruch"));
  expect(entry(navigator, "Umbau")).toHaveAccessibleName("Umbau 1:50");
  expect(shown("Umbau")).toEqual(["wall-002"]);

  await backend.undo();
  const undone = await backend.projectState();
  expect(undone.status === "ok" && undone.data.savedViews?.[0].saved.own).toHaveLength(1);
});

test("choosing an entry again leaves the own values, and „Zurücksetzen“ brings them back", async () => {
  const { navigator } = await openMusterhaus();
  await open(navigator, "Umbau");
  for (const label of ["Stiftset", "Layer-Kombination", "Modellansichtsoptionen"]) {
    fireEvent.click(button(navigator, `${label}: Eigene Einstellungen`));
    await waitFor(() =>
      expect(field(navigator, label)).toHaveDisplayValue("Eigene Einstellungen"),
    );
  }
  expect(choiceAtPlan("Stiftset")).toHaveDisplayValue("Eigene Einstellungen");
  choose(choiceAtPlan("Stiftset"), "pen-set-001");
  await waitFor(() => expect(field(navigator, "Stiftset")).toHaveDisplayValue("Standard"));
  choose(field(navigator, "Layer-Kombination"), "");
  await waitFor(() =>
    expect(field(navigator, "Layer-Kombination")).toHaveDisplayValue("keine (Layer wie im Projekt)"),
  );
  fireEvent.click(within(settingsOf(navigator)).getByRole("button", { name: /zurücksetzen/i }));
  await waitFor(() => expect(entry(navigator, "Umbau")).toHaveAccessibleName("Umbau 1:50"));
  expect(field(navigator, "Stiftset")).toHaveDisplayValue("Eigene Einstellungen");
  expect(field(navigator, "Layer-Kombination")).toHaveDisplayValue("Eigene Einstellungen");
});

test("own Override-Regeln are edited in their order, go into a new Saved View of the plan and become rules of the project", async () => {
  const { backend, navigator } = await openMusterhaus();
  await open(navigator, "Umbau");
  fireEvent.click(within(settingsOf(navigator)).getByRole("checkbox", { name: "Rot" }));
  await waitFor(() => expect(colours("Umbau")).toEqual(["#ff0000"]));
  fireEvent.click(button(navigator, "Override-Regeln: Eigene Einstellungen"));
  const names = () =>
    within(within(settingsOf(navigator)).getByRole("list", { name: "Eigene Override-Regeln" }))
      .getAllByRole("listitem")
      .map((item) => item.textContent);
  await waitFor(() => expect(names()).toEqual(["Rot"]));

  const edit = "Override-Regeln: Eigene Einstellungen bearbeiten…";
  const dialog = await openDialog(navigator, edit, "Eigene Einstellungen");
  fireEvent.click(await within(dialog).findByRole("option", { name: "Rot" }));
  fireEvent.click(within(dialog).getByRole("button", { name: "Duplizieren" }));
  const nameField = within(dialog).getByRole("textbox", { name: "Name" });
  fireEvent.change(nameField, { target: { value: "" } });
  expect(within(dialog).getByRole("button", { name: "OK" })).toBeDisabled();
  fireEvent.change(nameField, { target: { value: "Grün" } });
  fireEvent.change(within(dialog).getByLabelText("Farbe", { selector: "input[type=color]" }), { target: { value: "#00ff00" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(colours("Umbau")).toEqual(["#00ff00"]));
  expect(names()).toEqual(["Rot", "Grün"]);
  const atPlan = within(openViewDisplay()).getByRole("list", { name: "Eigene Override-Regeln" });
  expect(within(atPlan).getAllByRole("listitem")).toHaveLength(2);

  const created = vi.spyOn(backend, "createSavedView");
  fireEvent.click(within(navigator).getByRole("button", { name: "Saved View anlegen…" }));
  const create = await screen.findByRole("dialog", { name: "Saved View anlegen" });
  fireEvent.click(within(create).getByRole("button", { name: "Anlegen" }));
  await waitFor(() => expect(create).not.toBeInTheDocument());
  expect(created.mock.calls[0][0]).toMatchObject({ ownOf: "saved-view-001" });
  const state = await backend.projectState();
  const views = state.status === "ok" ? (state.data.savedViews ?? []) : [];
  expect(views[2].saved.own).toEqual(views[0].shown.own);

  fireEvent.click(entry(navigator, "Umbau"));
  const save = "Override-Regeln: Als Kombination speichern…";
  const named = await openDialog(navigator, save, "Als Kombination speichern");
  expect(within(named).getAllByRole("textbox").map((field) => (field as HTMLInputElement).value))
    .toEqual(["Rot", "Grün"]);
  fireEvent.click(within(named).getByRole("button", { name: "Speichern" }));
  await waitFor(() =>
    expect(within(settingsOf(navigator)).getAllByRole("checkbox", { checked: true })).toHaveLength(2),
  );
  expect(colours("Umbau")).toEqual(["#00ff00"]);
});

test("„Regeln des Projekts“ at the plan leaves the own rules", async () => {
  const { navigator } = await openMusterhaus();
  await open(navigator, "Umbau");
  fireEvent.click(button(navigator, "Override-Regeln: Eigene Einstellungen"));
  const popup = openViewDisplay();
  fireEvent.click(await within(popup).findByRole("button", { name: "Regeln des Projekts" }));
  expect(await within(popup).findByRole("checkbox", { name: "Blau" })).not.toBeChecked();
});

test("what is typed in „Eigene Einstellungen“ stays when the project changes meanwhile", async () => {
  const { navigator } = await openMusterhaus();
  await open(navigator, "Umbau");
  fireEvent.click(button(navigator, "Umbau-Filter: Eigene Einstellungen"));
  await waitFor(() =>
    expect(field(navigator, "Umbau-Filter")).toHaveDisplayValue("Eigene Einstellungen"),
  );
  const edit = "Umbau-Filter: Eigene Einstellungen bearbeiten…";
  const dialog = await openDialog(navigator, edit, "Eigene Einstellungen");
  const visible = () => within(dialog).getByRole("checkbox", { name: "Abbruch sichtbar" });
  await within(dialog).findByRole("checkbox", { name: "Abbruch sichtbar" });
  const before = (visible() as HTMLInputElement).checked;
  fireEvent.click(visible());

  choose(field(navigator, "Stil"), "wireframe");
  await waitFor(() => expect(field(navigator, "Stil")).toHaveDisplayValue("Nur Linien"));
  await act(async () => {});

  expect((visible() as HTMLInputElement).checked).toBe(!before);
});
