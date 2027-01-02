import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, ProjectUnits } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { expectAskedAgain, expectNoOldValue } from "./lateValues";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The project Musterhaus with the walls wall-001 on y = 0 and wall-002 on y = 3, each 4 m
 * along x and 0.24 m thick, the axis in the middle, in the units `units` (m with two
 * decimals unless given). The plan of the Erdgeschoss shows wall-001 at y ≈ 522 px, wall-002
 * at y ≈ 78 px.
 */
function musterhaus(units: Partial<ProjectUnits> = {}): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.units = { ...project.units, ...units };
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  return project;
}

/**
 * On the walls, about 0.7 m left of their middles: no snap point (Fangpunkt) lies under the pointer,
 * so resting there keeps none in the track, which Escape would clear before the selection.
 */
const ON_WALL_001: Metres = { x: 1.325, y: 0 };
const ON_WALL_002: Metres = { x: 1.325, y: 3 };

/** The middle of the view in {@link musterhaus}: the middle of the walls. */
const CENTRE: Metres = { x: 2, y: 1.5 };

/** Where `point` lies on the screen in the plan of {@link musterhaus}. */
function at(plan: HTMLElement, point: Metres) {
  return clientPoint(plan, point, CENTRE);
}

function musterhausBackend(units: Partial<ProjectUnits> = {}): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus(units) } },
  });
}

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** The infobox in the topbar. */
function infobox(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
}

/** The field „Dicke“ of the infobox, once it is there. */
async function thicknessField(): Promise<HTMLInputElement> {
  return (await within(infobox()).findByRole("textbox", { name: "Dicke" })) as HTMLInputElement;
}

/** The command `label` in the topbar. */
function command(label: string): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name: label });
}

test("with exactly one selected wall the infobox shows its thickness and Reference Side, otherwise nothing", async () => {
  const plan = await openPlan(musterhausBackend());
  expect(within(infobox()).queryByRole("textbox")).toBeNull();

  fireEvent.click(plan, at(plan, ON_WALL_001));

  expect(await thicknessField()).toHaveValue("0.24");
  expect(within(infobox()).getAllByText("m")).toHaveLength(2);
  expect(await within(infobox()).findByText("Mitte")).toBeInTheDocument();
  expect(
    within(infobox()).getByRole("button", { name: "Bezugsseite weiterschalten" }),
  ).toBeInTheDocument();

  fireEvent.click(plan, { ...at(plan, ON_WALL_002), shiftKey: true });
  await waitFor(() => expect(within(infobox()).queryByRole("textbox")).toBeNull());
  expect(within(infobox()).queryByRole("button")).toBeNull();

  fireEvent.keyDown(document.body, { key: "Escape" });
  fireEvent.click(plan, at(plan, ON_WALL_002));
  expect(await thicknessField()).toHaveValue("0.24");
  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(within(infobox()).queryByRole("textbox")).toBeNull());
});

test("a thickness typed with a comma goes to the core on Enter, rounded to millimetres, once, as „Einstellungen ändern“, and Rückgängig shows the old one", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_001));
  const field = await thicknessField();

  fireEvent.change(field, { target: { value: "0,3004" } });
  fireEvent.keyDown(field, { key: "Enter" });
  fireEvent.blur(field);

  await waitFor(() => expect(field).toHaveValue("0.30"));
  expect(change).toHaveBeenCalledOnce();
  expect(change).toHaveBeenCalledWith(["wall-001"], [{ key: "thickness", value: 0.3 }]);
  await waitFor(() =>
    expect(command("Rückgängig")).toHaveAttribute(
      "title",
      "Rückgängig: Einstellungen ändern (Strg+Z)",
    ),
  );

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(field).toHaveValue("0.24"));

  fireEvent.change(field, { target: { value: "0.2456" } });
  fireEvent.blur(field);
  await waitFor(() =>
    expect(change).toHaveBeenLastCalledWith(["wall-001"], [{ key: "thickness", value: 0.246 }]),
  );
  await waitFor(() => expect(field).toHaveValue("0.25"));
});

test("the thickness is shown and typed in the units of the project, a sum included", async () => {
  const backend = musterhausBackend({ length: "cm", lengthDecimals: 1 });
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_001));
  const field = await thicknessField();
  expect(field).toHaveValue("24.0");
  expect(within(infobox()).getAllByText("cm")).toHaveLength(2);

  fireEvent.change(field, { target: { value: "30 + 6,5" } });
  fireEvent.keyDown(field, { key: "Enter" });

  await waitFor(() => expect(field).toHaveValue("36.5"));
  expect(change).toHaveBeenCalledWith(["wall-001"], [{ key: "thickness", value: 0.365 }]);
});

test("no number or no number greater than 0 marks the field and goes nowhere; Escape shows the value of the project", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_001));
  const field = await thicknessField();
  expect(field).toHaveAttribute("aria-invalid", "false");

  for (const text of ["abc", "0", "-0.2", "0,0004", ""]) {
    fireEvent.change(field, { target: { value: text } });
    expect(field).toHaveAttribute("aria-invalid", "true");
    fireEvent.keyDown(field, { key: "Enter" });
    fireEvent.blur(field);
  }
  expect(change).not.toHaveBeenCalled();
  expect(field).toHaveValue("");

  fireEvent.keyDown(field, { key: "Escape" });
  expect(field).toHaveValue("0.24");
  expect(field).toHaveAttribute("aria-invalid", "false");
  // Escape in the field leaves the selection alone.
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
});

test("Entf, Strg+Z, Space and Pos1 in the field are the field's, not the floor plan's", async () => {
  const backend = musterhausBackend();
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const undo = vi.spyOn(backend, "undo");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_001));
  const field = await thicknessField();

  fireEvent.keyDown(field, { key: "Delete" });
  fireEvent.keyDown(field, { key: "Backspace" });
  fireEvent.keyDown(field, { key: "z", ctrlKey: true });
  // Not prevented: the field types the space and moves the caret.
  expect(fireEvent.keyDown(field, { key: " " })).toBe(true);
  fireEvent.keyUp(field, { key: " " });
  expect(fireEvent.keyDown(field, { key: "Home" })).toBe(true);

  expect(deleteObjects).not.toHaveBeenCalled();
  expect(undo).not.toHaveBeenCalled();
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]);
});

test("a blocked thickness and an error of the backend show their message as a toast, and the field the value of the project", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const before = await backend.projectState();
  if (before.status !== "ok") {
    throw new Error(before.error.message);
  }
  const message =
    "Die Einstellungen wurden nicht geändert: wall wall-001 parameters.thickness is too large";
  vi.spyOn(backend, "changeObjectParameters")
    .mockResolvedValueOnce({
      status: "ok",
      data: { status: "blocked", report: [], message, state: before.data, entries: [] },
    })
    .mockResolvedValueOnce({ status: "error", error: { message: "no project is open" } });
  fireEvent.click(plan, at(plan, ON_WALL_001));
  const field = await thicknessField();

  fireEvent.change(field, { target: { value: "9" } });
  fireEvent.keyDown(field, { key: "Enter" });

  expect(await screen.findByRole("alert")).toHaveTextContent(message);
  await waitFor(() => expect(field).toHaveValue("0.24"));

  fireEvent.change(field, { target: { value: "8" } });
  fireEvent.blur(field);
  await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("no project is open"));
  await waitFor(() => expect(field).toHaveValue("0.24"));
});

test("the button of „Bezugsseite“ switches the selected wall in one change and shows the new side, also after Rückgängig", async () => {
  const backend = musterhausBackend();
  const switchReferenceSides = vi.spyOn(backend, "switchReferenceSides");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_002));
  await within(infobox()).findByText("Mitte");

  fireEvent.click(within(infobox()).getByRole("button", { name: "Bezugsseite weiterschalten" }));

  expect(await within(infobox()).findByText("Rechts")).toBeInTheDocument();
  expect(switchReferenceSides).toHaveBeenCalledOnce();
  expect(switchReferenceSides).toHaveBeenCalledWith(["wall-002"]);
  await waitFor(() =>
    expect(command("Rückgängig")).toHaveAttribute(
      "title",
      "Rückgängig: Bezugsseite ändern (Strg+Z)",
    ),
  );

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  expect(await within(infobox()).findByText("Mitte")).toBeInTheDocument();
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true, shiftKey: true });
  expect(await within(infobox()).findByText("Rechts")).toBeInTheDocument();
});

test("a wall with an Assembly shows its total thickness read-only, and the infobox follows a change in the settings dialog", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_001));
  expect(await thicknessField()).not.toHaveAttribute("readonly");

  // „Außenwand verputzt“ of the mock, 0.365 m in all.
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  fireEvent.change(await within(dialog).findByRole("combobox", { name: "Dicke oder Aufbau" }), {
    target: { value: "assembly" },
  });
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Aufbau" }), {
    target: { value: "assembly-001" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  change.mockClear();

  const field = await thicknessField();
  await waitFor(() => expect(field).toHaveAttribute("readonly"));
  expect(field).toHaveValue("0.37");
  expect(field).toHaveAccessibleDescription("Dicke aus dem Aufbau");
  fireEvent.change(field, { target: { value: "0.5" } });
  fireEvent.keyDown(field, { key: "Enter" });
  fireEvent.blur(field);
  expect(change).not.toHaveBeenCalled();
});

/** The field „Höhe“ of the infobox, once it is there. */
async function heightField(): Promise<HTMLInputElement> {
  return (await within(infobox()).findByRole("textbox", { name: "Höhe" })) as HTMLInputElement;
}

test("the infobox shows the height of the one selected wall between thickness and Reference Side; a new one goes to the core rounded, as „Einstellungen ändern“, and Rückgängig shows the old one", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_001));
  const field = await heightField();
  expect(field).toHaveValue("2.80");
  expect(field).not.toHaveAttribute("readonly");
  expect(
    within(infobox())
      .getAllByRole("textbox")
      .map((box) => box.getAttribute("aria-label")),
  ).toEqual(["Dicke", "Höhe"]);
  expect(
    field.compareDocumentPosition(
      within(infobox()).getByRole("button", { name: "Bezugsseite weiterschalten" }),
    ) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();

  fireEvent.change(field, { target: { value: "2,5004" } });
  fireEvent.keyDown(field, { key: "Enter" });
  fireEvent.blur(field);

  await waitFor(() => expect(field).toHaveValue("2.50"));
  expect(change).toHaveBeenCalledOnce();
  expect(change).toHaveBeenCalledWith(["wall-001"], [{ key: "height", value: 2.5 }]);
  await waitFor(() =>
    expect(command("Rückgängig")).toHaveAttribute(
      "title",
      "Rückgängig: Einstellungen ändern (Strg+Z)",
    ),
  );

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(field).toHaveValue("2.80"));

  fireEvent.click(plan, { ...at(plan, ON_WALL_002), shiftKey: true });
  await waitFor(() =>
    expect(within(infobox()).queryByRole("textbox", { name: "Höhe" })).toBeNull(),
  );
});

test("the height field marks no number, takes Escape back and shows a blocked height as a toast", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const before = await backend.projectState();
  if (before.status !== "ok") {
    throw new Error(before.error.message);
  }
  const message =
    "Die Einstellungen wurden nicht geändert: wall wall-001 parameters.height is too large";
  const change = vi.spyOn(backend, "changeObjectParameters").mockResolvedValueOnce({
    status: "ok",
    data: { status: "blocked", report: [], message, state: before.data, entries: [] },
  });
  fireEvent.click(plan, at(plan, ON_WALL_001));
  const field = await heightField();

  fireEvent.change(field, { target: { value: "0" } });
  expect(field).toHaveAttribute("aria-invalid", "true");
  fireEvent.keyDown(field, { key: "Enter" });
  expect(change).not.toHaveBeenCalled();
  fireEvent.keyDown(field, { key: "Escape" });
  expect(field).toHaveValue("2.80");
  expect(field).toHaveAttribute("aria-invalid", "false");

  fireEvent.change(field, { target: { value: "99" } });
  fireEvent.keyDown(field, { key: "Enter" });
  expect(await screen.findByRole("alert")).toHaveTextContent(message);
  expect(change).toHaveBeenCalledWith(["wall-001"], [{ key: "height", value: 99 }]);
  await waitFor(() => expect(field).toHaveValue("2.80"));
});

test("a wall with a Top Storey shows its height read-only", async () => {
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
  fireEvent.click(plan, at(plan, ON_WALL_001));
  expect(await heightField()).not.toHaveAttribute("readonly");

  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  fireEvent.change(await within(dialog).findByRole("combobox", { name: "Oberes Geschoss" }), {
    target: { value: "storey-upper" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  change.mockClear();

  const field = await heightField();
  await waitFor(() => expect(field).toHaveAttribute("readonly"));
  expect(field).toHaveValue("3.00");
  expect(field).toHaveAccessibleDescription("Höhe bis zum oberen Geschoss");
  fireEvent.change(field, { target: { value: "2.5" } });
  fireEvent.keyDown(field, { key: "Enter" });
  fireEvent.blur(field);
  expect(change).not.toHaveBeenCalled();
});

test("with „Wand“ on the infobox shows the values of the next wall without a selection; changed ones go into the presets, not into the project, and the next wall takes them", async () => {
  const backend = musterhausBackend();
  const saveToolPresets = vi.spyOn(backend, "saveToolPresets");
  const createWall = vi.spyOn(backend, "createWall");
  const changeObjectParameters = vi.spyOn(backend, "changeObjectParameters");
  const switchReferenceSides = vi.spyOn(backend, "switchReferenceSides");
  const plan = await openPlan(backend);
  fireEvent.click(await findToolButton("Wand"));

  const thickness = await thicknessField();
  const height = await heightField();
  expect(thickness).toHaveValue("0.24");
  expect(height).toHaveValue("2.80");
  expect(within(infobox()).getByText("Mitte")).toBeInTheDocument();

  fireEvent.change(thickness, { target: { value: "0" } });
  expect(thickness).toHaveAttribute("aria-invalid", "true");
  fireEvent.keyDown(thickness, { key: "Enter" });
  expect(saveToolPresets).not.toHaveBeenCalled();
  fireEvent.keyDown(thickness, { key: "Escape" });
  expect(thickness).toHaveValue("0.24");

  fireEvent.change(thickness, { target: { value: "0,3004" } });
  fireEvent.keyDown(thickness, { key: "Enter" });
  await waitFor(() => expect(thickness).toHaveValue("0.30"));
  fireEvent.change(height, { target: { value: "3" } });
  fireEvent.blur(height);
  await waitFor(() => expect(height).toHaveValue("3.00"));
  fireEvent.click(within(infobox()).getByRole("button", { name: "Bezugsseite weiterschalten" }));
  expect(await within(infobox()).findByText("Rechts")).toBeInTheDocument();

  expect(saveToolPresets.mock.calls).toEqual([
    ["wall", [{ key: "thickness", value: 0.3 }]],
    ["wall", [{ key: "height", value: 3 }]],
    ["wall", [{ key: "referenceSide", value: "right" }]],
  ]);
  expect(changeObjectParameters).not.toHaveBeenCalled();
  expect(switchReferenceSides).not.toHaveBeenCalled();
  expect(command("Rückgängig")).toBeDisabled();
  await waitFor(() =>
    expect(screen.getByRole("contentinfo")).toHaveTextContent("Dicke 0.30 m · Höhe 3.00 m"),
  );

  // From (0, 1.5) to (4, 1.5), between the two walls.
  fireEvent.click(plan, at(plan, { x: 0, y: 1.5 }));
  fireEvent.click(plan, at(plan, { x: 4, y: 1.5 }));

  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0].parameters).toEqual(
    expect.arrayContaining([
      { key: "thickness", value: 0.3 },
      { key: "height", value: 3 },
      { key: "referenceSide", value: "right" },
    ]),
  );
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
  // The values stay for the wall after.
  expect(thickness).toHaveValue("0.30");
});

test("with „Wand“ on, a preset the backend does not save shows its message as a toast, and the field the value of the presets", async () => {
  const backend = musterhausBackend();
  vi.spyOn(backend, "saveToolPresets").mockResolvedValueOnce({
    status: "error",
    error: { message: "Die Werkzeug-Voreinstellungen konnten nicht gespeichert werden." },
  });
  await openPlan(backend);
  fireEvent.click(await findToolButton("Wand"));
  const height = await heightField();

  fireEvent.change(height, { target: { value: "3" } });
  fireEvent.keyDown(height, { key: "Enter" });

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Die Werkzeug-Voreinstellungen konnten nicht gespeichert werden.",
  );
  await waitFor(() => expect(height).toHaveValue("2.80"));
});

test("with „Wand“ on and an Assembly and a Top Storey in the presets, the infobox offers the Assembly, shows its total thickness and the height read-only, and a new Assembly goes into the presets", async () => {
  const project = musterhaus();
  project.storeys = [
    ...project.storeys,
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
    toolPresets: {
      wall: { structure: "assembly", assemblyRef: "assembly-001", topStorey: "storey-upper" },
    },
  });
  const saveToolPresets = vi.spyOn(backend, "saveToolPresets");
  const createWall = vi.spyOn(backend, "createWall");
  const changeObjectParameters = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  fireEvent.click(await findToolButton("Wand"));

  const height = await heightField();
  expect(height).toHaveAttribute("readonly");
  expect(height).toHaveAccessibleDescription("Höhe bis zum oberen Geschoss");
  fireEvent.change(height, { target: { value: "2.5" } });
  fireEvent.keyDown(height, { key: "Enter" });
  expect(saveToolPresets).not.toHaveBeenCalled();

  const assembly = await assemblyField();
  expect(assembly).toHaveValue("assembly-001");
  // „Außenwand verputzt“, 0.365 m in all.
  const thickness = await thicknessField();
  await waitFor(() => expect(thickness).toHaveValue("0.37"));
  expect(thickness).toHaveAttribute("readonly");
  expect(thickness).toHaveAccessibleDescription("Dicke aus dem Aufbau");

  fireEvent.change(assembly, { target: { value: "assembly-002" } });

  await waitFor(() => expect(assembly).toHaveValue("assembly-002"));
  // „Innenwand“, 0.145 m in all.
  await waitFor(() => expect(thickness).toHaveValue("0.15"));
  expect(saveToolPresets.mock.calls).toEqual([
    ["wall", [{ key: "assemblyRef", value: "assembly-002" }]],
  ]);
  expect(changeObjectParameters).not.toHaveBeenCalled();
  expect(command("Rückgängig")).toBeDisabled();

  // From (0, 1.5) to (4, 1.5), between the two walls.
  fireEvent.click(plan, at(plan, { x: 0, y: 1.5 }));
  fireEvent.click(plan, at(plan, { x: 4, y: 1.5 }));
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0].parameters).toEqual(
    expect.arrayContaining([
      { key: "structure", value: "assembly" },
      { key: "assemblyRef", value: "assembly-002" },
    ]),
  );
});

test("with „Wand“ on, an Assembly the backend does not save shows its message as a toast, and the field the Assembly of the presets", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
    toolPresets: { wall: { structure: "assembly", assemblyRef: "assembly-001" } },
  });
  vi.spyOn(backend, "saveToolPresets").mockResolvedValueOnce({
    status: "error",
    error: { message: "Die Werkzeug-Voreinstellungen konnten nicht gespeichert werden." },
  });
  await openPlan(backend);
  fireEvent.click(await findToolButton("Wand"));
  const assembly = await assemblyField();

  fireEvent.change(assembly, { target: { value: "assembly-002" } });

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Die Werkzeug-Voreinstellungen konnten nicht gespeichert werden.",
  );
  await waitFor(() => expect(assembly).toHaveValue("assembly-001"));
});

/**
 * Gives the selected wall the Assembly `assembly` (of the mock: „Außenwand verputzt“
 * `assembly-001`, 0.365 m in all, or „Innenwand“ `assembly-002`, 0.145 m) with the settings
 * dialog.
 */
async function giveAssembly(assembly: string): Promise<void> {
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  fireEvent.change(await within(dialog).findByRole("combobox", { name: "Dicke oder Aufbau" }), {
    target: { value: "assembly" },
  });
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Aufbau" }), {
    target: { value: assembly },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
}

/** The field „Aufbau“ of the infobox, once it is there. */
async function assemblyField(): Promise<HTMLSelectElement> {
  return (await within(infobox()).findByRole("combobox", { name: "Aufbau" })) as HTMLSelectElement;
}

test("a wall with an Assembly offers the Assemblies of the project to choose; a new one goes to the core as „Einstellungen ändern“, into the wall, and Rückgängig takes it back", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_001));
  await thicknessField();
  expect(within(infobox()).queryByRole("combobox", { name: "Aufbau" })).toBeNull();

  await giveAssembly("assembly-001");
  const change = vi.spyOn(backend, "changeObjectParameters");
  const field = await assemblyField();
  expect(field).toHaveValue("assembly-001");
  expect(within(field).getAllByRole("option").map((option) => option.textContent)).toEqual([
    "Außenwand verputzt",
    "Innenwand",
  ]);
  expect(
    field.compareDocumentPosition(await thicknessField()) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();

  fireEvent.change(field, { target: { value: "assembly-002" } });

  await waitFor(() => expect(field).toHaveValue("assembly-002"));
  expect(change).toHaveBeenCalledOnce();
  expect(change).toHaveBeenCalledWith(
    ["wall-001"],
    [{ key: "assemblyRef", value: "assembly-002" }],
  );
  // „Innenwand“, 0.145 m in all.
  await waitFor(async () => expect(await thicknessField()).toHaveValue("0.15"));
  expect(await thicknessField()).toHaveAttribute("readonly");
  await waitFor(() =>
    expect(command("Rückgängig")).toHaveAttribute(
      "title",
      "Rückgängig: Einstellungen ändern (Strg+Z)",
    ),
  );
  const saved = await backend.objectParameters(["wall-001"]);
  expect(saved.status === "ok" && saved.data.find(({ key }) => key === "assemblyRef")?.value).toBe(
    "assembly-002",
  );

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(field).toHaveValue("assembly-001"));
});

test("an Assembly the core blocks shows its message as a toast, and the field the Assembly of the project", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_001));
  await thicknessField();
  await giveAssembly("assembly-001");
  const before = await backend.projectState();
  if (before.status !== "ok") {
    throw new Error(before.error.message);
  }
  const message =
    "Die Einstellungen wurden nicht geändert: wall wall-001 parameters.assemblyRef is unknown";
  vi.spyOn(backend, "changeObjectParameters").mockResolvedValueOnce({
    status: "ok",
    data: { status: "blocked", report: [], message, state: before.data, entries: [] },
  });
  const field = await assemblyField();

  fireEvent.change(field, { target: { value: "assembly-002" } });

  expect(await screen.findByRole("alert")).toHaveTextContent(message);
  await waitFor(() => expect(field).toHaveValue("assembly-001"));
  expect(await thicknessField()).toHaveValue("0.37");
});

/** The field with preview `label` of the infobox, once it is there. */
async function choiceField(label: string): Promise<HTMLSelectElement> {
  return (await within(infobox()).findByRole("combobox", { name: label })) as HTMLSelectElement;
}

test("a selected wall shows Konturstift and Oberfläche with previews, and a choice goes to the core into the wall (#479)", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_001));

  const pen = await choiceField("Konturstift");
  expect(pen).toHaveValue("1");
  const surface = await choiceField("Oberfläche");
  expect(surface).toHaveValue("");
  for (const label of ["Konturstift", "Oberfläche"]) {
    expect(
      within(infobox()).getByRole("button", { name: `${label} mit Vorschau wählen` }),
    ).toBeInTheDocument();
  }

  fireEvent.change(pen, { target: { value: "2" } });
  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["wall-001"], [{ key: "cutContourPen", value: 2 }]),
  );
  await waitFor(() => expect(pen).toHaveValue("2"));

  fireEvent.change(surface, { target: { value: "surface-002" } });
  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["wall-001"], [{ key: "surface", value: "surface-002" }]),
  );
  await waitFor(() => expect(surface).toHaveValue("surface-002"));
});

test("with „Seiten einzeln“ the field Oberfläche of a wall says so and is read only (#479)", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await backend.changeObjectParameters(["wall-001"], [
    { key: "separateSides", value: true },
    { key: "sideSurfaces.left", value: "surface-002" },
  ]);
  fireEvent.click(plan, at(plan, ON_WALL_001));

  const surface = await choiceField("Oberfläche");

  expect(surface).toBeDisabled();
  expect(within(surface).getByRole("option", { selected: true })).toHaveTextContent(
    "Seiten einzeln",
  );
});

test("after a choice the field of a wall keeps what was chosen until the new values are there, without the old one in between (#652)", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_001));
  const status = await choiceField("Umbau-Status");
  expect(status).toHaveValue("new");

  await expectNoOldValue(backend, status, "existing", () =>
    fireEvent.change(status, { target: { value: "existing" } }),
  );
});

test("the infobox of a wall, whose values the core could not give, shows them after the next state", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);

  await expectAskedAgain(
    backend,
    "wall-001",
    () => void fireEvent.click(plan, at(plan, ON_WALL_001)),
    infobox,
    "Umbau-Status",
  );
});
