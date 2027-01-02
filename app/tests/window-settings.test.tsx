import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { SceneOpening } from "../src/backend/BackendClient";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  type MockBackendState,
} from "../src/backend/MockBackendClient";
import type { MockAttributeEntry } from "../src/backend/mock/Attributes";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, toolButton } from "./shellButtons";

// Ein Fenster wie die anderen Bauteile (#332): im Grundriss anklicken, mit Tab durchschalten,
// hervorgehoben sehen, per Doppelklick den gruppierten Einstellungsdialog öffnen, mehrere
// gemeinsam ändern, löschen (die Wand bleibt), Pipette und Spritze; ein Fenster auf einem
// gesperrten Layer wählt kein Klick, eines auf einem ausgeblendeten zeigt der Grundriss nicht.

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The middle of the view: the middle of wall-001. */
const CENTRE: Metres = { x: 3, y: 0 };

/** In the holes of window-001 and window-002, beside the axis of the wall. */
const ON_WINDOW_001: Metres = { x: 1, y: 0.05 };
const ON_WINDOW_002: Metres = { x: 3.5, y: 0.05 };
/** On the wall and window-003, which lies above the cut plane. */
const ON_WINDOW_003: Metres = { x: 5, y: 0.05 };

afterEach(() => {
  vi.restoreAllMocks();
});

/** A window of wall-001 `width` wide with its centre `centre` metres along it. */
function opening(
  entityId: string,
  centre: number,
  width: number,
  bottom: number,
  top: number,
): SceneOpening {
  return {
    entityId,
    hostId: "wall-001",
    kind: "window",
    centerDistance: centre,
    width,
    bottom,
    top,
    ends: [
      [centre - width / 2, 0],
      [centre + width / 2, 0],
    ],
    exteriorSide: "left",
    locked: false,
    aiAccess: "free",
  };
}

/**
 * The mock with Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (6, 0), with window-001
 * at 1 m (1.2 m wide) and window-002 at 3.5 m (1.0 m wide), from 0.90 m up to 2.15 m, cut by
 * the plane at 1.10 m, and window-003 at 5 m (1.2 m wide), from 1.50 m up to 2.50 m, above it.
 */
function musterhausBackend(state: Omit<MockBackendState, "folders"> = {}): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
  ]);
  project.scenes = [
    {
      ...scene,
      openings: [
        opening("window-001", 1, 1.2, 0.9, 2.15),
        opening("window-002", 3.5, 1, 0.9, 2.15),
        opening("window-003", 5, 1.2, 1.5, 2.5),
      ],
    },
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-04T09:30:00Z" }],
    ...state,
    folders: { [FOLDER]: { project } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Fenster");
  return plan;
}

function at(plan: HTMLElement, point: Metres) {
  return clientPoint(plan, point, CENTRE);
}

function moveTo(plan: HTMLElement, point: Metres): void {
  fireEvent.pointerMove(plan, { ...at(plan, point), pointerId: 1 });
}

function click(plan: HTMLElement, point: Metres, keys: { shiftKey?: boolean } = {}): void {
  moveTo(plan, point);
  fireEvent.click(plan, { ...at(plan, point), ...keys });
}

function highlighted(plan: HTMLElement): readonly string[] {
  return viewportContent(plan)?.highlightedIds ?? [];
}

/** The components the preview shows highlighted by stepping through with Tab. */
function stepped(plan: HTMLElement): string[] {
  return (viewportContent(plan)?.preview ?? [])
    .filter((shape): shape is Extract<PreviewShape, { kind: "outlines" }> => shape.kind === "outlines")
    .filter((shape) => shape.offset.x === 0 && shape.offset.y === 0)
    .flatMap((shape) => [...shape.entityIds]);
}

function command(label: string): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name: label });
}

async function settingsDialog(): Promise<HTMLElement> {
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  await within(dialog).findByRole("textbox", { name: "Breite (m)" });
  return dialog;
}

/** The openings of the Erdgeschoss as the backend has them now. */
async function openings(backend: MockBackendClient): Promise<readonly SceneOpening[]> {
  const state = await backend.projectState();
  if (state.status !== "ok") {
    throw new Error(state.error.message);
  }
  return state.data.scenes[0].openings ?? [];
}

test("a click in the hole of a window selects it and highlights it; Tab steps from the wall to a window above the cut plane", async () => {
  const plan = await openPlan(musterhausBackend());
  expect(viewportContent(plan)?.objectIds).toEqual([
    "wall-001",
    "window-001",
    "window-002",
    "window-003",
  ]);

  click(plan, ON_WINDOW_001);
  expect(highlighted(plan)).toEqual(["window-001"]);
  expect(screen.getByRole("contentinfo")).toHaveTextContent("window-001");

  moveTo(plan, ON_WINDOW_003);
  fireEvent.keyDown(document.body, { key: "Tab" });
  expect(stepped(plan)).toEqual(["window-003"]);
  fireEvent.click(plan, at(plan, ON_WINDOW_003));
  expect(highlighted(plan)).toEqual(["window-003"]);
});

test("a double click on a window opens its settings in the groups Lage, Eckfenster, Maße, Form, Höhe, Rahmen, Teilung, Verglasung, Fensterbank, Laibung, Darstellung and Allgemein; OK changes it", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  click(plan, ON_WINDOW_001);

  fireEvent.dblClick(plan, at(plan, ON_WINDOW_001));

  const dialog = await settingsDialog();
  expect(
    within(dialog)
      .getAllByRole("group")
      .map((group) => group.querySelector("legend")?.textContent),
  ).toEqual([
    // The type (#344).
    "Aufbau",
    "Lage",
    // The corner window (#441).
    "Eckfenster",
    "Maße",
    // The shape (#439).
    "Form",
    "Höhe",
    "Rahmen",
    "Teilung",
    "Verglasung",
    "Fensterbank",
    "Laibung",
    "Darstellung",
    "Allgemein",
  ]);
  const general = within(dialog).getByRole("group", { name: "Allgemein" });
  expect(within(general).getByRole("combobox", { name: "Umbau-Status" })).toHaveValue("new");
  expect(within(dialog).getByRole("combobox", { name: "Außenseite" })).toHaveValue("left");
  expect(within(dialog).getByRole("textbox", { name: "Breite (m)" })).toHaveValue("1.20");

  fireEvent.change(within(dialog).getByRole("textbox", { name: "Breite (m)" }), {
    target: { value: "1.1" },
  });
  fireEvent.change(within(general).getByRole("combobox", { name: "Umbau-Status" }), {
    target: { value: "existing" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(
    ["window-001"],
    expect.arrayContaining([
      { key: "width", value: 1.1 },
      { key: "renovationStatus", value: "existing" },
    ]),
  );
  expect((await openings(backend)).find(({ entityId }) => entityId === "window-001")?.width).toBe(
    1.1,
  );
  // The title of the action follows the state one effect later than the plan (`useAction`).
  await waitFor(() =>
    expect(command("Rückgängig")).toHaveAttribute(
      "title",
      "Rückgängig: Einstellungen ändern (Strg+Z)",
    ),
  );
});

test("the group Laibung of the settings sets the reveal of the window: splayed with a rebate, its wall's plan bends at the middle; a rebate as thick as the wall is refused", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  click(plan, ON_WINDOW_001);
  fireEvent.dblClick(plan, at(plan, ON_WINDOW_001));
  const dialog = await settingsDialog();
  const reveal = within(dialog).getByRole("group", { name: "Laibung" });
  expect(
    within(reveal)
      .getAllByRole("textbox")
      .map((field) => [field.getAttribute("aria-label"), (field as HTMLInputElement).value]),
  ).toEqual([
    ["Winkel innen (°)", "0.0"],
    ["Winkel außen (°)", "0.0"],
    ["Winkel Sturz (°)", "0.0"],
    ["Winkel Brüstung (°)", "0.0"],
    ["Anschlag (m)", "0.00"],
    ["Umgeschlagene Schicht", ""],
  ]);

  fireEvent.change(within(reveal).getByRole("textbox", { name: "Winkel außen (°)" }), {
    target: { value: "45" },
  });
  fireEvent.change(within(reveal).getByRole("textbox", { name: "Anschlag (m)" }), {
    target: { value: "0.02" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  const window001 = (await openings(backend)).find(({ entityId }) => entityId === "window-001");
  expect(window001?.reveal).toEqual({
    interiorAngle: 0,
    exteriorAngle: 45,
    headAngle: 0,
    sillAngle: 0,
    rebateDepth: 0.02,
    wrapLayer: null,
  });
  // The piece of the wall before window-001 (0.4 to 1.6) ends at the reveal: 0.02 into the
  // hole, bent at the axis, 45° outside to the left face.
  const state = await backend.projectState();
  if (state.status !== "ok") {
    throw new Error(state.error.message);
  }
  const before = state.data.scenes[0].outlines.find(
    ({ entityId, points }) => entityId === "wall-001" && points.some(([x]) => x === 0),
  );
  const [, left] = before?.points.reduce(
    ([low, high], [, y]) => [Math.min(low, y), Math.max(high, y)],
    [Infinity, -Infinity],
  ) ?? [0, 0];
  const xs = before?.points.filter(([x]) => x > 0).map(([x, y]) => [x, y]);
  expect(xs).toContainEqual([0.42, 0]);
  expect(xs?.some(([x, y]) => y === left && Math.abs(x - (0.42 - left)) < 1e-9)).toBe(true);

  click(plan, ON_WINDOW_001);
  fireEvent.dblClick(plan, at(plan, ON_WINDOW_001));
  const again = await settingsDialog();
  fireEvent.change(within(again).getByRole("textbox", { name: "Anschlag (m)" }), {
    target: { value: "0.5" },
  });
  fireEvent.click(within(again).getByRole("button", { name: "OK" }));
  expect(
    (await screen.findAllByText(/parameters\.reveal\.rebateDepth must be less than 0\.24/)).length,
  ).toBeGreaterThan(0);
  expect(
    (await openings(backend)).find(({ entityId }) => entityId === "window-001")?.reveal
      ?.rebateDepth,
  ).toBe(0.02);
});

test("the infobox of the selected window shows its fields; a new width goes to the core", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);

  click(plan, ON_WINDOW_001);

  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  const width = await within(infobox).findByRole("textbox", { name: "Breite" });
  expect(width).toHaveValue("1.20");
  expect(within(infobox).getByRole("textbox", { name: "Brüstungshöhe" })).toHaveValue("0.90");
  expect(within(infobox).getByRole("combobox", { name: "Umbau-Status" })).toHaveValue("new");
  fireEvent.change(width, { target: { value: "1.3" } });
  fireEvent.keyDown(width, { key: "Enter" });

  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["window-001"], [{ key: "width", value: 1.3 }]),
  );
});

test("the infobox takes each length the parameter list of the window allows, also 0 and less, and marks no valid one (#652)", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  click(plan, ON_WINDOW_001);
  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  const field = (name: string) => within(infobox).findByRole("textbox", { name });

  const offset = await field("Abstand zur Einbauposition");
  expect(offset).toHaveValue("0.00");
  expect(offset).toHaveAttribute("aria-invalid", "false");
  fireEvent.change(offset, { target: { value: "-0.05" } });
  expect(offset).toHaveAttribute("aria-invalid", "false");
  fireEvent.keyDown(offset, { key: "Enter" });
  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["window-001"], [{ key: "insetOffset", value: -0.05 }]),
  );

  // From 0 on, and more than 0.
  const gap = await field("Einbaufuge");
  fireEvent.change(gap, { target: { value: "0" } });
  expect(gap).toHaveAttribute("aria-invalid", "false");
  fireEvent.change(gap, { target: { value: "-0.01" } });
  expect(gap).toHaveAttribute("aria-invalid", "true");
  const width = await field("Breite");
  fireEvent.change(width, { target: { value: "0" } });
  expect(width).toHaveAttribute("aria-invalid", "true");
});

test("the group Höhe has reference and anchor; the head height shows only with the anchor at the top, and a new height then moves the bottom edge", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  click(plan, ON_WINDOW_001);
  fireEvent.dblClick(plan, at(plan, ON_WINDOW_001));

  const dialog = await settingsDialog();
  const height = within(dialog).getByRole("group", { name: "Höhe" });
  expect(within(height).getByRole("combobox", { name: "Bezug der Höhe" })).toHaveValue("wallBase");
  expect(within(height).getByRole("combobox", { name: "Anker der Höhe" })).toHaveValue("bottom");
  expect(within(height).getByRole("textbox", { name: "Brüstungshöhe (m)" })).toHaveValue("0.90");
  expect(within(height).queryByRole("textbox", { name: "Sturzhöhe (m)" })).toBeNull();

  fireEvent.change(within(height).getByRole("combobox", { name: "Anker der Höhe" }), {
    target: { value: "top" },
  });
  expect(within(height).queryByRole("textbox", { name: "Brüstungshöhe (m)" })).toBeNull();
  expect(within(height).getByRole("textbox", { name: "Sturzhöhe (m)" })).toHaveValue("2.15");

  fireEvent.change(within(dialog).getByRole("textbox", { name: "Höhe (m)" }), {
    target: { value: "1" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(
    ["window-001"],
    expect.arrayContaining([
      { key: "heightAnchor", value: "top" },
      { key: "height", value: 1 },
    ]),
  );
  const moved = (await openings(backend)).find(({ entityId }) => entityId === "window-001");
  expect([moved?.bottom, moved?.top]).toEqual([1.15, 2.15]);
});

test("two windows selected with Shift change together", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  click(plan, ON_WINDOW_001);
  click(plan, ON_WINDOW_002, { shiftKey: true });
  expect(highlighted(plan)).toEqual(["window-001", "window-002"]);

  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = await settingsDialog();
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Höhe (m)" }), {
    target: { value: "1.4" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["window-001", "window-002"], [
      { key: "height", value: 1.4 },
    ]),
  );
  await waitFor(async () =>
    expect(
      (await openings(backend))
        .filter(({ entityId }) => entityId !== "window-003")
        .map(({ top }) => top),
    ).toEqual([2.3, 2.3]),
  );
});

test("Entf deletes the selected window; the wall stays", async () => {
  const backend = musterhausBackend();
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const plan = await openPlan(backend);
  click(plan, ON_WINDOW_002);

  fireEvent.keyDown(document.body, { key: "Delete" });

  await waitFor(() => expect(deleteObjects).toHaveBeenCalledWith(["window-002"]));
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "window-001", "window-003"]),
  );
  expect(highlighted(plan)).toEqual([]);
});

test("Alt+Klick on a window takes its settings into the presets of „Fenster“; Strg+Alt+Klick gives them to another", async () => {
  const backend = musterhausBackend();
  const spray = vi.spyOn(backend, "sprayToolPresets");
  const plan = await openPlan(backend);

  fireEvent.click(plan, { ...at(plan, ON_WINDOW_001), altKey: true });

  await waitFor(() => expect(toolButton("Fenster")).toHaveAttribute("aria-pressed", "true"));
  const presets = await backend.toolPresets("window");
  expect(presets.status === "ok" ? presets.data : null).toEqual(
    expect.arrayContaining([
      { key: "width", value: 1.2 },
      { key: "sillHeight", value: 0.9 },
    ]),
  );

  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(toolButton("Auswahl")).toHaveAttribute("aria-pressed", "true"));
  fireEvent.click(plan, { ...at(plan, ON_WINDOW_002), altKey: true, ctrlKey: true });

  await waitFor(() => expect(spray).toHaveBeenCalledWith("window-002"));
  await waitFor(() =>
    expect(command("Rückgängig")).toHaveAttribute("title", "Rückgängig: Spritze (Strg+Z)"),
  );
  const window002 = (await openings(backend)).find(({ entityId }) => entityId === "window-002");
  expect(window002?.width).toBe(1.2);
});

/** „Wand“, which the windows of the mock lie on, and the hidden Layer „Fenster“. */
const LAYERS: MockAttributeEntry[] = [
  { id: "layer-001", values: { name: "Wand", visible: true } },
  { id: "layer-002", values: { name: "Fenster", visible: false } },
];

test("a window on a locked Layer is not selected by a click", async () => {
  const backend = musterhausBackend({
    attributes: { layer: [{ id: "layer-001", values: { name: "Wand", visible: true, locked: true } }] },
  });
  const plan = await openPlan(backend);
  expect(viewportContent(plan)?.objectIds).toContain("window-001");

  click(plan, ON_WINDOW_001);

  expect(highlighted(plan)).toEqual([]);
});

test("a window set on a hidden Layer does not show; its wall does", async () => {
  const backend = musterhausBackend({
    attributes: { layer: LAYERS },
    toolPresets: { window: { layerRef: "layer-002" } },
  });
  const createWindow = vi.spyOn(backend, "createWindow");
  const plan = await openPlan(backend);

  fireEvent.click(await findToolButton("Fenster"));
  click(plan, { x: 2.3, y: 0 });
  click(plan, { x: 2.3, y: 0.6 });

  await waitFor(() => expect(createWindow).toHaveBeenCalledOnce());
  expect(createWindow.mock.calls[0][0].parameters).toContainEqual({
    key: "layerRef",
    value: "layer-002",
  });
  await waitFor(() =>
    expect(command("Rückgängig")).toHaveAttribute("title", "Rückgängig: Fenster anlegen (Strg+Z)"),
  );
  expect((await openings(backend)).map(({ entityId }) => entityId)).toEqual([
    "window-001",
    "window-002",
    "window-003",
  ]);
  expect(viewportContent(plan)?.objectIds).toEqual([
    "wall-001",
    "window-001",
    "window-002",
    "window-003",
  ]);
});

// Das Eckfenster (#441) im Einstellungsdialog und in der Infobox des gewählten Fensters.

/** The middle of the view of the L: the middle of both walls. */
const CORNER_CENTRE: Metres = { x: 2, y: 1.5 };

/**
 * The mock with Musterhaus: wall-001 from (0, 0) to (4, 0) and wall-002 from (4, 0) to (4, 3),
 * their corner connected, and the corner window window-001 set through the tool, its own leg
 * from 3 to 4 m along wall-001, its second leg 1 m up wall-002.
 */
async function cornerWindowPlan(backend: MockBackendClient): Promise<HTMLElement> {
  const plan = await openPlan(backend);
  fireEvent.click(await findToolButton("Fenster"));
  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  const method = await within(infobox).findByRole("group", { name: "Methode" });
  fireEvent.click(within(method).getByRole("button", { name: "Eckfenster" }));
  const point = (x: number, y: number) => clientPoint(plan, { x, y }, CORNER_CENTRE);
  fireEvent.pointerMove(plan, { ...point(3.7, 0), pointerId: 1 });
  fireEvent.click(plan, point(3.7, 0));
  fireEvent.pointerMove(plan, { ...point(3.5, -0.6), pointerId: 1 });
  fireEvent.click(plan, point(3.5, -0.6));
  await waitFor(() => expect(command("Rückgängig")).toHaveAttribute("title", "Rückgängig: Fenster anlegen (Strg+Z)"));
  // Off with the tool, then the window is selected like another component.
  fireEvent.keyDown(document.body, { key: "Escape" });
  fireEvent.click(plan, point(3.5, 0.05));
  return plan;
}

function cornerBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    { entityId: "wall-002", start: { x: 4, y: 0 }, end: { x: 4, y: 3 } },
  ]);
  scene.walls[0].connections = { start: [], end: [{ wallId: "wall-002", end: "start" }] };
  scene.walls[1].connections = { start: [{ wallId: "wall-001", end: "end" }], end: [] };
  project.scenes = [scene];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-04T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

test("the infobox of a selected corner window shows both leg widths, the corner post and the division of the second leg; all glass goes to the core", async () => {
  const backend = cornerBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  await cornerWindowPlan(backend);

  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  expect(await within(infobox).findByRole("textbox", { name: "Breite" })).toHaveValue("1.00");
  expect(within(infobox).getByRole("textbox", { name: "Breite Schenkel Partnerwand" })).toHaveValue("1.00");
  expect(within(infobox).getByRole("textbox", { name: "Breite Eckpfosten" })).toHaveValue("0.10");
  expect(within(infobox).getByRole("combobox", { name: "Eckpfosten" })).toHaveValue("post");
  expect(within(infobox).getByRole("combobox", { name: "Teilung zweiter Schenkel" })).toHaveValue("none");

  fireEvent.change(within(infobox).getByRole("combobox", { name: "Eckpfosten" }), {
    target: { value: "glass" },
  });

  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["window-001"], [{ key: "corner.post", value: false }]),
  );
  await waitFor(() =>
    expect(within(infobox).queryByRole("textbox", { name: "Breite Eckpfosten" })).toBeNull(),
  );
});

test("the settings of a corner window have the group Eckfenster: its end, the second leg, the corner post and the division of the second leg; OK changes the leg", async () => {
  const backend = cornerBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await cornerWindowPlan(backend);

  fireEvent.dblClick(plan, clientPoint(plan, { x: 3.5, y: 0.05 }, CORNER_CENTRE));

  const dialog = await settingsDialog();
  const corner = within(dialog).getByRole("group", { name: "Eckfenster" });
  expect(within(corner).getByRole("checkbox", { name: "Eckfenster" })).toBeChecked();
  expect(within(corner).getByRole("combobox", { name: "Ecke am Wandende" })).toHaveValue("end");
  expect(within(corner).getByRole("textbox", { name: "Breite Schenkel Partnerwand (m)" })).toHaveValue("1.00");
  expect(within(corner).getByRole("checkbox", { name: "Eckpfosten" })).toBeChecked();
  expect(within(corner).getByRole("textbox", { name: "Breite Eckpfosten (m)" })).toHaveValue("0.10");
  expect(within(corner).getByRole("checkbox", { name: "Teilung zweiter Schenkel" })).not.toBeChecked();
  // The frame of the leg, 1 m wide, has its gap of 1 cm at the wall only, none at the corner (#648).
  expect(within(dialog).getByRole("textbox", { name: "Rahmenmaß Breite (m)" })).toHaveValue("0.99");

  fireEvent.change(within(corner).getByRole("textbox", { name: "Breite Schenkel Partnerwand (m)" }), {
    target: { value: "0.8" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(
    ["window-001"],
    expect.arrayContaining([{ key: "corner.legWidth", value: 0.8 }]),
  );
  const found = (await openings(backend)).find(({ entityId }) => entityId === "window-001");
  expect(found?.corner).toMatchObject({ legWidth: 0.8, legEnds: [[4, 0], [4, 0.8]] });
});

test("a corner window whose own leg no longer ends at the corner is refused with the message of the kernel", async () => {
  const backend = cornerBackend();
  const plan = await cornerWindowPlan(backend);
  fireEvent.dblClick(plan, clientPoint(plan, { x: 3.5, y: 0.05 }, CORNER_CENTRE));
  const dialog = await settingsDialog();

  fireEvent.change(within(dialog).getByRole("textbox", { name: "Breite (m)" }), {
    target: { value: "0.8" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  expect(
    (
      await screen.findAllByText(
        /window opening window-001 does not end at the corner of its wall wall-001 with wall-002 at 4/,
      )
    ).length,
  ).toBeGreaterThan(0);
  const found = (await openings(backend)).find(({ entityId }) => entityId === "window-001");
  expect(found?.width).toBe(1);
});
