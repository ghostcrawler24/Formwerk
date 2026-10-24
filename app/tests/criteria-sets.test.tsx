import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findToolButton, showOtherPanels } from "./shellButtons";

/*
 * Kriterien-Sets (#161): the criteria of *Suchen & Auswählen* saved under a name in
 * `cad/criteria.json`, through „Attribute ändern“ (`changeCadAttributes`, kind
 * `criteriaSet`); saving, renaming and deleting are one Undo Step each, and a set loaded
 * again gives back its rows.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with the walls wall-001, wall-002 and wall-003 in the Erdgeschoss. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
      { entityId: "wall-003", start: { x: 0.5, y: 1.5 }, end: { x: 3.5, y: 1.5 } },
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

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  await showOtherPanels();
  return plan;
}

/** The panel „Suchen & Auswählen“. */
function panel(): HTMLElement {
  return screen.getByRole("region", { name: "Suchen & Auswählen" });
}

function setChoice(): HTMLElement {
  return within(panel()).getByRole("combobox", { name: "Kriterien-Set" });
}

function setName(): HTMLElement {
  return within(panel()).getByRole("textbox", { name: "Name des Sets" });
}

function button(name: string): HTMLElement {
  return within(panel()).getByRole("button", { name });
}

/** The labels of the sets to choose from. */
function setOptions(): (string | null)[] {
  return within(setChoice())
    .getAllByRole("option")
    .map((option) => option.textContent);
}

/** The rows as field, operator and value as they are shown. */
function shownRows(): string[][] {
  return within(panel())
    .getAllByRole("listitem")
    .map((row) =>
      (["Feld", "Vergleich", "Wert"] as const).map((name) => {
        const field =
          within(row).queryByRole("textbox", { name }) ??
          within(row).getByRole("combobox", { name });
        return field instanceof HTMLSelectElement
          ? (field.selectedOptions[0]?.textContent ?? "")
          : (field as HTMLInputElement).value;
      }),
    );
}

/** Adds a row with „Kriterium hinzufügen“ and sets its field and value. */
function addRow(field: string, value: string): void {
  fireEvent.click(button("Kriterium hinzufügen"));
  const rows = within(panel()).getAllByRole("listitem");
  const row = rows[rows.length - 1];
  fireEvent.change(within(row).getByRole("combobox", { name: "Feld" }), {
    target: { value: field },
  });
  const valueField =
    within(row).queryByRole("textbox", { name: "Wert" }) ??
    within(row).getByRole("combobox", { name: "Wert" });
  fireEvent.change(valueField, { target: { value } });
}

async function undoSteps(backend: MockBackendClient): Promise<string[]> {
  const state = await backend.projectState();
  return state.status === "ok" ? state.data.undoSteps : [];
}

test("a set „Aufbau Außenwand“ is saved as one Undo Step and, loaded again, selects exactly the walls of that Assembly", async () => {
  const backend = musterhausBackend();
  const changeCadAttributes = vi.spyOn(backend, "changeCadAttributes");
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  const plan = await openPlan(backend);
  await backend.changeObjectParameters(
    ["wall-001", "wall-002"],
    [
      { key: "structure", value: "assembly" },
      { key: "assemblyRef", value: "assembly-001" },
    ],
  );
  expect(setChoice()).toHaveDisplayValue("Neues Set");
  expect(button("Set speichern")).toBeDisabled();
  await waitFor(() => expect(within(panel()).getAllByRole("listitem")).toHaveLength(1));
  addRow("assembly", "assembly-001");
  fireEvent.change(setName(), { target: { value: "Aufbau Außenwand" } });

  fireEvent.click(button("Set speichern"));

  expect(changeCadAttributes).toHaveBeenCalledExactlyOnceWith([
    {
      action: "create",
      kind: "criteriaSet",
      settings: [
        { key: "name", value: "Aufbau Außenwand" },
        {
          key: "criteria",
          value: [
            [
              { key: "field", value: "type" },
              { key: "operator", value: "is" },
              { key: "value", value: "wall" },
            ],
            [
              { key: "field", value: "assembly" },
              { key: "operator", value: "is" },
              { key: "value", value: "assembly-001" },
            ],
          ],
        },
      ],
    },
  ]);
  await waitFor(() => expect(setChoice()).toHaveDisplayValue("Aufbau Außenwand"));
  expect(setOptions()).toEqual(["Neues Set", "Aufbau Außenwand"]);
  // The step Rückgängig takes back next comes first.
  expect(await undoSteps(backend)).toEqual(["Attribute ändern", "Einstellungen ändern"]);

  // Other rows, then the set again: its rows come back.
  fireEvent.change(setChoice(), { target: { value: "" } });
  fireEvent.click(within(panel()).getAllByRole("button", { name: "Kriterium entfernen" })[1]);
  expect(shownRows()).toEqual([["Typ", "ist", "Wand"]]);
  fireEvent.change(setChoice(), { target: { value: "criteria-001" } });

  expect(setName()).toHaveValue("Aufbau Außenwand");
  expect(shownRows()).toEqual([
    ["Typ", "ist", "Wand"],
    ["Aufbau", "ist", "Außenwand verputzt"],
  ]);
  fireEvent.click(button("Auswählen"));
  expect(selectByCriteria).toHaveBeenCalledExactlyOnceWith(
    [
      { field: "type", operator: "is", value: "wall" },
      { field: "assembly", operator: "is", value: "assembly-001" },
    ],
    "storey-ground",
  );
  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]),
  );
  expect(within(panel()).getByRole("status")).toHaveTextContent("2 Treffer");
});

test("„Set speichern“ on a chosen set saves its rows into it, renaming and deleting are one Undo Step each", async () => {
  const backend = musterhausBackend();
  const changeCadAttributes = vi.spyOn(backend, "changeCadAttributes");
  await openPlan(backend);
  expect(button("Set umbenennen")).toBeDisabled();
  expect(button("Set löschen")).toBeDisabled();
  await waitFor(() => expect(within(panel()).getAllByRole("listitem")).toHaveLength(1));
  fireEvent.change(setName(), { target: { value: "Alle Wände" } });
  fireEvent.click(button("Set speichern"));
  await waitFor(() => expect(setChoice()).toHaveDisplayValue("Alle Wände"));

  addRow("thickness", "0,3");
  fireEvent.click(button("Set speichern"));
  expect(changeCadAttributes).toHaveBeenLastCalledWith([
    {
      action: "change",
      id: "criteria-001",
      settings: [
        { key: "name", value: "Alle Wände" },
        {
          key: "criteria",
          value: [
            [
              { key: "field", value: "type" },
              { key: "operator", value: "is" },
              { key: "value", value: "wall" },
            ],
            [
              { key: "field", value: "thickness" },
              { key: "operator", value: "is" },
              { key: "value", value: 0.3 },
            ],
          ],
        },
      ],
    },
  ]);
  await waitFor(async () => expect(await undoSteps(backend)).toHaveLength(2));

  fireEvent.change(setName(), { target: { value: "Dicke Wände" } });
  fireEvent.click(button("Set umbenennen"));
  expect(changeCadAttributes).toHaveBeenLastCalledWith([
    { action: "change", id: "criteria-001", settings: [{ key: "name", value: "Dicke Wände" }] },
  ]);
  await waitFor(() => expect(setOptions()).toEqual(["Neues Set", "Dicke Wände"]));
  expect(setChoice()).toHaveDisplayValue("Dicke Wände");

  fireEvent.click(button("Set löschen"));
  expect(changeCadAttributes).toHaveBeenLastCalledWith([
    { action: "delete", id: "criteria-001" },
  ]);
  await waitFor(() => expect(setOptions()).toEqual(["Neues Set"]));
  expect(setChoice()).toHaveDisplayValue("Neues Set");
  // The rows stay.
  expect(shownRows()).toHaveLength(2);
  expect(await undoSteps(backend)).toEqual([
    "Attribute ändern",
    "Attribute ändern",
    "Attribute ändern",
    "Attribute ändern",
  ]);
});

test("without a name or with a value that is no length, nothing is saved", async () => {
  const backend = musterhausBackend();
  const changeCadAttributes = vi.spyOn(backend, "changeCadAttributes");
  await openPlan(backend);
  await waitFor(() => expect(within(panel()).getAllByRole("listitem")).toHaveLength(1));

  fireEvent.change(setName(), { target: { value: "  " } });
  expect(button("Set speichern")).toBeDisabled();
  fireEvent.change(setName(), { target: { value: "Hoch" } });
  addRow("height", "hoch");
  fireEvent.click(button("Set speichern"));

  expect(changeCadAttributes).not.toHaveBeenCalled();
  const rows = within(panel()).getAllByRole("listitem");
  expect(within(rows[1]).getByRole("textbox", { name: "Wert" })).toHaveAttribute(
    "aria-invalid",
    "true",
  );
});
