import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, SceneOpening } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, toolButton, showOtherPanels } from "./shellButtons";

/*
 * Der Markierungsbereich begrenzt das Bearbeiten (#473): Verschieben (auch mit Kopie über
 * Strg), Kopieren und Ausschneiden wirken nur auf die gewählten Bauteile, die ihn berühren.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of the walls, (2, 1.5). */
const PLAN_CENTRE: Metres = { x: 2, y: 1.5 };

/** Points on the body of wall-001 and wall-002, beside their axes and off their middles. */
const ON_WALL_001: Metres = { x: 1.6, y: -0.039 };
const ON_WALL_002: Metres = { x: 1.6, y: 3.039 };

/** Points in the openings of window-001 and window-002, off their middles. */
const ON_WINDOW_001: Metres = { x: 0.9, y: 0.05 };
const ON_WINDOW_002: Metres = { x: 0.9, y: 3.05 };

/** Where a move started on {@link ON_WALL_001} or {@link ON_WALL_002} ends. */
const TARGET: Metres = { x: 2.3, y: 0.8 };

/** Corners of a rectangle across the middle of wall-001 alone. */
const ACROSS_WALL_001: readonly Metres[] = [
  { x: 1.325, y: 0.285 },
  { x: 2.675, y: -0.255 },
];

const OUTSIDE = "Keines der gewählten Bauteile liegt im Markierungsbereich.";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * Musterhaus with wall-001 on y = 0 and wall-002 on y = 3 in the Erdgeschoss, each 4 m along
 * x, and wall-003 above wall-001 in the Obergeschoss; with `windows`, window-001 in wall-001
 * and window-002 in wall-002, both 1 m wide with their centre at 1.2 m.
 */
function musterhaus({ windows = false } = {}): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    ...project.storeys,
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  const ground = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
  ]);
  const window = (entityId: string, hostId: string, y: number): SceneOpening => ({
    entityId,
    hostId,
    kind: "window",
    centerDistance: 1.2,
    width: 1,
    bottom: 0.9,
    top: 2.15,
    ends: [
      [0.7, y],
      [1.7, y],
    ],
    exteriorSide: "left",
    locked: false,
    aiAccess: "free",
  });
  project.scenes = [
    windows
      ? {
          ...ground,
          openings: [window("window-001", "wall-001", 0), window("window-002", "wall-002", 3)],
        }
      : ground,
    mockStoreyScene("storey-upper", [
      { entityId: "wall-003", start: { x: 0, y: 0 }, end: { x: 4, y: 0 }, measures: { elevation: 3 } },
    ]),
  ];
  return project;
}

function musterhausBackend(options?: { windows?: boolean }): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-12-01T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus(options) } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  await showOtherPanels();
  return plan;
}

/** Moves the pointer to `metres` in `plan` and clicks there. */
function click(plan: HTMLElement, metres: Metres, keys: { shiftKey?: boolean } = {}): void {
  const point = clientPoint(plan, metres, PLAN_CENTRE);
  fireEvent.pointerMove(plan, { pointerId: 1, ...point });
  fireEvent.click(plan, { button: 0, ...point, ...keys });
}

/** Draws the Markierungsbereich across wall-001 with `scope`, back with „Auswahl“. */
async function markWall001(plan: HTMLElement, scope?: "allStoreys"): Promise<void> {
  fireEvent.click(toolButton("Markierungsbereich"));
  if (scope !== undefined) {
    const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
    fireEvent.change(await within(infobox).findByRole("combobox", { name: "Geltung" }), {
      target: { value: scope },
    });
  }
  for (const corner of ACROSS_WALL_001) {
    click(plan, corner);
  }
  fireEvent.click(toolButton("Auswahl"));
}

/** Selects the components at both points with clicks, the second with Shift. */
function selectBoth(plan: HTMLElement, first = ON_WALL_002, second = ON_WALL_001): void {
  click(plan, first);
  click(plan, second, { shiftKey: true });
}

function ctrl(key: string): void {
  fireEvent.keyDown(document.body, { key, ctrlKey: true });
}

/** Strg pressed once and let go. */
function tapCtrl(): void {
  fireEvent.keyDown(document.body, { key: "Control", ctrlKey: true });
  fireEvent.keyUp(document.body, { key: "Control" });
}

/** The highlighted IDs of `plan`, sorted. */
function highlighted(plan: HTMLElement): string[] {
  return [...(viewportContent(plan)?.highlightedIds ?? [])].sort();
}

function statusbar(): HTMLElement {
  return screen.getByRole("contentinfo");
}

test("with a Markierungsbereich, Verschieben moves only the selected walls in it; the selection stays", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  await markWall001(plan);
  selectBoth(plan);

  click(plan, ON_WALL_001);
  click(plan, TARGET);

  expect(moveObjects).toHaveBeenCalledExactlyOnceWith(["wall-001"], expect.any(Array));
  expect(highlighted(plan)).toEqual(["wall-001", "wall-002"]);
});

test("Verschieben with Strg copies only the selected walls in the Markierungsbereich", async () => {
  const backend = musterhausBackend();
  const transformObjects = vi.spyOn(backend, "transformObjects");
  const plan = await openPlan(backend);
  await markWall001(plan);
  selectBoth(plan);

  click(plan, ON_WALL_001);
  tapCtrl();
  click(plan, TARGET);

  expect(transformObjects).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ entityIds: ["wall-001"], copies: 1 }),
  );
});

test("Strg+C and „Kopieren“ of the context menu copy only the selected walls in the Markierungsbereich", async () => {
  const backend = musterhausBackend();
  const copyToClipboard = vi.spyOn(backend, "copyToClipboard");
  const plan = await openPlan(backend);
  await markWall001(plan);
  selectBoth(plan);

  ctrl("c");
  await waitFor(() => expect(copyToClipboard).toHaveBeenCalledExactlyOnceWith(["wall-001"]));
  expect(highlighted(plan)).toEqual(["wall-001", "wall-002"]);

  copyToClipboard.mockClear();
  fireEvent.contextMenu(plan, { button: 2, ...clientPoint(plan, ON_WALL_002, PLAN_CENTRE) });
  const menu = await screen.findByRole("menu");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Kopieren" }));
  await waitFor(() => expect(copyToClipboard).toHaveBeenCalledExactlyOnceWith(["wall-001"]));
});

test("Strg+X cuts only the selected walls in the Markierungsbereich, also with „alle Geschosse“; the others stay selected", async () => {
  const backend = musterhausBackend();
  const copyToClipboard = vi.spyOn(backend, "copyToClipboard");
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const plan = await openPlan(backend);
  await markWall001(plan, "allStoreys");
  selectBoth(plan);

  ctrl("x");

  await waitFor(() => expect(highlighted(plan)).toEqual(["wall-002"]));
  expect(copyToClipboard).toHaveBeenCalledExactlyOnceWith(["wall-001"]);
  expect(deleteObjects).toHaveBeenCalledExactlyOnceWith(["wall-001"]);
});

test("with no selected component in the Markierungsbereich, Verschieben, Strg+C and Strg+X call nothing and the hint text says why, under another tool too", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const copyToClipboard = vi.spyOn(backend, "copyToClipboard");
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const plan = await openPlan(backend);
  await markWall001(plan);
  click(plan, ON_WALL_002);
  expect(statusbar()).not.toHaveTextContent(OUTSIDE);

  click(plan, ON_WALL_002);
  expect(statusbar()).toHaveTextContent(OUTSIDE);
  expect(statusbar()).not.toHaveTextContent("Zielpunkt klicken");
  click(plan, TARGET);
  expect(moveObjects).not.toHaveBeenCalled();

  // The next selection ends the hint.
  click(plan, ON_WALL_002);
  ctrl("c");
  expect(statusbar()).toHaveTextContent(OUTSIDE);
  click(plan, ON_WALL_001);
  expect(statusbar()).not.toHaveTextContent(OUTSIDE);

  click(plan, ON_WALL_002);
  fireEvent.click(toolButton("Markierungsbereich"));
  ctrl("x");
  expect(statusbar()).toHaveTextContent(OUTSIDE);
  expect(highlighted(plan)).toEqual(["wall-002"]);
  expect(copyToClipboard).not.toHaveBeenCalled();
  expect(deleteObjects).not.toHaveBeenCalled();
});

test("without a Markierungsbereich, and once it is removed, Kopieren takes the whole selection", async () => {
  const backend = musterhausBackend();
  const copyToClipboard = vi.spyOn(backend, "copyToClipboard");
  const plan = await openPlan(backend);
  click(plan, ON_WALL_002);

  ctrl("c");
  await waitFor(() => expect(copyToClipboard).toHaveBeenCalledExactlyOnceWith(["wall-002"]));

  await markWall001(plan);
  ctrl("c");
  expect(statusbar()).toHaveTextContent(OUTSIDE);
  fireEvent.click(screen.getByRole("button", { name: "Markierungsbereich entfernen" }));
  expect(statusbar()).not.toHaveTextContent(OUTSIDE);
  click(plan, ON_WALL_001, { shiftKey: true });
  copyToClipboard.mockClear();
  ctrl("c");

  await waitFor(() => expect(copyToClipboard).toHaveBeenCalledOnce());
  expect([...copyToClipboard.mock.calls[0][0]].sort()).toEqual(["wall-001", "wall-002"]);
});

test("„Entlang der Wand verschieben“ moves only the selected windows in the Markierungsbereich", async () => {
  const backend = musterhausBackend({ windows: true });
  const moveOpenings = vi.spyOn(backend, "moveOpenings");
  const plan = await openPlan(backend);
  await markWall001(plan);
  selectBoth(plan, ON_WINDOW_002, ON_WINDOW_001);
  expect(highlighted(plan)).toEqual(["window-001", "window-002"]);

  click(plan, ON_WINDOW_001);
  click(plan, { x: 1.4, y: 0.4 });

  expect(moveOpenings).toHaveBeenCalledExactlyOnceWith([
    expect.objectContaining({ entityId: "window-001" }),
  ]);
});

/** „In andere Wand verschieben“ from the Pet Palette of the selected window at `metres`. */
function startRehost(plan: HTMLElement, metres: Metres): void {
  click(plan, metres);
  const palette = screen.getByRole("toolbar", { name: "Pet Palette" });
  fireEvent.click(within(palette).getByRole("button", { name: "In andere Wand verschieben" }));
}

test("„In andere Wand verschieben“ moves a selected window only if it lies in the Markierungsbereich", async () => {
  const backend = musterhausBackend({ windows: true });
  const rehostOpening = vi.spyOn(backend, "rehostOpening");
  const plan = await openPlan(backend);
  await markWall001(plan);

  click(plan, ON_WINDOW_002);
  startRehost(plan, ON_WINDOW_002);
  expect(statusbar()).toHaveTextContent(OUTSIDE);
  expect(statusbar()).not.toHaveTextContent("In die andere Wand klicken");
  click(plan, { x: 3.2, y: 0 });
  expect(rehostOpening).not.toHaveBeenCalled();

  click(plan, ON_WINDOW_001);
  startRehost(plan, ON_WINDOW_001);
  expect(statusbar()).toHaveTextContent("In die andere Wand klicken");
  click(plan, { x: 3.2, y: 3 });
  expect(rehostOpening).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ entityId: "window-001", hostRef: "wall-002" }),
  );
});

/** Makes both windows empty ones in the settings dialog: without sills they have no mesh. */
async function emptyWindows(plan: HTMLElement, backend: MockBackendClient): Promise<void> {
  selectBoth(plan, ON_WINDOW_002, ON_WINDOW_001);
  ctrl("t");
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  fireEvent.change(await within(dialog).findByRole("combobox", { name: "Art" }), {
    target: { value: "empty" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  const state = await backend.projectState();
  const meshes = state.status === "ok" ? state.data.scenes[0].meshes : [];
  expect(meshes.map(({ entityId }) => entityId)).toEqual(["wall-001", "wall-002"]);
}

test("an empty window, which has no mesh, lies in the Markierungsbereich with its opening: for Strg+A, the search and Strg+C alike", async () => {
  const backend = musterhausBackend({ windows: true });
  const copyToClipboard = vi.spyOn(backend, "copyToClipboard");
  const plan = await openPlan(backend);
  await emptyWindows(plan, backend);

  ctrl("a");
  expect(highlighted(plan)).toEqual(["wall-001", "wall-002", "window-001", "window-002"]);

  await markWall001(plan);
  ctrl("a");
  expect(highlighted(plan)).toEqual(["wall-001", "window-001"]);

  vi.spyOn(backend, "selectByCriteria").mockResolvedValue({
    status: "ok",
    data: ["window-001", "window-002"],
  });
  const search = screen.getByRole("region", { name: "Suchen & Auswählen" });
  fireEvent.click(within(search).getByRole("button", { name: "Auswählen" }));
  await waitFor(() => expect(highlighted(plan)).toEqual(["window-001"]));
  expect(within(search).getByRole("status")).toHaveTextContent("1 Treffer");

  selectBoth(plan, ON_WINDOW_002, ON_WINDOW_001);
  ctrl("c");
  await waitFor(() => expect(copyToClipboard).toHaveBeenCalledExactlyOnceWith(["window-001"]));
  // Shift takes window-001 out again, which leaves the one outside.
  click(plan, ON_WINDOW_001, { shiftKey: true });
  ctrl("c");
  expect(statusbar()).toHaveTextContent(OUTSIDE);
});

/** Opens the tab 3D; returns its view. */
async function openThreeD(): Promise<HTMLElement> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  return screen.findByRole("img", { name: "3D" });
}

test("in 3D with a Markierungsbereich for „alle Geschosse“, Strg+C copies and Strg+X cuts only what touches it", async () => {
  const backend = musterhausBackend();
  const copyToClipboard = vi.spyOn(backend, "copyToClipboard");
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const plan = await openPlan(backend);
  await markWall001(plan, "allStoreys");
  const view = await openThreeD();
  ctrl("a");

  ctrl("c");
  await waitFor(() =>
    expect(copyToClipboard).toHaveBeenCalledExactlyOnceWith(["wall-001", "wall-003"]),
  );
  ctrl("x");

  await waitFor(() => expect(modelViewportContent(view)?.objectIds).toEqual([]));
  expect(deleteObjects).toHaveBeenCalledExactlyOnceWith(["wall-001", "wall-003"]);
});
