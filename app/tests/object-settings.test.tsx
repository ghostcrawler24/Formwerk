import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ParameterDefinition, ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";
import { findToolButton, toolButton } from "./shellButtons";
import { type Metres, choiceAtPlan, clientPoint } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of the walls, (2, 1.5). */
const PLAN_CENTRE = { x: 2, y: 1.5 };

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * Musterhaus with wall-001 on y = 0, 0.24 m thick, and wall-002 on y = 3, 0.30 m thick,
 * each 4 m along x, the axis in the middle. The plan shows them at y ≈ 522 px and 78 px.
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      {
        entityId: "wall-002",
        start: { x: 0, y: 3 },
        end: { x: 4, y: 3 },
        measures: { thickness: 0.3 },
      },
    ]),
  ];
  return project;
}

const ON_WALL_001 = { x: 2, y: 0.0015 };
const ON_WALL_002 = { x: 2, y: 2.9985 };

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [
      {
        folder: FOLDER,
        name: "Musterhaus",
        lastOpened: "2026-10-18T09:30:00Z",
      },
    ],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", {
    name: "Grundriss Erdgeschoss",
  });
  await findToolButton("Wand");
  return plan;
}

/** Double-clicks `at` in `plan`, like the browser: two clicks, then the double click. */
function doubleClick(plan: HTMLElement, at: Metres): void {
  const point = clientPoint(plan, at, PLAN_CENTRE);
  fireEvent.click(plan, point);
  fireEvent.click(plan, point);
  fireEvent.dblClick(plan, point);
}

/** The settings dialog, once its fields are there. */
async function settingsDialog(): Promise<HTMLElement> {
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  await within(dialog).findByRole("textbox", { name: "Höhe (m)" });
  return dialog;
}

test("a double click on a wall opens its settings in groups, with only the fields that apply", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);

  doubleClick(plan, ON_WALL_001);

  const dialog = await settingsDialog();
  expect(
    within(dialog)
      .getAllByRole("group")
      .map((group) => group.querySelector("legend")?.textContent),
  ).toEqual(["Geometrie", "Geschosse", "Aufbau", "Darstellung", "Allgemein", "Oberflächen"]);
  expect(within(dialog).getByRole("textbox", { name: "Höhe (m)" })).toHaveValue("2.80");
  expect(within(dialog).getByRole("textbox", { name: "Dicke (m)" })).toHaveValue("0.24");
  expect(within(dialog).getByRole("combobox", { name: "Bezugsseite" })).toHaveValue("center");
  expect(within(dialog).getByRole("combobox", { name: "Layer" })).toHaveValue("layer-001");
  expect(within(dialog).queryByRole("combobox", { name: "Aufbau" })).toBeNull();
  // The click before the double click started no move of the wall.
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);

  fireEvent.change(within(dialog).getByRole("combobox", { name: "Dicke oder Aufbau" }), {
    target: { value: "assembly" },
  });

  expect(within(dialog).queryByRole("textbox", { name: "Dicke (m)" })).toBeNull();
  expect(within(dialog).queryByRole("combobox", { name: "Baustoff" })).toBeNull();
  expect(within(dialog).getByRole("combobox", { name: "Aufbau" })).toHaveValue("");
  expect(within(dialog).getByRole("button", { name: "OK" })).toBeDisabled();
});

test("OK sends only what was changed as one change, one Undo Step, and closes the dialog", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  doubleClick(plan, ON_WALL_001);
  const dialog = await settingsDialog();

  fireEvent.change(within(dialog).getByRole("textbox", { name: "Dicke (m)" }), {
    target: { value: "0,365" },
  });
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Bezugsseite" }), {
    target: { value: "left" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledOnce();
  expect(change).toHaveBeenCalledWith(
    ["wall-001"],
    [
      { key: "referenceSide", value: "left" },
      { key: "thickness", value: 0.365 },
    ],
  );
  expect(
    within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
  ).toHaveAttribute("title", "Rückgängig: Einstellungen ändern (Strg+Z)");
});

test("the layer boundary shows only with the Reference Side Schicht, the offset only with Frei, and the body stays where it is", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  doubleClick(plan, ON_WALL_001);
  const dialog = await settingsDialog();
  const side = within(dialog).getByRole("combobox", { name: "Bezugsseite" });
  const boundary = () => within(dialog).queryByRole("textbox", { name: "Schichtgrenze" });
  const offset = () => within(dialog).queryByRole("textbox", { name: "Abstand ab links (m)" });
  expect([boundary(), offset()]).toEqual([null, null]);

  fireEvent.change(side, { target: { value: "free" } });
  expect(boundary()).toBeNull();
  expect(offset()).toHaveValue("");

  fireEvent.change(within(dialog).getByRole("combobox", { name: "Dicke oder Aufbau" }), {
    target: { value: "assembly" },
  });
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Aufbau" }), {
    target: { value: "assembly-001" },
  });
  fireEvent.change(side, { target: { value: "layer" } });
  expect(offset()).toBeNull();
  fireEvent.change(boundary() as HTMLElement, { target: { value: "1" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(
    ["wall-001"],
    [
      { key: "referenceSide", value: "layer" },
      { key: "referenceLayerBoundary", value: 1 },
      { key: "structure", value: "assembly" },
      { key: "assemblyRef", value: "assembly-001" },
    ],
  );
  // „Außenwand verputzt“ of the mock: 0.015 plaster, then 0.3 and 0.05. Its left face stays
  // at y = 0.12, where the 0.24 m wall had it; the reference line is the boundary after the
  // first layer, 0.015 below it.
  expect(viewportContent(plan)?.referenceLines).toEqual([
    {
      entityId: "wall-001",
      ends: [
        { x: 0, y: 0.105 },
        { x: 4, y: 0.105 },
      ],
    },
  ]);
});

test("Strg+T opens the settings of the selection; values that differ are empty and stay unless changed", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);

  fireEvent.click(plan, clientPoint(plan, ON_WALL_001, PLAN_CENTRE));
  fireEvent.click(plan, { ...clientPoint(plan, ON_WALL_002, PLAN_CENTRE), shiftKey: true });
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });

  const dialog = await settingsDialog();
  const thickness = within(dialog).getByRole("textbox", { name: "Dicke (m)" });
  expect(thickness).toHaveValue("");
  expect(thickness).toHaveAttribute("placeholder", "verschieden");
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Höhe (m)" }), {
    target: { value: "3" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(["wall-001", "wall-002"], [{ key: "height", value: 3 }]);
});

test("Abbrechen and OK without a change send nothing, and shortcuts do not act while the dialog is open", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const plan = await openPlan(backend);
  doubleClick(plan, ON_WALL_001);
  let dialog = await settingsDialog();

  fireEvent.keyDown(document.body, { key: "Delete" });
  fireEvent.keyDown(document.body, { key: "w" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(deleteObjects).not.toHaveBeenCalled();
  expect(toolButton("Wand")).toHaveAttribute(
    "aria-pressed",
    "false",
  );

  doubleClick(plan, ON_WALL_001);
  dialog = await settingsDialog();
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).not.toHaveBeenCalled();
});

test("a height outside its bounds greys out OK, and a blocked change keeps the dialog open with the core's message", async () => {
  const backend = musterhausBackend();
  // The core blocks the change as if it got a height of zero.
  const change = backend.changeObjectParameters.bind(backend);
  vi.spyOn(backend, "changeObjectParameters").mockImplementationOnce((entityIds) =>
    change(entityIds, [{ key: "height", value: 0 }]),
  );
  const plan = await openPlan(backend);
  doubleClick(plan, ON_WALL_001);
  const dialog = await settingsDialog();
  const height = within(dialog).getByRole("textbox", { name: "Höhe (m)" });

  fireEvent.change(height, { target: { value: "0" } });
  expect(height).toHaveAttribute("aria-invalid", "true");
  expect(within(dialog).getByRole("button", { name: "OK" })).toBeDisabled();
  fireEvent.change(height, { target: { value: "3" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    "Die Einstellungen wurden nicht geändert: wall wall-001 parameters.height must be greater than zero.",
  );
  expect(screen.getByRole("dialog", { name: "Einstellungen" })).toBeInTheDocument();
});

test("with an upper Storey chosen the height gives way to the offset at the top, and „keines“ brings it back", async () => {
  const project = musterhaus();
  project.storeys = [
    ...project.storeys,
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  doubleClick(plan, ON_WALL_001);
  const dialog = await settingsDialog();

  const storeys = within(dialog).getByRole("group", { name: "Geschosse" });
  expect(within(storeys).getByRole("textbox", { name: "Versatz (m)" })).toHaveValue("0.00");
  const topStorey = within(storeys).getByRole("combobox", { name: "Oberes Geschoss" });
  expect(topStorey).toHaveValue("");
  expect(
    within(topStorey)
      .getAllByRole("option")
      .map((option) => option.textContent),
  ).toEqual(["keines", "Erdgeschoss", "Obergeschoss"]);
  expect(within(storeys).queryByRole("textbox", { name: "Versatz oben (m)" })).toBeNull();

  fireEvent.change(topStorey, { target: { value: "storey-upper" } });

  expect(within(dialog).queryByRole("textbox", { name: "Höhe (m)" })).toBeNull();
  fireEvent.change(topStorey, { target: { value: "" } });
  expect(within(dialog).getByRole("textbox", { name: "Höhe (m)" })).toHaveValue("2.80");
  expect(within(storeys).queryByRole("textbox", { name: "Versatz oben (m)" })).toBeNull();
  fireEvent.change(topStorey, { target: { value: "storey-upper" } });
  // The offsets are free to change after the Storey is chosen (#323).
  fireEvent.change(within(storeys).getByRole("textbox", { name: "Versatz oben (m)" }), {
    target: { value: "-0,2" },
  });
  fireEvent.change(within(storeys).getByRole("textbox", { name: "Versatz (m)" }), {
    target: { value: "-0.3" },
  });

  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(
    ["wall-001"],
    [
      { key: "baseOffset", value: -0.3 },
      { key: "topStorey", value: "storey-upper" },
      { key: "topOffset", value: -0.2 },
    ],
  );
});

test("choosing an upper Storey sets „Versatz“ and „Versatz oben“ to 0, which stay editable (#323)", async () => {
  const project = musterhaus();
  project.storeys = [
    ...project.storeys,
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  doubleClick(plan, ON_WALL_001);
  const dialog = await settingsDialog();
  const storeys = within(dialog).getByRole("group", { name: "Geschosse" });
  const baseOffset = within(storeys).getByRole("textbox", { name: "Versatz (m)" });
  fireEvent.change(baseOffset, { target: { value: "-0.3" } });

  fireEvent.change(within(storeys).getByRole("combobox", { name: "Oberes Geschoss" }), {
    target: { value: "storey-upper" },
  });

  expect(baseOffset).toHaveValue("0.00");
  const topOffset = within(storeys).getByRole("textbox", { name: "Versatz oben (m)" });
  expect(topOffset).toHaveValue("0.00");

  fireEvent.change(topOffset, { target: { value: "-0.2" } });
  expect(topOffset).toHaveValue("-0.2");
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(
    ["wall-001"],
    [
      { key: "topStorey", value: "storey-upper" },
      { key: "topOffset", value: -0.2 },
    ],
  );
});

test("in 3D a double click on a wall selects it and opens its settings", async () => {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
  const objectParameters = vi.spyOn(backend, "objectParameters");
  await openPlan(backend);
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  const view = await screen.findByRole("img", { name: "3D" });
  // The camera looks at the middle of the wall. That is a pixel of the 3D view, no point of the plan.
  const onWall = { clientX: 400, clientY: 300 };

  fireEvent.click(view, onWall);
  fireEvent.click(view, onWall);
  fireEvent.dblClick(view, onWall);

  await settingsDialog();
  expect(objectParameters).toHaveBeenCalledWith(["wall-001"]);
  expect(modelViewportContent(view)?.highlightedIds).toEqual(["wall-001"]);
});

test("the parameter list marks a field without a valid number and leaves out fields whose condition does not hold", async () => {
  const parameters: ParameterDefinition[] = [
    {
      key: "mode",
      label: "Art",
      group: "geometry",
      kind: "choice",
      attributeKind: null,
      options: [
        { value: "a", label: "A" },
        { value: "b", label: "B" },
      ],
      optional: false,
      min: null,
      max: null,
      condition: null,
      columns: [],
    },
    {
      key: "count",
      label: "Anzahl",
      group: "geometry",
      kind: "integer",
      attributeKind: null,
      options: [],
      optional: false,
      min: { value: 1, inclusive: true },
      max: null,
      condition: { key: "mode", values: ["b"], negated: false },
      columns: [],
    },
  ];
  // A component whose parameter list is not the wall's: the dialog is built from the list
  // alone.
  const backend = musterhausBackend();
  vi.spyOn(backend, "parameterList").mockResolvedValue({ status: "ok", data: parameters });
  vi.spyOn(backend, "objectParameters").mockResolvedValue({
    status: "ok",
    data: [
      { key: "mode", value: "a", varied: false },
      { key: "count", value: 2, varied: false },
    ],
  });
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  doubleClick(plan, ON_WALL_001);
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  const mode = await within(dialog).findByRole("combobox", { name: "Art" });
  expect(within(dialog).queryByRole("textbox", { name: "Anzahl" })).toBeNull();

  fireEvent.change(mode, { target: { value: "b" } });
  const count = within(dialog).getByRole("textbox", { name: "Anzahl" });
  expect(count).toHaveValue("2");
  fireEvent.change(count, { target: { value: "2,5" } });
  expect(count).toHaveAttribute("aria-invalid", "true");
  expect(within(dialog).getByRole("button", { name: "OK" })).toBeDisabled();

  fireEvent.change(count, { target: { value: "3" } });
  expect(count).not.toHaveAttribute("aria-invalid", "true");
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(
      ["wall-001"],
      [
        { key: "mode", value: "b" },
        { key: "count", value: 3 },
      ],
    ),
  );
});

test("the inclination is an angle field in Geometrie, 0 for an upright wall, below 90° either way", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  doubleClick(plan, ON_WALL_001);
  const dialog = await settingsDialog();
  const geometry = within(dialog)
    .getAllByRole("group")
    .find((group) => group.querySelector("legend")?.textContent === "Geometrie");
  const inclination = within(geometry as HTMLElement).getByRole("textbox", {
    name: "Neigung (°)",
  });
  expect(inclination).toHaveValue("0.0");

  fireEvent.change(inclination, { target: { value: "90" } });
  expect(inclination).toHaveAttribute("aria-invalid", "true");
  expect(within(dialog).getByRole("button", { name: "OK" })).toBeDisabled();
  fireEvent.change(inclination, { target: { value: "-12,5" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(["wall-001"], [{ key: "inclination", value: -12.5 }]);
});

test("a field takes a sum: „3,2 + 0,3“ as the height sends 3.5 m, and the dialog opened again shows the result", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  doubleClick(plan, ON_WALL_001);
  let dialog = await settingsDialog();
  const height = within(dialog).getByRole("textbox", { name: "Höhe (m)" });

  fireEvent.change(height, { target: { value: "3,2 + 0,3" } });
  expect(height).not.toHaveAttribute("aria-invalid", "true");
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledExactlyOnceWith(["wall-001"], [{ key: "height", value: 3.5 }]);
  doubleClick(plan, ON_WALL_001);
  dialog = await settingsDialog();
  expect(within(dialog).getByRole("textbox", { name: "Höhe (m)" })).toHaveValue("3.50");
});

test("a sum is read in the length unit of the project: „2400 + 100“ in mm gives 2.5 m", async () => {
  const project = musterhaus();
  project.units = { ...project.units, length: "mm", lengthDecimals: 0 };
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  doubleClick(plan, ON_WALL_001);
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });

  fireEvent.change(await within(dialog).findByRole("textbox", { name: "Höhe (mm)" }), {
    target: { value: "2400 + 100" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledExactlyOnceWith(["wall-001"], [{ key: "height", value: 2.5 }]);
});

test("a length sum is rounded to millimetres, an angle sum is not: „1/3“ sends 0.333 m and 1/3°", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  doubleClick(plan, ON_WALL_001);
  const dialog = await settingsDialog();

  fireEvent.change(within(dialog).getByRole("textbox", { name: "Dicke (m)" }), {
    target: { value: "1/3" },
  });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Neigung (°)" }), {
    target: { value: "1/3" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledExactlyOnceWith(
    ["wall-001"],
    expect.arrayContaining([
      { key: "thickness", value: 0.333 },
      { key: "inclination", value: 0.333333333 },
    ]),
  );
});

test("a sum takes brackets, point before line, signs and both decimal signs", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  const sums: [string, number][] = [
    ["(5 − 0,24) / 2", 2.38],
    ["1 + 2 * 3", 7],
    ["2 × 3 − 1.5 ÷ 3", 5.5],
    ["-(1 - 3,5)", 2.5],
    ["−1 + +4.2", 3.2],
    ["8 / 4 / 2", 1],
    ["2 - 1 - 0,5", 0.5],
    ["0,1 + 0.2", 0.3],
  ];

  for (const [typed, height] of sums) {
    doubleClick(plan, ON_WALL_001);
    const dialog = await settingsDialog();
    fireEvent.change(within(dialog).getByRole("textbox", { name: "Höhe (m)" }), {
      target: { value: typed },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(change).toHaveBeenLastCalledWith(["wall-001"], [{ key: "height", value: height }]);
  }
});

test("an incomplete sum, a division by 0 or text marks the field like a wrong value and sends nothing", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  doubleClick(plan, ON_WALL_001);
  const dialog = await settingsDialog();
  const height = within(dialog).getByRole("textbox", { name: "Höhe (m)" });

  for (const typed of ["3 +", "3 / 0", "drei", "(3 + 1", "3 + 1)", "3 3", "3,2,1", "3 m + 20 cm"]) {
    fireEvent.change(height, { target: { value: typed } });
    expect(height, typed).toHaveAttribute("aria-invalid", "true");
    expect(within(dialog).getByRole("button", { name: "OK" })).toBeDisabled();
  }
  fireEvent.submit(height);

  expect(change).not.toHaveBeenCalled();
  expect(screen.getByRole("dialog", { name: "Einstellungen" })).toBeInTheDocument();
});

test("the group Oberflächen has a field per side, außen on the reference line, empty for the material (#187)", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  doubleClick(plan, ON_WALL_001);
  const dialog = await settingsDialog();
  const surfaces = () => within(dialog).getByRole("group", { name: "Oberflächen" });
  const fields = () =>
    within(surfaces())
      .getAllByRole("combobox")
      .map((field) => [field.getAttribute("aria-label"), (field as HTMLSelectElement).value]);
  // The sides one by one (#196).
  fireEvent.click(within(surfaces()).getByRole("checkbox", { name: "Seiten einzeln" }));

  // Reference Side centre: the reference line counts as the left side's.
  expect(fields()).toEqual([
    ["Außen", ""],
    ["Innen", ""],
    ["Anfang", ""],
    ["Ende", ""],
    ["Oben", ""],
    ["Unten", ""],
  ]);
  expect(
    within(within(surfaces()).getByRole("combobox", { name: "Außen" }))
      .getAllByRole("option")
      .map((option) => option.textContent),
  ).toEqual(["–", "Beton", "Mauerwerk"]);
  fireEvent.change(within(surfaces()).getByRole("combobox", { name: "Außen" }), {
    target: { value: "surface-002" },
  });

  fireEvent.change(within(dialog).getByRole("combobox", { name: "Bezugsseite" }), {
    target: { value: "right" },
  });

  // With the reference line on the right side, the left one chosen above is inside.
  expect(fields()).toEqual([
    ["Außen", ""],
    ["Innen", "surface-002"],
    ["Anfang", ""],
    ["Ende", ""],
    ["Oben", ""],
    ["Unten", ""],
  ]);
  fireEvent.change(within(surfaces()).getByRole("combobox", { name: "Außen" }), {
    target: { value: "surface-001" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(
    ["wall-001"],
    [
      { key: "referenceSide", value: "right" },
      { key: "separateSides", value: true },
      { key: "sideSurfaces.left", value: "surface-002" },
      { key: "sideSurfaces.right", value: "surface-001" },
    ],
  );
  doubleClick(plan, ON_WALL_001);
  const reopened = await settingsDialog();
  expect(
    within(within(reopened).getByRole("group", { name: "Oberflächen" }))
      .getAllByRole("combobox")
      .map((field) => [field.getAttribute("aria-label"), (field as HTMLSelectElement).value])
      .slice(0, 2),
  ).toEqual([
    ["Außen", "surface-001"],
    ["Innen", "surface-002"],
  ]);
});

test("the group Oberflächen sets one Surface for all sides, and „Seiten einzeln“ fills the sides with it and back (#196)", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  doubleClick(plan, ON_WALL_001);
  let dialog = await settingsDialog();
  const surfaces = () => within(dialog).getByRole("group", { name: "Oberflächen" });
  const fields = () =>
    within(surfaces())
      .getAllByRole("combobox")
      .map((field) => [field.getAttribute("aria-label"), (field as HTMLSelectElement).value]);
  const separate = () =>
    within(surfaces()).getByRole("checkbox", { name: "Seiten einzeln" }) as HTMLInputElement;

  // At first all sides are alike: only „Alle Seiten“, empty for the material.
  expect(fields()).toEqual([["Alle Seiten", ""]]);
  expect(separate().checked).toBe(false);
  fireEvent.change(within(surfaces()).getByRole("combobox", { name: "Alle Seiten" }), {
    target: { value: "surface-002" },
  });

  fireEvent.click(separate());

  // Switched on, the sides start with the common Surface.
  expect(fields()).toEqual([
    ["Außen", "surface-002"],
    ["Innen", "surface-002"],
    ["Anfang", "surface-002"],
    ["Ende", "surface-002"],
    ["Oben", "surface-002"],
    ["Unten", "surface-002"],
  ]);
  fireEvent.change(within(surfaces()).getByRole("combobox", { name: "Außen" }), {
    target: { value: "surface-001" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenLastCalledWith(
    ["wall-001"],
    [
      { key: "separateSides", value: true },
      { key: "sideSurfaces.left", value: "surface-001" },
      { key: "sideSurfaces.right", value: "surface-002" },
      { key: "sideSurfaces.start", value: "surface-002" },
      { key: "sideSurfaces.end", value: "surface-002" },
      { key: "sideSurfaces.top", value: "surface-002" },
      { key: "sideSurfaces.bottom", value: "surface-002" },
    ],
  );
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", "Rückgängig: Einstellungen ändern (Strg+Z)"),
  );

  doubleClick(plan, ON_WALL_001);
  dialog = await settingsDialog();
  expect(separate().checked).toBe(true);
  expect(fields()[0]).toEqual(["Außen", "surface-001"]);

  // Switched back without a question: „Alle Seiten“ holds, the sides go.
  fireEvent.click(separate());
  expect(fields()).toEqual([["Alle Seiten", ""]]);
  fireEvent.change(within(surfaces()).getByRole("combobox", { name: "Alle Seiten" }), {
    target: { value: "surface-001" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenLastCalledWith(
    ["wall-001"],
    [
      { key: "surface", value: "surface-001" },
      { key: "separateSides", value: false },
    ],
  );
  doubleClick(plan, ON_WALL_001);
  dialog = await settingsDialog();
  expect(separate().checked).toBe(false);
  expect(fields()).toEqual([["Alle Seiten", "surface-001"]]);
});

test("the description stands under Allgemein: a text typed in is sent, shown when opened again, and emptied it goes (#283)", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  doubleClick(plan, ON_WALL_001);
  const dialog = await settingsDialog();
  const general = within(dialog)
    .getAllByRole("group")
    .find((group) => group.querySelector("legend")?.textContent === "Allgemein")!;
  const description = within(general).getByRole("textbox", { name: "Beschreibung" });
  expect(description).toHaveValue("");

  fireEvent.change(description, { target: { value: "Aussenwand Süd, tragend" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(
    ["wall-001"],
    [{ key: "description", value: "Aussenwand Süd, tragend" }],
  );
  doubleClick(plan, ON_WALL_001);
  const again = await settingsDialog();
  const shown = within(again).getByRole("textbox", { name: "Beschreibung" });
  expect(shown).toHaveValue("Aussenwand Süd, tragend");

  fireEvent.change(shown, { target: { value: "" } });
  fireEvent.click(within(again).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenLastCalledWith(["wall-001"], [{ key: "description", value: null }]);
  const values = await backend.objectParameters(["wall-001"]);
  expect(
    values.status === "ok" ? values.data.find(({ key }) => key === "description") : undefined,
  ).toEqual({ key: "description", value: null, varied: false });
});

test("a description of more than 500 characters is blocked with the core's message (#283)", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);

  const result = await backend.changeObjectParameters(
    ["wall-001"],
    [{ key: "description", value: "ä".repeat(501) }],
  );

  expect(result.status === "ok" ? result.data.message : result.error.message).toBe(
    "Die Einstellungen wurden nicht geändert: wall wall-001 description must be a text of at most 500 characters.",
  );
});

test("what is typed stays when the project changes meanwhile", async () => {
  const plan = await openPlan(musterhausBackend());
  doubleClick(plan, ON_WALL_001);
  const dialog = await settingsDialog();
  const thickness = () => within(dialog).getByRole("textbox", { name: "Dicke (m)" });
  fireEvent.change(thickness(), { target: { value: "0,365" } });

  fireEvent.change(choiceAtPlan("Umbau-Filter"), { target: { value: "renovation-filter-002" } });
  await waitFor(() => expect(choiceAtPlan("Umbau-Filter")).toHaveDisplayValue("Neu und Bestand"));
  await act(async () => {});

  expect(thickness()).toHaveValue("0,365");
});
