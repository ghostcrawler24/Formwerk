import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
// The entries the kernel supplies, which the mock has too.
import supplied from "../../crates/project-kernel/data/model-view-options.json";
import { viewportContent } from "../src/viewport";
import { choiceAtPlan } from "./planSupport";
import { chooseFromMenu } from "./shellButtons";

/*
 * Die Modellansichtsoptionen (#588) at Seam C: the choice „Modellansichtsoptionen“ at the floor
 * plan beside „Umbau-Filter“ lists the entries of the project, „Detailliert“ and „Übersicht“ to
 * begin with, and the menu „Attribute“ edits them. The choice at the floor plan of a Storey holds
 * for the session (a Saved View keeps its own, #593). What it
 * draws of a wall is the core's (Seam B): the walls of the mock have no layers and no hatches.
 * Windows and doors are drawn in detail or simplified (#589), like the core draws them
 * (`crates/geometry/tests/simplified_openings.rs`), and hit and snapped to alike.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.views = [
    { id: "view-001", viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
  ];
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
}

function optionsChoice(): HTMLElement {
  return choiceAtPlan("Modellansichtsoptionen");
}

/** The names the choice offers. */
function offered(): (string | null)[] {
  return within(optionsChoice())
    .getAllByRole("option")
    .map((option) => option.textContent);
}

async function openEditor(): Promise<HTMLElement> {
  await chooseFromMenu("Attribute", "Modellansichtsoptionen");
  const dialog = await screen.findByRole("dialog", { name: "Modellansichtsoptionen" });
  // The entry, not a stage of the same name in the form (#589).
  const entries = await within(dialog).findByRole("listbox", { name: "Einträge" });
  await within(entries).findByRole("option", { name: /Detailliert/ });
  return dialog;
}

test("the choice stands at the floor plan with „Detailliert“ chosen and holds another one", async () => {
  const backend = musterhausBackend();
  const choose = vi.spyOn(backend, "changeSavedView");
  await openPlan(backend);

  expect(offered()).toEqual(["Detailliert", "Übersicht"]);
  expect(optionsChoice()).toHaveDisplayValue("Detailliert");

  fireEvent.change(optionsChoice(), { target: { value: "model-view-options-002" } });
  await waitFor(() => expect(optionsChoice()).toHaveDisplayValue("Übersicht"));
  expect(choose).toHaveBeenLastCalledWith("view-001", [
    { setting: "combination", kind: "modelViewOptions", id: "model-view-options-002" },
  ]);
  // Nothing is written.
  const changes = await backend.workingChanges();
  expect(changes.status === "ok" && changes.data.entries).toEqual([]);

  await chooseFromMenu("Projekt", "Projekt schließen");
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(optionsChoice()).toHaveDisplayValue("Detailliert");
});

test("own options of the editor stand in the choice", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);

  const dialog = await openEditor();
  fireEvent.click(within(dialog).getByRole("button", { name: "Neu" }));
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "Rohbau" },
  });
  expect(within(dialog).getByRole("checkbox", { name: "Schraffuren" })).toBeChecked();
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Aufbauten" }), {
    target: { value: "core" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(offered()).toEqual(["Detailliert", "Übersicht", "Rohbau"]));
});

/** A line of the plan: its kind and its points, rounded to a micrometre. */
type Drawn = [string, number[][]];

/**
 * The lines of the component `entityId` in the scene of `backend`, which the floor plan of the
 * viewport draws one by one.
 */
async function linesOf(backend: MockBackendClient, entityId: string): Promise<Drawn[]> {
  const state = await backend.projectState();
  const scene = state.status === "ok" ? state.data.scenes[0] : undefined;
  const lines = (scene?.lines ?? []).filter((line) => line.entityId === entityId);
  const plan = screen.getByRole("img", { name: "Grundriss Erdgeschoss" });
  const drawn = (viewportContent(plan)?.plan?.lines ?? [])
    .filter((line) => line.entityId === entityId)
    .map(({ kind }) => kind);
  expect(drawn.sort()).toEqual(lines.map(({ kind }) => kind).sort());
  const round = (value: number) => Math.round(value * 1e6) / 1e6 + 0;
  return lines.map((line) => [line.kind, line.points.map(([x, y]) => [round(x), round(y)])]);
}

/** The closed rectangle from `x` to `x` and `y` to `y`, as an outline of an opening runs. */
function outline([x0, x1]: [number, number], [y0, y1]: [number, number]): number[][] {
  return [
    [x0, y0],
    [x0, y1],
    [x1, y1],
    [x1, y0],
    [x0, y0],
  ];
}

/** The same rectangle as a part of the frame runs. */
function part([x0, x1]: [number, number], [y0, y1]: [number, number]): number[][] {
  return [
    [x0, y0],
    [x1, y0],
    [x1, y1],
    [x0, y1],
    [x0, y0],
  ];
}

/** What a click hits and the tools snap to: the areas and data of the openings. */
async function hitAndSnapped(backend: MockBackendClient): Promise<unknown> {
  const state = await backend.projectState();
  const scene = state.status === "ok" ? state.data.scenes[0] : undefined;
  return { outlines: scene?.outlines, openings: scene?.openings };
}

/** `musterhausBackend` with a window, a door with one leaf and one with two in its wall. */
async function openPlanWithOpenings(): Promise<MockBackendClient> {
  const backend = musterhausBackend();
  await openPlan(backend);
  await backend.createWindow({
    hostRef: "wall-001",
    distance: 0.7,
    anchor: "center",
    exteriorSide: "left",
    parameters: [],
  });
  for (const [distance, doorKind] of [
    [2, "single"],
    [3.2, "double"],
  ] as const) {
    await backend.createDoor({
      hostRef: "wall-001",
      distance,
      anchor: "center",
      hingeSide: "left",
      swingSide: "left",
      parameters: [{ key: "doorKind", value: doorKind }],
    });
  }
  return backend;
}

async function choose(name: string): Promise<void> {
  const id = name === "Übersicht" ? "model-view-options-002" : "model-view-options-001";
  fireEvent.change(optionsChoice(), { target: { value: id } });
  await waitFor(() => expect(optionsChoice()).toHaveDisplayValue(name));
}

test("the plan draws windows and doors in detail or simplified, hit and snapped to alike", async () => {
  const backend = await openPlanWithOpenings();

  await choose("Übersicht");
  // The outline of the opening and one line for the glass, without frame.
  const across: [number, number] = [-0.12, 0.12];
  await waitFor(async () =>
    expect(await linesOf(backend, "window-001")).toEqual([
      ["view", outline([0.2, 1.2], across)],
      ["contour", [[0.2, 0], [1.2, 0]]],
    ]),
  );
  const single = await linesOf(backend, "door-001");
  const double = await linesOf(backend, "door-002");
  expect(single[0]).toEqual(["view", outline([1.5, 2.5], across)]);
  // The leaf opened by 90° from its hinge inside the frame, and its swing arc.
  expect(single.map(([kind]) => kind)).toEqual(["view", "symbol", "symbol"]);
  expect(single[1][1]).toEqual([[1.56, 0.05], [1.56, 0.93]]);
  expect(single[2][1][0]).toEqual([1.56, 0.93]);
  expect(single[2][1].at(-1)).toEqual([2.44, 0.05]);
  expect(double.map(([kind]) => kind)).toEqual(["view", "symbol", "symbol", "symbol", "symbol"]);
  expect(double[1][1]).toEqual([[2.76, 0.05], [2.76, 0.49]]);
  expect(double[3][1]).toEqual([[3.64, 0.05], [3.64, 0.49]]);
  const simplified = await hitAndSnapped(backend);

  await choose("Detailliert");
  // The cut jambs, the bottom of the frame seen from above and the cut glass.
  await waitFor(async () =>
    expect(await linesOf(backend, "window-001")).toEqual([
      ["contour", part([0.21, 0.28], [-0.035, 0.035])],
      ["contour", part([1.12, 1.19], [-0.035, 0.035])],
      ["view", part([0.28, 1.12], [-0.035, 0.035])],
      ["contour", part([0.28, 1.12], [-0.012, 0.012])],
    ]),
  );
  // The cut jambs instead of the outline, the same leaves and arcs.
  const jambs = (await linesOf(backend, "door-001")).slice(0, 2);
  expect(jambs).toEqual([
    ["contour", part([1.51, 1.56], [-0.05, 0.05])],
    ["contour", part([2.44, 2.49], [-0.05, 0.05])],
  ]);
  expect((await linesOf(backend, "door-001")).slice(2)).toEqual(single.slice(1));
  expect((await linesOf(backend, "door-002")).slice(2)).toEqual(double.slice(1));

  expect(await hitAndSnapped(backend)).toEqual(simplified);
});

test("the editor sets how windows and doors are drawn, each for itself", async () => {
  const backend = await openPlanWithOpenings();
  // The app shows the openings with the next state it is given.
  await choose("Übersicht");
  await choose("Detailliert");
  await waitFor(async () => expect(await linesOf(backend, "window-001")).toHaveLength(4));

  const dialog = await openEditor();
  const windows = within(dialog).getByRole("combobox", { name: "Fenster" });
  expect(windows).toHaveDisplayValue("Detailliert");
  expect(within(dialog).getByRole("combobox", { name: "Türen" })).toHaveDisplayValue("Detailliert");
  expect(
    within(windows)
      .getAllByRole("option")
      .map((option) => option.textContent),
  ).toEqual(["Detailliert", "Vereinfacht"]);
  fireEvent.change(windows, { target: { value: "simplified" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(async () => expect(await linesOf(backend, "window-001")).toHaveLength(2));
  expect(await linesOf(backend, "door-001")).toHaveLength(4);
});

test("the mock has the entries the backend supplies to a new project", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);

  const lists = await backend.cadAttributes();
  const list = lists.status === "ok" && lists.data.find(({ kind }) => kind === "modelViewOptions");

  expect(
    list &&
      list.entries.map(({ id, values }) => [
        id,
        Object.fromEntries(values.map(({ key, value }) => [key, value])),
      ]),
  ).toEqual(
    supplied.map(({ window, door, stair, ...entry }, index) => [
      `model-view-options-00${index + 1}`,
      // The stage of each kind stands in an object of its own in the file (#589).
      {
        ...entry,
        "window.display": window.display,
        "door.display": door.display,
        "stair.display": stair.display,
      },
    ]),
  );
});
