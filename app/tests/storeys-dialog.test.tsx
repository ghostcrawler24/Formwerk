import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ChangeResult, ProjectState } from "../src/backend/BackendClient";
import {
  MOCK_EMPTY_PLAN,
  MockBackendClient,
  mockProject,
  mockWallMesh,
} from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { geometriesOf, heightsOf } from "./meshSupport";
import { centerTabs, selectedCenterTab, toolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of wall-001, (2, 0). */
const PLAN_CENTRE = { x: 2, y: 0 };

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * Musterhaus with its Erdgeschoss at 0.00 m and, with `upper`, an Obergeschoss at 3.00 m;
 * every Storey 3.00 m high.
 */
function musterhaus({ upper = false } = {}): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  if (!upper) {
    return project;
  }
  return {
    ...project,
    storeys: [
      ...project.storeys,
      { id: "storey-001", name: "Obergeschoss", elevation: 3, height: 3 },
    ],
    scenes: [
      ...project.scenes,
      {
        storeyId: "storey-001",
        parts: [],
        meshes: [],
        walls: [],
        surfaces: [],
        ...MOCK_EMPTY_PLAN,
      },
    ],
  };
}

/**
 * Musterhaus with three Storeys of different heights: Erdgeschoss at 0.00 m, 3.20 m high,
 * Obergeschoss at 3.20 m, 2.80 m high, and Dachgeschoss at 6.00 m, 2.50 m high.
 */
function threeStoreys(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  return {
    ...project,
    storeys: [
      { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3.2 },
      { id: "storey-001", name: "Obergeschoss", elevation: 3.2, height: 2.8 },
      { id: "storey-002", name: "Dachgeschoss", elevation: 6, height: 2.5 },
    ],
    scenes: ["storey-ground", "storey-001", "storey-002"].map((storeyId) => ({
      storeyId,
      parts: [],
      meshes: [],
      walls: [],
      surfaces: [],
      ...MOCK_EMPTY_PLAN,
    })),
  };
}

/**
 * The mock with `project` among the recently used projects. Its lengths are shown in m with
 * three decimals, unless `units` says otherwise.
 */
function backendWith(
  project: ProjectState,
  units: Partial<ProjectState["units"]> = { lengthDecimals: 3 },
): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: { ...project, units: { ...project.units, ...units } } } },
  });
}

/** Opens Musterhaus from the start screen and then the popup „Geschosse“ from the topbar. */
async function openStoreys(backend: MockBackendClient): Promise<HTMLElement> {
  await openMusterhaus(backend);
  return openStoreysAgain();
}

/** Opens Musterhaus from the start screen, as far as the topbar with the menu „Projekt“. */
async function openMusterhaus(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await within(await screen.findByRole("banner")).findByRole("button", { name: "Projekt" });
}

/** Opens the popup „Geschosse“ of the open project from the menu „Projekt“ of the topbar. */
function openStoreysAgain(): HTMLElement {
  fireEvent.click(topbarButton("Projekt"));
  fireEvent.click(screen.getByRole("menuitem", { name: "Geschosse" }));
  return screen.getByRole("dialog", { name: "Geschosse" });
}

/** The button of the action `name` in the topbar. */
function topbarButton(name: string): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name });
}

/** Spies on every method of `backend`; returns the names of those called since. */
function spyOnEveryMethod(backend: MockBackendClient): () => string[] {
  const prototype = MockBackendClient.prototype;
  const spies = Object.getOwnPropertyNames(prototype)
    .filter(
      (name) =>
        name !== "constructor" &&
        typeof Object.getOwnPropertyDescriptor(prototype, name)?.value === "function",
    )
    .map((name) => ({ name, spy: vi.spyOn(backend, name as keyof MockBackendClient) }));
  return () => spies.filter(({ spy }) => spy.mock.calls.length > 0).map(({ name }) => name);
}

/** The rows of the popup with a Storey, from top to bottom. */
function storeyRows(dialog: HTMLElement): HTMLElement[] {
  return within(dialog).getAllByRole("row").slice(1);
}

/** The field „Name“ of `row`. */
function nameField(row: HTMLElement): HTMLInputElement {
  return within(row).getByRole("textbox", { name: "Name" });
}

/** The field „Höhenlage“ of `row`. */
function elevationField(row: HTMLElement): HTMLInputElement {
  return within(row).getByRole("textbox", { name: "Höhenlage" });
}

/** The field „Geschosshöhe“ of `row`. */
function heightField(row: HTMLElement): HTMLInputElement {
  return within(row).getByRole("textbox", { name: "Geschosshöhe" });
}

/**
 * Name, elevation and Storey height of each row of the popup, from top to bottom, as the
 * fields show them.
 */
function rows(dialog: HTMLElement): string[][] {
  return storeyRows(dialog).map((row) => [
    nameField(row).value,
    elevationField(row).value,
    heightField(row).value,
  ]);
}

/** The name of the marked row. */
function marked(dialog: HTMLElement): string | undefined {
  const selected = storeyRows(dialog).filter(
    (row) => row.getAttribute("aria-selected") === "true",
  );
  expect(selected).toHaveLength(1);
  return nameField(selected[0]).value;
}

/** The row named `name`. */
function row(dialog: HTMLElement, name: string): HTMLElement {
  const found = storeyRows(dialog).find((candidate) => nameField(candidate).value === name);
  if (found === undefined) {
    throw new Error(`no row ${name}`);
  }
  return found;
}

/** Types `text` into `field`, replacing what it held, and leaves it. */
function type(field: HTMLInputElement, text: string): void {
  fireEvent.focus(field);
  fireEvent.change(field, { target: { value: text } });
  fireEvent.blur(field);
}

/** The button `name` of the popup. */
function button(dialog: HTMLElement, name: string): HTMLElement {
  return within(dialog).getByRole("button", { name });
}

function click(dialog: HTMLElement, name: string): void {
  fireEvent.click(button(dialog, name));
}

/** The titles of the tabs of the floor plans, in their order; the tab 3D is left out. */
function tabs(): string[] {
  return centerTabs()
    .map((tab) => tab.textContent ?? "")
    .filter((title) => title !== "3D · main");
}

test("the popup lists the Storeys with the highest on top and elevations in metres with three decimals; the top row is marked, a click marks another", async () => {
  const dialog = await openStoreys(backendWith(musterhaus({ upper: true })));

  expect(rows(dialog)).toEqual([
    ["Obergeschoss", "3.000", "3.000"],
    ["Erdgeschoss", "0.000", "3.000"],
  ]);
  expect(marked(dialog)).toBe("Obergeschoss");

  fireEvent.click(row(dialog, "Erdgeschoss"));

  expect(marked(dialog)).toBe("Erdgeschoss");
});

test("the popup shows and takes elevations and heights in the length unit of the project", async () => {
  const backend = backendWith(musterhaus({ upper: true }), { length: "cm", lengthDecimals: 1 });
  const change = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);

  expect(within(dialog).getByRole("columnheader", { name: "Höhenlage (cm)" })).toBeInTheDocument();
  expect(rows(dialog)).toEqual([
    ["Obergeschoss", "300.0", "300.0"],
    ["Erdgeschoss", "0.0", "300.0"],
  ]);

  type(elevationField(row(dialog, "Obergeschoss")), "320");
  click(dialog, "OK");

  await waitFor(() => expect(change).toHaveBeenCalledTimes(1));
  expect(change.mock.calls[0][0].map((entry) => [entry.elevation, entry.height])).toEqual([
    [0, 3.2],
    [3.2, 3],
  ]);
});

test("„Darüber einfügen“ over the top Storey puts „Neues Geschoss“ 3.00 m higher and marks it", async () => {
  const dialog = await openStoreys(backendWith(musterhaus()));

  click(dialog, "Darüber einfügen");

  expect(rows(dialog)).toEqual([
    ["Neues Geschoss", "3.000", "3.000"],
    ["Erdgeschoss", "0.000", "3.000"],
  ]);
  expect(marked(dialog)).toBe("Neues Geschoss");
});

test("„Darüber einfügen“ over the Erdgeschoss with a Storey at 3.00 m puts the new one at 3.00 m and moves that one to 6.00 m before OK", async () => {
  const backend = backendWith(musterhaus({ upper: true }));
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);
  fireEvent.click(row(dialog, "Erdgeschoss"));

  click(dialog, "Darüber einfügen");

  expect(rows(dialog)).toEqual([
    ["Obergeschoss", "6.000", "3.000"],
    ["Neues Geschoss", "3.000", "3.000"],
    ["Erdgeschoss", "0.000", "3.000"],
  ]);
  expect(marked(dialog)).toBe("Neues Geschoss");
  expect(changeStoreys).not.toHaveBeenCalled();
});

test("„Darunter einfügen“ works the other way round: under the lowest Storey 3.00 m lower, under the Obergeschoss the Storeys below move down", async () => {
  const single = await openStoreys(backendWith(musterhaus()));
  click(single, "Darunter einfügen");
  expect(rows(single)).toEqual([
    ["Erdgeschoss", "0.000", "3.000"],
    ["Neues Geschoss", "-3.000", "3.000"],
  ]);
  expect(marked(single)).toBe("Neues Geschoss");
  // A new start of the app for the second project.
  cleanup();

  const dialog = await openStoreys(backendWith(musterhaus({ upper: true })));
  expect(marked(dialog)).toBe("Obergeschoss");
  click(dialog, "Darunter einfügen");

  expect(rows(dialog)).toEqual([
    ["Obergeschoss", "3.000", "3.000"],
    ["Neues Geschoss", "0.000", "3.000"],
    ["Erdgeschoss", "-3.000", "3.000"],
  ]);
  expect(marked(dialog)).toBe("Neues Geschoss");
});

test("OK without a difference only closes the popup", async () => {
  const backend = backendWith(musterhaus({ upper: true }));
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);
  fireEvent.click(row(dialog, "Erdgeschoss"));

  click(dialog, "OK");

  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(changeStoreys).not.toHaveBeenCalled();
});

test("OK hands the list from bottom to top to changeStoreys; accepted, the popup closes and the new Storey gets its tab", async () => {
  const backend = backendWith(musterhaus({ upper: true }));
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);
  fireEvent.click(row(dialog, "Erdgeschoss"));
  click(dialog, "Darüber einfügen");

  click(dialog, "OK");

  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(changeStoreys).toHaveBeenCalledExactlyOnceWith([
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
    { id: null, name: "Neues Geschoss", elevation: 3, height: 3 },
    { id: "storey-001", name: "Obergeschoss", elevation: 6, height: 3 },
  ]);
  expect(tabs()).toEqual([
    "Grundriss Erdgeschoss · main",
    "Grundriss Neues Geschoss · main",
    "Grundriss Obergeschoss · main",
  ]);
});

test("after OK the tab that was shown stays shown, also with a new Storey below it", async () => {
  const backend = backendWith(musterhaus());
  const dialog = await openStoreys(backend);
  click(dialog, "Darunter einfügen");

  click(dialog, "OK");

  await waitFor(() => expect(tabs()).toEqual(["Grundriss Neues Geschoss · main", "Grundriss Erdgeschoss · main"]));
  expect(selectedCenterTab()).toHaveTextContent("Grundriss Erdgeschoss");
  expect(screen.getByRole("img", { name: "Grundriss Erdgeschoss" })).toBeInTheDocument();
});

test("with all tabs closed, a new Storey brings its tab open and active; the closed ones stay closed", async () => {
  await openMusterhaus(backendWith(musterhaus({ upper: true })));
  fireEvent.click(screen.getByRole("button", { name: "Grundriss Erdgeschoss · main schließen" }));
  fireEvent.click(screen.getByRole("button", { name: "Grundriss Obergeschoss · main schließen" }));
  fireEvent.click(screen.getByRole("button", { name: "3D · main schließen" }));
  expect(screen.getByText("Keine View geöffnet.")).toBeInTheDocument();
  const dialog = openStoreysAgain();
  click(dialog, "Darüber einfügen");

  click(dialog, "OK");

  // 3D stays closed as well: the only tab is the new floor plan.
  await waitFor(() =>
    expect(centerTabs().map((tab) => tab.textContent)).toEqual(["Grundriss Neues Geschoss · main"]),
  );
  expect(selectedCenterTab()).toHaveTextContent("Grundriss Neues Geschoss");
});

test("a blocked result keeps the popup open with the message and its list", async () => {
  const backend = backendWith(musterhaus());
  const message = "Die Geschosse wurden nicht geändert: Storey storey-002 must have a name that is not blank.";
  vi.spyOn(backend, "changeStoreys").mockImplementation(async () => {
    const state = await backend.projectState();
    if (state.status === "error") {
      throw new Error(state.error.message);
    }
    const blocked: ChangeResult = { status: "blocked", report: [], message, state: state.data, entries: [] };
    return { status: "ok", data: blocked };
  });
  const dialog = await openStoreys(backend);
  click(dialog, "Darüber einfügen");

  click(dialog, "OK");

  expect(await within(dialog).findByRole("alert")).toHaveTextContent(message);
  expect(screen.getByRole("dialog", { name: "Geschosse" })).toBe(dialog);
  expect(rows(dialog)).toEqual([
    ["Neues Geschoss", "3.000", "3.000"],
    ["Erdgeschoss", "0.000", "3.000"],
  ]);
  expect(tabs()).toEqual(["Grundriss Erdgeschoss · main"]);
});

test("„Abbrechen“ and Escape close the popup without a change", async () => {
  const backend = backendWith(musterhaus());
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);
  click(dialog, "Darüber einfügen");

  click(dialog, "Abbrechen");

  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  const again = openStoreysAgain();
  expect(rows(again)).toEqual([["Erdgeschoss", "0.000", "3.000"]]);
  click(again, "Darunter einfügen");
  // jsdom does not close a dialog on Escape; the browser closes it like this.
  act(() => (again as HTMLDialogElement).close());

  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(changeStoreys).not.toHaveBeenCalled();
  expect(tabs()).toEqual(["Grundriss Erdgeschoss · main"]);
});

test("renaming a Storey and typing a new elevation send them with changeStoreys, the elevation rounded to millimetres", async () => {
  const backend = backendWith(musterhaus({ upper: true }));
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);

  type(nameField(row(dialog, "Obergeschoss")), "Dachgeschoss");
  type(elevationField(row(dialog, "Dachgeschoss")), "3.2456");

  // Shown with three decimals, as it goes to the core; the Erdgeschoss grows with it.
  expect(rows(dialog)).toEqual([
    ["Dachgeschoss", "3.246", "3.000"],
    ["Erdgeschoss", "0.000", "3.246"],
  ]);
  click(dialog, "OK");

  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(changeStoreys).toHaveBeenCalledExactlyOnceWith([
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3.246 },
    { id: "storey-001", name: "Dachgeschoss", elevation: 3.246, height: 3 },
  ]);
  expect(tabs()).toEqual(["Grundriss Erdgeschoss · main", "Grundriss Dachgeschoss · main"]);
});

test("the name of a new row has the focus and is selected, so typing renames it at once", async () => {
  const backend = backendWith(musterhaus());
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);

  click(dialog, "Darüber einfügen");

  const field = nameField(row(dialog, "Neues Geschoss"));
  expect(field).toHaveFocus();
  expect([field.selectionStart, field.selectionEnd]).toEqual([0, "Neues Geschoss".length]);
  type(field, "Obergeschoss");
  click(dialog, "OK");
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(changeStoreys).toHaveBeenCalledExactlyOnceWith([
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
    { id: null, name: "Obergeschoss", elevation: 3, height: 3 },
  ]);
});

test("in a field of the popup, Strg+Z stays the field's own and Entf, Backspace and W are typing: none reaches the floor plan or the backend", async () => {
  // jsdom lays nothing out: the plan gets 800 × 600 px and shows wall-001 from (0, 0) to
  // (4, 0) in its middle, so the wall lies at (400, 300) px.
  const project = musterhaus({ upper: true });
  const backend = backendWith({
    ...project,
    scenes: [
      {
        storeyId: "storey-ground",
        parts: [],
        meshes: [mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })],
        walls: [],
        surfaces: [],
        ...MOCK_EMPTY_PLAN,
      },
      project.scenes[1],
    ],
  });
  await openMusterhaus(backend);
  const plan = screen.getByRole("img", { name: "Grundriss Erdgeschoss" });
  // A selected wall, which Entf in the floor plan would delete.
  fireEvent.click(plan, clientPoint(plan, { x: 2, y: 0 }, PLAN_CENTRE));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  const dialog = openStoreysAgain();
  const calls = spyOnEveryMethod(backend);

  for (const field of [
    nameField(row(dialog, "Erdgeschoss")),
    elevationField(row(dialog, "Erdgeschoss")),
    heightField(row(dialog, "Erdgeschoss")),
  ]) {
    fireEvent.focus(field);
    fireEvent.keyDown(field, { key: "z", ctrlKey: true });
    fireEvent.keyDown(field, { key: "Z", ctrlKey: true, shiftKey: true });
    fireEvent.keyDown(field, { key: "Delete" });
    fireEvent.keyDown(field, { key: "Backspace" });
    fireEvent.keyDown(field, { key: "w" });
  }

  expect(calls()).toEqual([]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  expect(toolButton("Wand")).toHaveAttribute("aria-pressed", "false");
});

test("an elevation that is no number marks its field and greys out OK and inserting until it is one again", async () => {
  const backend = backendWith(musterhaus({ upper: true }));
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);
  const field = elevationField(row(dialog, "Obergeschoss"));
  expect(field).toHaveAttribute("aria-invalid", "false");

  type(field, "3,5 m");

  expect(field).toHaveAttribute("aria-invalid", "true");
  expect(field).toHaveValue("3,5 m");
  expect(button(dialog, "OK")).toBeDisabled();
  expect(button(dialog, "Darüber einfügen")).toBeDisabled();
  expect(button(dialog, "Darunter einfügen")).toBeDisabled();
  // Enter in a field submits the form, as OK would.
  fireEvent.submit(field);
  expect(changeStoreys).not.toHaveBeenCalled();

  type(field, "3.5");

  expect(field).toHaveAttribute("aria-invalid", "false");
  expect(field).toHaveValue("3.500");
  expect(button(dialog, "OK")).toBeEnabled();
  expect(button(dialog, "Darüber einfügen")).toBeEnabled();
});

test("an elevation typed with a comma, as in German, counts like one with a point", async () => {
  const backend = backendWith(musterhaus({ upper: true }));
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);
  const field = elevationField(row(dialog, "Obergeschoss"));

  type(field, "3,25");

  expect(field).toHaveAttribute("aria-invalid", "false");
  expect(field).toHaveValue("3.250");
  click(dialog, "OK");

  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(changeStoreys).toHaveBeenCalledExactlyOnceWith([
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3.25 },
    { id: "storey-001", name: "Obergeschoss", elevation: 3.25, height: 3 },
  ]);
});

test("an elevation and a height take a sum in the length unit and show its result once left; „3 / 0“ counts as no number", async () => {
  const backend = backendWith(musterhaus({ upper: true }), { length: "cm", lengthDecimals: 1 });
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);
  const height = heightField(row(dialog, "Obergeschoss"));

  type(height, "3 / 0");

  expect(height).toHaveAttribute("aria-invalid", "true");
  expect(button(dialog, "OK")).toBeDisabled();

  type(elevationField(row(dialog, "Obergeschoss")), "300 + 2 × 12,5");
  type(height, "(300 − 24) / 2");

  expect(rows(dialog)).toEqual([
    ["Obergeschoss", "325.0", "138.0"],
    ["Erdgeschoss", "0.0", "325.0"],
  ]);
  click(dialog, "OK");

  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(changeStoreys).toHaveBeenCalledExactlyOnceWith([
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3.25 },
    { id: "storey-001", name: "Obergeschoss", elevation: 3.25, height: 1.38 },
  ]);
});

test("„Löschen“ removes the marked row and marks the one below; with the last Storey it is greyed out", async () => {
  const backend = backendWith(musterhaus({ upper: true }));
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);
  fireEvent.click(row(dialog, "Erdgeschoss"));
  click(dialog, "Darunter einfügen");
  fireEvent.click(row(dialog, "Obergeschoss"));

  click(dialog, "Löschen");

  expect(rows(dialog)).toEqual([
    ["Erdgeschoss", "0.000", "3.000"],
    ["Neues Geschoss", "-3.000", "3.000"],
  ]);
  expect(marked(dialog)).toBe("Erdgeschoss");
  click(dialog, "Löschen");
  expect(rows(dialog)).toEqual([["Neues Geschoss", "-3.000", "3.000"]]);
  expect(marked(dialog)).toBe("Neues Geschoss");
  expect(button(dialog, "Löschen")).toBeDisabled();
  expect(changeStoreys).not.toHaveBeenCalled();
});

test("OK after „Löschen“ sends the list without the row; accepted, the Storey's tab is gone", async () => {
  const backend = backendWith(musterhaus({ upper: true }));
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);
  expect(tabs()).toEqual(["Grundriss Erdgeschoss · main", "Grundriss Obergeschoss · main"]);

  click(dialog, "Löschen");
  click(dialog, "OK");

  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(changeStoreys).toHaveBeenCalledExactlyOnceWith([
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
  ]);
  expect(tabs()).toEqual(["Grundriss Erdgeschoss · main"]);
});

test("the tab of a deleted Storey that was closed does not come back", async () => {
  await openMusterhaus(backendWith(musterhaus({ upper: true })));
  fireEvent.click(screen.getByRole("button", { name: "Grundriss Obergeschoss · main schließen" }));
  const dialog = openStoreysAgain();

  click(dialog, "Löschen");
  click(dialog, "OK");

  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(tabs()).toEqual(["Grundriss Erdgeschoss · main"]);
  expect(selectedCenterTab()).toHaveTextContent("Grundriss Erdgeschoss");
});

test("deleting a Storey with a wall on it is blocked: the popup stays open with the message, and nothing is deleted", async () => {
  const project = musterhaus({ upper: true });
  const backend = backendWith({
    ...project,
    scenes: [
      project.scenes[0],
      {
        storeyId: "storey-001",
        parts: [],
        meshes: [mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 }, { elevation: 3 })],
        walls: [],
        surfaces: [],
        ...MOCK_EMPTY_PLAN,
      },
    ],
  });
  const dialog = await openStoreys(backend);

  click(dialog, "Löschen");
  click(dialog, "OK");

  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    "Die Geschosse wurden nicht geändert: baseStorey references missing Storey storey-001.",
  );
  expect(screen.getByRole("dialog", { name: "Geschosse" })).toBe(dialog);
  expect(rows(dialog)).toEqual([["Erdgeschoss", "0.000", "3.000"]]);
  expect(tabs()).toEqual(["Grundriss Erdgeschoss · main", "Grundriss Obergeschoss · main"]);
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.storeys.map((storey) => storey.id)).toEqual([
    "storey-ground",
    "storey-001",
  ]);
});

test("the column „Geschosshöhe“ shows the height of each Storey in metres with three decimals", async () => {
  const dialog = await openStoreys(backendWith(threeStoreys()));

  expect(within(dialog).getByRole("columnheader", { name: "Geschosshöhe (m)" })).toBeInTheDocument();
  expect(rows(dialog)).toEqual([
    ["Dachgeschoss", "6.000", "2.500"],
    ["Obergeschoss", "3.200", "2.800"],
    ["Erdgeschoss", "0.000", "3.200"],
  ]);
});

test("a new height of a Storey moves every Storey above by the difference while it is typed, before OK; OK sends the heights", async () => {
  const backend = backendWith(threeStoreys());
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);
  const field = heightField(row(dialog, "Erdgeschoss"));

  // Typed with a comma, the field not yet left.
  fireEvent.focus(field);
  fireEvent.change(field, { target: { value: "3,0" } });

  expect(rows(dialog)).toEqual([
    ["Dachgeschoss", "5.800", "2.500"],
    ["Obergeschoss", "3.000", "2.800"],
    ["Erdgeschoss", "0.000", "3,0"],
  ]);
  expect(changeStoreys).not.toHaveBeenCalled();
  fireEvent.blur(field);
  expect(field).toHaveValue("3.000");
  // The height of the top Storey is free: nothing moves.
  type(heightField(row(dialog, "Dachgeschoss")), "4.1234");
  expect(rows(dialog)).toEqual([
    ["Dachgeschoss", "5.800", "4.123"],
    ["Obergeschoss", "3.000", "2.800"],
    ["Erdgeschoss", "0.000", "3.000"],
  ]);

  click(dialog, "OK");

  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(changeStoreys).toHaveBeenCalledExactlyOnceWith([
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
    { id: "storey-001", name: "Obergeschoss", elevation: 3, height: 2.8 },
    { id: "storey-002", name: "Dachgeschoss", elevation: 5.8, height: 4.123 },
  ]);
});

test("a height that is no number greater than 0 marks its field, moves nothing and greys out OK", async () => {
  const backend = backendWith(threeStoreys());
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);

  for (const text of ["0", "-1", "drei"]) {
    const field = heightField(row(dialog, "Obergeschoss"));
    type(field, text);

    expect(field).toHaveAttribute("aria-invalid", "true");
    expect(rows(dialog)[0]).toEqual(["Dachgeschoss", "6.000", "2.500"]);
    expect(button(dialog, "OK")).toBeDisabled();
    expect(button(dialog, "Darüber einfügen")).toBeDisabled();
    fireEvent.submit(field);
  }
  expect(changeStoreys).not.toHaveBeenCalled();
});

test("a new elevation of a Storey changes the height of the one below, and the Storeys above keep their heights", async () => {
  const dialog = await openStoreys(backendWith(threeStoreys()));

  type(elevationField(row(dialog, "Obergeschoss")), "3.5");

  expect(rows(dialog)).toEqual([
    ["Dachgeschoss", "6.300", "2.500"],
    ["Obergeschoss", "3.500", "2.800"],
    ["Erdgeschoss", "0.000", "3.500"],
  ]);
});

test("„Darüber einfügen“ puts the new Storey at the marked one's elevation plus its height, with that height, and moves the Storeys above by it", async () => {
  const dialog = await openStoreys(backendWith(threeStoreys()));
  fireEvent.click(row(dialog, "Obergeschoss"));

  click(dialog, "Darüber einfügen");

  expect(rows(dialog)).toEqual([
    ["Dachgeschoss", "8.800", "2.500"],
    ["Neues Geschoss", "6.000", "2.800"],
    ["Obergeschoss", "3.200", "2.800"],
    ["Erdgeschoss", "0.000", "3.200"],
  ]);
  // Over the top Storey, with the top Storey's height.
  fireEvent.click(row(dialog, "Dachgeschoss"));
  click(dialog, "Darüber einfügen");
  expect(rows(dialog).slice(0, 2)).toEqual([
    ["Neues Geschoss", "11.300", "2.500"],
    ["Dachgeschoss", "8.800", "2.500"],
  ]);
});

test("„Darunter einfügen“ gives the new Storey the height of the one below and moves the Storeys below down by it", async () => {
  const backend = backendWith(threeStoreys());
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);
  fireEvent.click(row(dialog, "Obergeschoss"));

  click(dialog, "Darunter einfügen");

  expect(rows(dialog)).toEqual([
    ["Dachgeschoss", "6.000", "2.500"],
    ["Obergeschoss", "3.200", "2.800"],
    ["Neues Geschoss", "0.000", "3.200"],
    ["Erdgeschoss", "-3.200", "3.200"],
  ]);
  click(dialog, "OK");
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(changeStoreys).toHaveBeenCalledExactlyOnceWith([
    { id: "storey-ground", name: "Erdgeschoss", elevation: -3.2, height: 3.2 },
    { id: null, name: "Neues Geschoss", elevation: 0, height: 3.2 },
    { id: "storey-001", name: "Obergeschoss", elevation: 3.2, height: 2.8 },
    { id: "storey-002", name: "Dachgeschoss", elevation: 6, height: 2.5 },
  ]);
});

test("„Löschen“ between two Storeys gives the one below the distance to the one above as its height", async () => {
  const dialog = await openStoreys(backendWith(threeStoreys()));
  fireEvent.click(row(dialog, "Obergeschoss"));

  click(dialog, "Löschen");

  expect(rows(dialog)).toEqual([
    ["Dachgeschoss", "6.000", "2.500"],
    ["Erdgeschoss", "0.000", "6.000"],
  ]);
});

test("OK with a new height moves the walls of the Storeys above in the mock, as the core does", async () => {
  const project = threeStoreys();
  const backend = backendWith({
    ...project,
    scenes: [
      project.scenes[0],
      {
        storeyId: "storey-001",
        parts: [],
        meshes: [mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 }, { elevation: 3.2 })],
        walls: [],
        surfaces: [],
        ...MOCK_EMPTY_PLAN,
      },
      project.scenes[2],
    ],
  });
  const dialog = await openStoreys(backend);

  type(heightField(row(dialog, "Erdgeschoss")), "3.4");
  click(dialog, "OK");

  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  const state = await backend.projectState();
  if (state.status === "error") {
    throw new Error(state.error.message);
  }
  expect(state.data.storeys.map((storey) => [storey.elevation, storey.height])).toEqual([
    [0, 3.4],
    [3.4, 2.8],
    [6.2, 2.5],
  ]);
  const [wall] = await geometriesOf(backend, state.data.scenes[1].meshes);
  expect(Math.min(...heightsOf(wall))).toBeCloseTo(3.4, 6);
  expect(state.data.undo).toBe("Geschosse ändern");
});

test("the windows and doors of a Storey stay in their walls when „Geschosse ändern“ moves it, in the mock as in the core", async () => {
  const backend = backendWith(musterhaus({ upper: true }));
  await openMusterhaus(backend);
  await backend.createWall({
    baseStorey: "storey-001",
    start: [0, 0],
    end: [6, 0],
    parameters: [],
  });
  const opening = { hostRef: "wall-001", anchor: "center" as const, parameters: [] };
  await backend.createWindow({ ...opening, distance: 1.5, exteriorSide: "left" });
  await backend.createDoor({ ...opening, distance: 4, hingeSide: "left", swingSide: "right" });
  const openings = async () => {
    const state = await backend.projectState();
    if (state.status === "error") {
      throw new Error(state.error.message);
    }
    return state.data.scenes.map((scene) => scene.openings ?? []);
  };
  const before = await openings();
  expect(before.map((scene) => scene.length)).toEqual([0, 2]);

  const changed = await backend.changeStoreys([
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3.4 },
    { id: "storey-001", name: "Obergeschoss", elevation: 3.4, height: 3 },
  ]);

  expect(changed.status === "ok" && changed.data.status).toBe("accepted");
  // Their heights count from the floor of the wall, which moves along.
  expect(await openings()).toEqual(before);
});
