import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { modelViewportContent, viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, showOtherPanels } from "./shellButtons";

/*
 * Panel *Suchen & Auswählen* (#160): Kriterien als Zeilen aus Feld, Vergleich und Wert, die
 * zusammen gelten; „Auswählen“, „Hinzufügen“ und „Abziehen“ ersetzen, erweitern oder
 * verkleinern die Auswahl der gezeigten View über „nach Kriterien auswählen“
 * (`selectByCriteria`), mit der Zahl der Treffer.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * Musterhaus with the walls wall-001 on y = 0 and wall-002 on y = 3, each 4 m along x and
 * 0.24 m thick, and wall-003 between them on y = 1.5, 3 m long and 0.3 m thick, all in the
 * Erdgeschoss; and wall-004, 0.24 m thick, in the Obergeschoss.
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    ...project.storeys,
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
      {
        entityId: "wall-003",
        start: { x: 0.5, y: 1.5 },
        end: { x: 3.5, y: 1.5 },
        measures: { thickness: 0.3 },
      },
    ]),
    mockStoreyScene("storey-upper", [
      { entityId: "wall-004", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return project;
}

/** On the body of wall-001, about 6 px beside its axis, so off the reference line. */
const ON_WALL_001: Metres = { x: 2, y: -0.04 };

/** The middle of the view in {@link musterhaus}: the middle of the walls. */
const CENTRE: Metres = { x: 2, y: 1.5 };

/** Where `point` lies on the screen in the plan of {@link musterhaus}. */
function at(plan: HTMLElement, point: Metres) {
  return clientPoint(plan, point, CENTRE);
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

test("the panel „Suchen & Auswählen“ stands on the right and selects every wall of the floor plan with „Typ ist Wand“, without an Undo Step", async () => {
  const backend = musterhausBackend();
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  const plan = await openPlan(backend);

  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  const search = within(right).getByRole("region", { name: "Suchen & Auswählen" });
  const rows = within(search).getAllByRole("listitem");
  expect(rows).toHaveLength(1);
  expect(within(rows[0]).getByRole("combobox", { name: "Feld" })).toHaveDisplayValue("Typ");
  expect(within(rows[0]).getByRole("combobox", { name: "Vergleich" })).toHaveDisplayValue("ist");
  expect(within(rows[0]).getByRole("combobox", { name: "Wert" })).toHaveDisplayValue("Wand");

  fireEvent.click(within(search).getByRole("button", { name: "Auswählen" }));

  expect(selectByCriteria).toHaveBeenCalledExactlyOnceWith(
    [{ field: "type", operator: "is", value: "wall" }],
    "storey-ground",
    null,
  );
  // wall-004 lies in the Obergeschoss.
  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
  expect(within(search).getByRole("status")).toHaveTextContent("3 Treffer");
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.undoSteps).toEqual([]);
});

/** Adds a row with „Kriterium hinzufügen“ and sets its field, operator and value. */
function addRow(field: string, operator: string, value: string): HTMLElement {
  fireEvent.click(within(panel()).getByRole("button", { name: "Kriterium hinzufügen" }));
  const rows = within(panel()).getAllByRole("listitem");
  const row = rows[rows.length - 1];
  fireEvent.change(within(row).getByRole("combobox", { name: "Feld" }), {
    target: { value: field },
  });
  fireEvent.change(within(row).getByRole("combobox", { name: "Vergleich" }), {
    target: { value: operator },
  });
  const valueField =
    within(row).queryByRole("textbox", { name: "Wert" }) ??
    within(row).getByRole("combobox", { name: "Wert" });
  fireEvent.change(valueField, { target: { value } });
  return row;
}

test("all rows hold together, and a row can be taken out again", async () => {
  const backend = musterhausBackend();
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  const plan = await openPlan(backend);

  const thickness = addRow("thickness", "greaterThan", "0,25");
  expect(within(thickness).getByRole("combobox", { name: "Vergleich" })).toHaveDisplayValue(
    "größer als",
  );
  expect(within(thickness).getByText("m")).toBeInTheDocument();
  fireEvent.click(within(panel()).getByRole("button", { name: "Auswählen" }));

  expect(selectByCriteria).toHaveBeenLastCalledWith(
    [
      { field: "type", operator: "is", value: "wall" },
      { field: "thickness", operator: "greaterThan", value: 0.25 },
    ],
    "storey-ground",
    null,
  );
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-003"]));
  expect(within(panel()).getByRole("status")).toHaveTextContent("1 Treffer");

  fireEvent.click(within(thickness).getByRole("button", { name: "Kriterium entfernen" }));
  expect(within(panel()).getAllByRole("listitem")).toHaveLength(1);
  fireEvent.click(within(panel()).getByRole("button", { name: "Auswählen" }));

  expect(selectByCriteria).toHaveBeenLastCalledWith(
    [{ field: "type", operator: "is", value: "wall" }],
    "storey-ground",
    null,
  );
  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
});

test("„Hinzufügen“ adds the hits to the selection, „Abziehen“ takes them out of it", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  // wall-001 selected with a click beside its axis.
  fireEvent.click(plan, at(plan, ON_WALL_001));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  const [row] = within(panel()).getAllByRole("listitem");
  fireEvent.change(within(row).getByRole("combobox", { name: "Feld" }), {
    target: { value: "thickness" },
  });
  fireEvent.change(within(row).getByRole("combobox", { name: "Vergleich" }), {
    target: { value: "greaterThan" },
  });
  fireEvent.change(within(row).getByRole("textbox", { name: "Wert" }), {
    target: { value: "0.25" },
  });

  fireEvent.click(within(panel()).getByRole("button", { name: "Hinzufügen" }));

  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-003"]),
  );
  expect(within(panel()).getByRole("status")).toHaveTextContent("1 Treffer");

  fireEvent.change(within(row).getByRole("combobox", { name: "Vergleich" }), {
    target: { value: "lessThan" },
  });
  fireEvent.click(within(panel()).getByRole("button", { name: "Abziehen" }));

  // wall-001 and wall-002 are thinner than 0.25 m.
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-003"]));
  expect(within(panel()).getByRole("status")).toHaveTextContent("2 Treffer");
});

test("with the tab 3D shown, it searches every Storey and selects in 3D", async () => {
  const backend = musterhausBackend();
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  await openPlan(backend);
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  const view = await screen.findByRole("img", { name: "3D" });

  fireEvent.click(within(panel()).getByRole("button", { name: "Auswählen" }));

  expect(selectByCriteria).toHaveBeenCalledExactlyOnceWith(
    [{ field: "type", operator: "is", value: "wall" }],
    null,
    null,
  );
  await waitFor(() =>
    expect(modelViewportContent(view)?.highlightedIds).toEqual([
      "wall-001",
      "wall-002",
      "wall-003",
      "wall-004",
    ]),
  );
  expect(within(panel()).getByRole("status")).toHaveTextContent("4 Treffer");
});

test("an error of the backend shows as a short message and keeps the selection", async () => {
  const backend = musterhausBackend();
  vi.spyOn(backend, "selectByCriteria").mockResolvedValue({
    status: "error",
    error: { message: "Kein Projekt geöffnet." },
  });
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_001));

  fireEvent.click(within(panel()).getByRole("button", { name: "Auswählen" }));

  expect(await screen.findByText("Kein Projekt geöffnet.")).toBeInTheDocument();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  expect(within(panel()).getByRole("status")).toHaveTextContent("");
});

test("without a view shown, its buttons are greyed out", async () => {
  await openPlan(musterhausBackend());
  const tabs = within(screen.getByRole("main")).getByRole("tablist");

  for (const close of within(tabs).getAllByRole("button", { name: /schließen/ })) {
    fireEvent.click(close);
  }

  for (const name of ["Auswählen", "Hinzufügen", "Abziehen"]) {
    expect(within(panel()).getByRole("button", { name })).toBeDisabled();
  }
});

test("the command „Suchen & Auswählen“ shows the hidden right panel and goes to the panel", async () => {
  await openPlan(musterhausBackend());
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  fireEvent.click(screen.getByRole("button", { name: "Rechtes Panel" }));
  expect(right).not.toBeVisible();

  fireEvent.click(
    within(screen.getByRole("banner")).getByRole("button", { name: "Suchen & Auswählen" }),
  );

  expect(right).toBeVisible();
  // Its first field is the choice of a Kriterien-Set (#161), above the rows.
  await waitFor(() =>
    expect(within(panel()).getByRole("combobox", { name: "Kriterien-Set" })).toHaveFocus(),
  );
});

test("„Suchen & Auswählen“ is a switch: it hides and shows the panel and the criteria stay (#205)", async () => {
  await openPlan(musterhausBackend());
  const switchButton = within(screen.getByRole("banner")).getByRole("button", {
    name: "Suchen & Auswählen",
  });
  expect(switchButton).toHaveAttribute("aria-pressed", "true");
  const field = within(within(panel()).getAllByRole("listitem")[0]).getByRole("combobox", {
    name: "Feld",
  });
  const typed = (field as HTMLSelectElement).options[1].value;
  fireEvent.change(field, { target: { value: typed } });

  fireEvent.click(switchButton);
  expect(switchButton).toHaveAttribute("aria-pressed", "false");
  expect(screen.queryByRole("region", { name: "Suchen & Auswählen" })).not.toBeInTheDocument();

  fireEvent.click(switchButton);
  expect(switchButton).toHaveAttribute("aria-pressed", "true");
  expect(
    within(within(panel()).getAllByRole("listitem")[0]).getByRole("combobox", { name: "Feld" }),
  ).toHaveValue(typed);
});

/** The texts of the options of the value of `row`. */
function valueOptions(rowOrList: HTMLElement): (string | null)[] {
  const list =
    rowOrList.getAttribute("role") === "listbox"
      ? rowOrList
      : within(rowOrList).getByRole("combobox", { name: "Wert" });
  return within(list)
    .getAllByRole("option")
    .map((option) => option.textContent);
}

/** Sets the field of `row` to `field`. */
function chooseField(row: HTMLElement, field: string): void {
  fireEvent.change(within(row).getByRole("combobox", { name: "Feld" }), {
    target: { value: field },
  });
}

test("Layer, Aufbau, Baustoff and Geschoss take their value from the entries of the project, with „keiner“ for none", async () => {
  const backend = musterhausBackend();
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  await openPlan(backend);
  const [row] = within(panel()).getAllByRole("listitem");
  expect(
    within(within(row).getByRole("combobox", { name: "Feld" }))
      .getAllByRole("option")
      .map((option) => option.textContent),
  ).toEqual(["Typ", "Layer", "Aufbau", "Baustoff", "Geschoss", "Höhe", "Dicke", "Name", "Umbau-Status", "Funktion", "Fenstertyp", "Türtyp", "Fenster-/Türtyp", "Host", "Block", "ID", "Detail"]);

  chooseField(row, "layer");
  await waitFor(() => expect(valueOptions(row)).toEqual(["Wand", "keiner"]));
  chooseField(row, "buildingMaterial");
  expect(valueOptions(row)).toEqual(["Beton", "Mauerwerk", "keiner"]);
  chooseField(row, "storey");
  expect(valueOptions(row)).toEqual(["Erdgeschoss", "Obergeschoss"]);
  // The Storey of the floor plan shown comes first.
  expect(within(row).getByRole("combobox", { name: "Wert" })).toHaveDisplayValue("Erdgeschoss");
  chooseField(row, "assembly");
  expect(valueOptions(row)).toEqual(["Außenwand verputzt", "Innenwand", "keiner"]);
  fireEvent.change(within(row).getByRole("combobox", { name: "Wert" }), {
    target: { value: "" },
  });

  fireEvent.click(within(panel()).getByRole("button", { name: "Auswählen" }));

  expect(selectByCriteria).toHaveBeenCalledExactlyOnceWith(
    [{ field: "assembly", operator: "is", value: null }],
    "storey-ground",
    null,
  );
  expect(await within(panel()).findByRole("status")).toHaveTextContent("3 Treffer");
});

test("a value that is no length is marked and sends nothing", async () => {
  const backend = musterhausBackend();
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  const plan = await openPlan(backend);
  const height = addRow("height", "lessThan", "drei");
  const value = within(height).getByRole("textbox", { name: "Wert" });
  expect(value).toHaveAttribute("aria-invalid", "true");

  fireEvent.click(within(panel()).getByRole("button", { name: "Auswählen" }));

  expect(selectByCriteria).not.toHaveBeenCalled();
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);

  // An empty length is marked once a run found it.
  fireEvent.change(value, { target: { value: "" } });
  expect(value).toHaveAttribute("aria-invalid", "true");
  fireEvent.change(value, { target: { value: "2,5 + 1" } });
  expect(value).toHaveAttribute("aria-invalid", "false");
  fireEvent.click(within(panel()).getByRole("button", { name: "Auswählen" }));
  expect(selectByCriteria).toHaveBeenCalledExactlyOnceWith(
    [
      { field: "type", operator: "is", value: "wall" },
      { field: "height", operator: "lessThan", value: 3.5 },
    ],
    "storey-ground",
    null,
  );
});

test("Fenster-/Türtyp and Host offer the types and the walls of the project and send them as criteria (#438)", async () => {
  const backend = musterhausBackend();
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  await openPlan(backend);
  const [row] = within(panel()).getAllByRole("listitem");

  chooseField(row, "host");
  // The walls are a list of their own that holds only the visible ones (#626).
  const wall = within(row).getByRole("combobox", { name: "Wert" });
  expect(wall).toHaveTextContent("wall-001");
  fireEvent.click(wall);
  expect(valueOptions(screen.getByRole("listbox", { name: "Wert" }))).toEqual([
    "wall-001",
    "wall-002",
    "wall-003",
    "wall-004",
  ]);
  fireEvent.click(wall);
  fireEvent.click(within(panel()).getByRole("button", { name: "Auswählen" }));
  await waitFor(() =>
    expect(selectByCriteria).toHaveBeenLastCalledWith(
      [{ field: "host", operator: "is", value: "wall-001" }],
      "storey-ground",
      null,
    ),
  );

  chooseField(row, "typeRef");
  await waitFor(() => expect(valueOptions(row).at(-1)).toBe("keiner"));
  fireEvent.change(within(row).getByRole("combobox", { name: "Wert" }), {
    target: { value: "" },
  });
  fireEvent.click(within(panel()).getByRole("button", { name: "Auswählen" }));
  await waitFor(() =>
    expect(selectByCriteria).toHaveBeenLastCalledWith(
      [{ field: "typeRef", operator: "is", value: null }],
      "storey-ground",
      null,
    ),
  );
});

test("of 5000 walls only the visible ones are in the list of „Wand“, which the keyboard and typing go through (#626)", async () => {
  const project = musterhaus();
  project.scenes = [
    mockStoreyScene(
      "storey-ground",
      Array.from({ length: 5000 }, (_, index) => ({
        entityId: `wall-${String(index + 1).padStart(4, "0")}`,
        start: { x: 0, y: index },
        end: { x: 4, y: index },
      })),
    ),
  ];
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  await openPlan(backend);
  const [row] = within(panel()).getAllByRole("listitem");
  chooseField(row, "host");
  const wall = within(row).getByRole("combobox", { name: "Wert" });

  expect(screen.queryByRole("option", { name: "wall-0001" })).toBeNull();
  // As on a list of the browser: the arrows choose on the folded list, Alt+Down folds it out.
  fireEvent.keyDown(wall, { key: "ArrowDown" });
  expect(screen.queryByRole("listbox", { name: "Wert" })).toBeNull();
  expect(wall).toHaveTextContent("wall-0002");
  fireEvent.keyDown(wall, { key: "ArrowUp" });
  fireEvent.keyDown(wall, { key: "ArrowDown", altKey: true });
  const list = screen.getByRole("listbox", { name: "Wert" });
  expect(list).toHaveFocus();
  const shown = () => within(list).getAllByRole("option");
  const active = () => document.getElementById(list.getAttribute("aria-activedescendant") ?? "");
  expect(shown().length).toBeLessThan(40);
  expect(active()).toHaveTextContent("wall-0001");
  expect(active()).toHaveAttribute("aria-posinset", "1");
  expect(active()).toHaveAttribute("aria-setsize", "5000");
  expect(active()).toHaveAttribute("aria-selected", "true");

  fireEvent.keyDown(list, { key: "End" });
  expect(active()).toHaveTextContent("wall-5000");
  expect(shown().length).toBeLessThan(40);
  fireEvent.keyDown(list, { key: "ArrowUp" });
  expect(active()).toHaveTextContent("wall-4999");
  fireEvent.keyDown(list, { key: "Home" });
  fireEvent.keyDown(list, { key: "PageDown" });
  expect(active()).not.toHaveTextContent("wall-0001");

  for (const key of "wall-4321") {
    fireEvent.keyDown(list, { key });
  }
  expect(active()).toHaveTextContent("wall-4321");
  fireEvent.keyDown(list, { key: "Enter" });

  expect(screen.queryByRole("listbox", { name: "Wert" })).toBeNull();
  expect(wall).toHaveFocus();
  expect(wall).toHaveTextContent("wall-4321");
  fireEvent.click(within(panel()).getByRole("button", { name: "Auswählen" }));
  await waitFor(() =>
    expect(selectByCriteria).toHaveBeenLastCalledWith(
      [{ field: "host", operator: "is", value: "wall-4321" }],
      "storey-ground",
      null,
    ),
  );

  // Escape folds the list in without a choice; typing on the folded list chooses, as in a list of the browser.
  fireEvent.keyDown(wall, { key: "Enter" });
  fireEvent.keyDown(screen.getByRole("listbox", { name: "Wert" }), { key: "ArrowDown" });
  fireEvent.keyDown(screen.getByRole("listbox", { name: "Wert" }), { key: "Escape" });
  expect(screen.queryByRole("listbox", { name: "Wert" })).toBeNull();
  expect(wall).toHaveTextContent("wall-4321");
});

test("„Typ ist Freiform“ finds the Freiform, and no imported Objekt (#554)", async () => {
  const project = musterhaus();
  const [ground, ...others] = project.scenes;
  const box = mockSlabMesh("freeform-001", [[1, 2], [3, 2], [3, 2.5], [1, 2.5]], 1, 1);
  project.scenes = [{ ...ground, meshes: [...ground.meshes, box] }, ...others];
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: {
      [FOLDER]: {
        project,
        components: [
          { id: "wall-001", objectType: "wall", storeyId: "storey-ground" },
          { id: "freeform-001", objectType: "freeform", storeyId: "storey-ground" },
          { id: "generic-001", objectType: "genericObject", storeyId: "storey-ground" },
          { id: "freeform-002", objectType: "freeform", storeyId: "storey-upper" },
        ],
      },
    },
  });
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  const plan = await openPlan(backend);
  const [row] = within(panel()).getAllByRole("listitem");
  expect(valueOptions(row)).toEqual([
    "Wand",
    "Decke",
    "Fenster",
    "Tür",
    "Freiform",
    "Detail",
    "Treppe",
  ]);

  const value = within(row).getByRole("combobox", { name: "Wert" });
  fireEvent.change(value, { target: { value: "freeform" } });
  expect(value).toHaveDisplayValue("Freiform");
  fireEvent.click(within(panel()).getByRole("button", { name: "Auswählen" }));

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["freeform-001"]));
  // Not the only call: with an Objekt no view draws, the core says which a selection may take.
  expect(selectByCriteria).toHaveBeenCalledWith(
    [{ field: "type", operator: "is", value: "freeform" }],
    "storey-ground",
    null,
  );
  expect(within(panel()).getByRole("status")).toHaveTextContent("1 Treffer");
});

/** Musterhaus whose `wall-001` hosts a window, that a Freiform and that another one. */
function nestedBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: {
      [FOLDER]: {
        project: musterhaus(),
        components: [
          { id: "wall-001", objectType: "wall", storeyId: "storey-ground" },
          { id: "window-001", objectType: "window", hostId: "wall-001" },
          { id: "freeform-001", objectType: "freeform", hostId: "window-001" },
          { id: "freeform-002", objectType: "freeform", hostId: "freeform-001" },
          { id: "freeform-003", objectType: "freeform", storeyId: "storey-upper" },
        ],
      },
    },
  });
}

test("Host offers what hosts a component and Block every Block, and Block sends its ID (#640)", async () => {
  const backend = nestedBackend();
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  await openPlan(backend);
  const [row] = within(panel()).getAllByRole("listitem");
  const walls = ["wall-001", "wall-002", "wall-003", "wall-004"];

  chooseField(row, "host");
  // Both are a list of their own that holds only the visible ones (#626).
  const openList = () => {
    fireEvent.click(within(row).getByRole("combobox", { name: "Wert" }));
    return screen.queryByRole("listbox", { name: "Wert" });
  };
  const hosts = openList();
  await waitFor(() => expect(valueOptions(hosts!)).toEqual([...walls, "window-001", "freeform-001"]));
  openList();
  chooseField(row, "block");
  expect(valueOptions(openList()!)).toEqual([...walls, "freeform-003"]);
  openList();
  fireEvent.click(within(panel()).getByRole("button", { name: "Auswählen" }));

  await waitFor(() =>
    expect(selectByCriteria).toHaveBeenLastCalledWith(
      [{ field: "block", operator: "is", value: "wall-001" }],
      "storey-ground",
      null,
    ),
  );
  // The wall and both Freiformen in it; no scene of the mock draws its window.
  await waitFor(() => expect(within(panel()).getByRole("status")).toHaveTextContent("3 Treffer"));
});

test("the mock finds a component at any depth by Storey, Host and Block, like the core (#640)", async () => {
  const backend = nestedBackend();
  await backend.openProject(FOLDER);
  const hits = async (field: string, value: string | null, storey: string | null = null) => {
    const criteria = [
      { field: "type", operator: "is", value: "freeform" },
      { field, operator: "is", value },
    ];
    const found = await backend.selectByCriteria(criteria, storey, null);
    return found.status === "ok" ? found.data : found.error;
  };

  expect(await hits("storey", "storey-ground")).toEqual(["freeform-001", "freeform-002"]);
  expect(await hits("block", "wall-001", "storey-ground")).toEqual(["freeform-001", "freeform-002"]);
  expect(await hits("block", "freeform-003")).toEqual(["freeform-003"]);
  expect(await hits("host", "freeform-001")).toEqual(["freeform-002"]);
  expect(await hits("host", null)).toEqual(["freeform-003"]);

  const listed = await backend.componentList();
  expect(
    listed.status === "ok" && listed.data.map(({ id, storeyId }) => [id, storeyId]),
  ).toEqual([
    ["wall-001", "storey-ground"],
    ["window-001", "storey-ground"],
    ["freeform-001", "storey-ground"],
    ["freeform-002", "storey-ground"],
    ["freeform-003", "storey-upper"],
  ]);
});

/** Musterhaus with a window and a door whose details are promoted, two of them frames. */
function promotedBackend(): MockBackendClient {
  const part = (id: string, hostId: string, detail: string) => ({
    id,
    objectType: "part",
    hostId,
    detail,
  });
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-12-30T09:30:00Z" }],
    folders: {
      [FOLDER]: {
        project: musterhaus(),
        components: [
          { id: "wall-001", objectType: "wall", storeyId: "storey-ground" },
          { id: "window-001", objectType: "window", hostId: "wall-001" },
          { id: "window-002", objectType: "window", hostId: "wall-001" },
          { id: "door-001", objectType: "door", hostId: "wall-001" },
          part("part-001", "window-001", "frame"),
          part("part-002", "window-001", "glazing"),
          part("part-003", "window-002", "frame"),
          part("part-004", "door-001", "leaf"),
        ],
      },
    },
  });
}

test("„Detail ist Rahmen“ finds every promoted frame (#650)", async () => {
  const backend = promotedBackend();
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  await openPlan(backend);
  const [row] = within(panel()).getAllByRole("listitem");

  chooseField(row, "part");
  expect(valueOptions(row)).toEqual([
    "Rahmen",
    "Verglasung",
    "Fensterbank innen",
    "Fensterbank außen",
    "Zarge",
    "Türblatt",
  ]);
  expect(
    within(within(row).getByRole("combobox", { name: "Vergleich" }))
      .getAllByRole("option")
      .map((option) => option.textContent),
  ).toEqual(["ist", "ist nicht"]);
  fireEvent.click(within(panel()).getByRole("button", { name: "Auswählen" }));

  expect(selectByCriteria).toHaveBeenLastCalledWith(
    [{ field: "part", operator: "is", value: "frame" }],
    "storey-ground",
    null,
  );
  expect(await within(panel()).findByRole("status")).toHaveTextContent("2 Treffer");
});

test("the mock names the details of a criterion on „part“ that names none, like the core (#650)", async () => {
  const backend = promotedBackend();
  await backend.openProject(FOLDER);
  const hits = async (operator: string, value: string | null) => {
    const found = await backend.selectByCriteria(
      [
        { field: "type", operator: "is", value: "part" },
        { field: "part", operator, value },
      ],
      null,
      null,
    );
    return found.status === "ok" ? found.data : found.error.message;
  };

  expect(await hits("is", "leaf")).toEqual(["part-004"]);
  expect(await hits("isNot", "frame")).toEqual(["part-002", "part-004"]);
  expect(await hits("is", "Rahmen")).toBe(
    'invalid criteria: criterion 2: the value of "part" needs to be frame, glazing, sill-interior, sill-exterior, door-frame or leaf, not "Rahmen"',
  );
});

test("of 5000 walls only the visible ones are in the list of „Host“, which the keyboard and typing go through (#626)", async () => {
  const project = musterhaus();
  project.scenes = [
    mockStoreyScene(
      "storey-ground",
      Array.from({ length: 5000 }, (_, index) => ({
        entityId: `wall-${String(index + 1).padStart(4, "0")}`,
        start: { x: 0, y: index },
        end: { x: 4, y: index },
      })),
    ),
  ];
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  await openPlan(backend);
  const [row] = within(panel()).getAllByRole("listitem");
  chooseField(row, "host");
  const wall = within(row).getByRole("combobox", { name: "Wert" });

  expect(screen.queryByRole("option", { name: "wall-0001" })).toBeNull();
  // As on a list of the browser: the arrows choose on the folded list, Alt+Down folds it out.
  fireEvent.keyDown(wall, { key: "ArrowDown" });
  expect(screen.queryByRole("listbox", { name: "Wert" })).toBeNull();
  expect(wall).toHaveTextContent("wall-0002");
  fireEvent.keyDown(wall, { key: "ArrowUp" });
  fireEvent.keyDown(wall, { key: "ArrowDown", altKey: true });
  const list = screen.getByRole("listbox", { name: "Wert" });
  expect(list).toHaveFocus();
  const shown = () => within(list).getAllByRole("option");
  const active = () => document.getElementById(list.getAttribute("aria-activedescendant") ?? "");
  expect(shown().length).toBeLessThan(40);
  expect(active()).toHaveTextContent("wall-0001");
  expect(active()).toHaveAttribute("aria-posinset", "1");
  expect(active()).toHaveAttribute("aria-setsize", "5000");
  expect(active()).toHaveAttribute("aria-selected", "true");

  fireEvent.keyDown(list, { key: "End" });
  expect(active()).toHaveTextContent("wall-5000");
  expect(shown().length).toBeLessThan(40);
  fireEvent.keyDown(list, { key: "ArrowUp" });
  expect(active()).toHaveTextContent("wall-4999");
  fireEvent.keyDown(list, { key: "Home" });
  fireEvent.keyDown(list, { key: "PageDown" });
  expect(active()).not.toHaveTextContent("wall-0001");

  for (const key of "wall-4321") {
    fireEvent.keyDown(list, { key });
  }
  expect(active()).toHaveTextContent("wall-4321");
  fireEvent.keyDown(list, { key: "Enter" });

  expect(screen.queryByRole("listbox", { name: "Wert" })).toBeNull();
  expect(wall).toHaveFocus();
  expect(wall).toHaveTextContent("wall-4321");
  fireEvent.click(within(panel()).getByRole("button", { name: "Auswählen" }));
  await waitFor(() =>
    expect(selectByCriteria).toHaveBeenLastCalledWith(
      [{ field: "host", operator: "is", value: "wall-4321" }],
      "storey-ground",
      null,
    ),
  );

  // Escape folds the list in without a choice; typing on the folded list chooses, as in a list of the browser.
  fireEvent.keyDown(wall, { key: "Enter" });
  fireEvent.keyDown(screen.getByRole("listbox", { name: "Wert" }), { key: "ArrowDown" });
  fireEvent.keyDown(screen.getByRole("listbox", { name: "Wert" }), { key: "Escape" });
  expect(screen.queryByRole("listbox", { name: "Wert" })).toBeNull();
  expect(wall).toHaveTextContent("wall-4321");
});
