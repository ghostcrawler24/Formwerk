import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, SceneWall } from "../src/backend/BackendClient";
import {
  MOCK_EMPTY_PLAN,
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  mockWallMesh,
} from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { chooseFromMenu, findToolButton } from "./shellButtons";

/*
 * Kopieren und Einfügen (#325): Strg+C kopiert die Auswahl in die Zwischenablage der App,
 * Strg+V fügt sie an derselben Stelle auf dem offenen Geschoss ein und wählt die eingefügten
 * Bauteile aus, Strg+X schneidet aus. Dieselben Befehle stehen im Menü *Bearbeiten* und im
 * Kontextmenü; in einem Textfeld bleiben die Tasten Text-Befehle.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of the walls, (2, 1.5). */
const PLAN_CENTRE: Metres = { x: 2, y: 1.5 };

/** On the body of wall-001, about 6 px beside its axis. */
const ON_WALL_001: Metres = { x: 2, y: -0.04 };

afterEach(() => {
  vi.restoreAllMocks();
});

/** A wall of the scene from `start` to `end`, without connections. */
function wall(entityId: string, start: [number, number], end: [number, number]): SceneWall {
  return {
    entityId,
    axis: [start, end],
    arcAngle: 0,
    connections: { start: [], end: [] },
    thickness: 0.24,
    height: 2.8,
    floor: 0,
    referenceOffset: 0.12,
  };
}

/**
 * The project Musterhaus with two Storeys, 3 m apart: on the Erdgeschoss wall-001 from (0, 0)
 * to (4, 0) and wall-003 from (0, 3) to (4, 3); the Obergeschoss is empty. The plan of the
 * Erdgeschoss shows the walls in its middle.
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  const walls = [wall("wall-001", [0, 0], [4, 0]), wall("wall-003", [0, 3], [4, 3])];
  project.scenes = [
    {
      storeyId: "storey-ground",
      parts: [],
      meshes: walls.map(({ entityId, axis: [start, end] }) =>
        mockWallMesh(entityId, { x: start[0], y: start[1] }, { x: end[0], y: end[1] }),
      ),
      walls,
      surfaces: [],
      ...MOCK_EMPTY_PLAN,
    },
    mockStoreyScene("storey-upper"),
  ];
  return project;
}

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-04T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** Selects both walls of the Erdgeschoss with a rectangle around the plan. */
function selectAll(plan: HTMLElement): void {
  const corner = (point: Metres) => clientPoint(plan, point, PLAN_CENTRE);
  fireEvent.pointerDown(plan, { button: 0, ...corner({ x: -0.66625, y: 3.49125 }) });
  fireEvent.pointerMove(plan, { buttons: 1, ...corner({ x: 4.66625, y: -0.49125 }) });
  fireEvent.pointerUp(plan, { button: 0, ...corner({ x: 4.66625, y: -0.49125 }) });
}

/** Presses Strg with `key` where the focus is, e.g. on the plan. */
function ctrl(key: string, target: Element = document.body): boolean {
  return fireEvent.keyDown(target, { key, ctrlKey: true });
}

/** The walls of each Storey of the open project in the mock. */
async function wallsByStorey(backend: MockBackendClient): Promise<Record<string, SceneWall[]>> {
  const state = await backend.projectState();
  if (state.status === "error") {
    throw new Error(state.error.message);
  }
  return Object.fromEntries(state.data.scenes.map((scene) => [scene.storeyId, scene.walls]));
}

/** The title of the action „Rückgängig“ in the topbar. */
function undoTitle(): string | null {
  return within(screen.getByRole("banner"))
    .getByRole("button", { name: "Rückgängig" })
    .getAttribute("title");
}

/** Opens the menu *Bearbeiten* of the title bar. */
function editMenu(): HTMLElement {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Bearbeiten" }));
  return screen.getByRole("menu", { name: "Bearbeiten" });
}

test("Strg+C on the Erdgeschoss, then Strg+V on the Obergeschoss puts the walls exactly above, selected, as the Undo Step „Einfügen“", async () => {
  const backend = musterhausBackend();
  const copyToClipboard = vi.spyOn(backend, "copyToClipboard");
  const pasteFromClipboard = vi.spyOn(backend, "pasteFromClipboard");
  const ground = await openPlan(backend);
  selectAll(ground);

  ctrl("c");
  await waitFor(() =>
    expect(copyToClipboard).toHaveBeenCalledExactlyOnceWith(["wall-001", "wall-003"]),
  );
  fireEvent.click(
    within(screen.getByRole("navigation", { name: "Geschoss wechseln" })).getByRole("button", {
      name: "Obergeschoss",
    }),
  );
  const upper = await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  ctrl("v");

  await waitFor(() =>
    expect(viewportContent(upper)?.highlightedIds).toEqual(["wall-004", "wall-005"]),
  );
  expect(pasteFromClipboard).toHaveBeenCalledExactlyOnceWith("storey-upper");
  const walls = await wallsByStorey(backend);
  expect(walls["storey-ground"].map((wall) => wall.entityId)).toEqual(["wall-001", "wall-003"]);
  expect(walls["storey-upper"].map(({ entityId, axis }) => ({ entityId, axis }))).toEqual([
    { entityId: "wall-004", axis: [[0, 0], [4, 0]] },
    { entityId: "wall-005", axis: [[0, 3], [4, 3]] },
  ]);
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Einfügen (Strg+Z)"));
});

test("Strg+X cuts the selection out, and Strg+V puts it back in the same place, selected", async () => {
  const backend = musterhausBackend();
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_WALL_001, PLAN_CENTRE));
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]));

  ctrl("x");

  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-003"]));
  expect(deleteObjects).toHaveBeenCalledExactlyOnceWith(["wall-001"]);
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);

  ctrl("v");

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-004"]));
  const walls = await wallsByStorey(backend);
  expect(walls["storey-ground"].find((wall) => wall.entityId === "wall-004")?.axis).toEqual([
    [0, 0],
    [4, 0],
  ]);
});

test("the menu „Bearbeiten“ offers Ausschneiden, Kopieren and Einfügen, Einfügen greyed out while nothing is copied", async () => {
  const backend = musterhausBackend();
  const pasteFromClipboard = vi.spyOn(backend, "pasteFromClipboard");
  const plan = await openPlan(backend);

  let menu = editMenu();
  const entry = (name: string) => within(menu).getByRole("menuitem", { name });
  expect(within(menu).getAllByRole("menuitem").map((item) => item.textContent)).toEqual([
    "Ausschneiden",
    "Kopieren",
    "Einfügen",
  ]);
  expect(entry("Kopieren")).toHaveAttribute("aria-keyshortcuts", "Control+C");
  expect(entry("Ausschneiden")).toHaveAttribute("aria-keyshortcuts", "Control+X");
  expect(entry("Einfügen")).toHaveAttribute("aria-keyshortcuts", "Control+V");
  for (const name of ["Ausschneiden", "Kopieren", "Einfügen"]) {
    expect(entry(name)).toBeDisabled();
  }
  fireEvent.keyDown(menu, { key: "Escape" });

  // Strg+V with nothing copied asks nothing.
  ctrl("v");
  selectAll(plan);
  menu = editMenu();
  expect(entry("Kopieren")).toBeEnabled();
  expect(entry("Einfügen")).toBeDisabled();
  fireEvent.click(entry("Kopieren"));

  await waitFor(() => {
    menu = editMenu();
    expect(entry("Einfügen")).toBeEnabled();
  });
  fireEvent.click(entry("Einfügen"));

  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-004", "wall-005"]),
  );
  expect(pasteFromClipboard).toHaveBeenCalledExactlyOnceWith("storey-ground");
});

test("the context menu of a wall offers Ausschneiden, Kopieren and Einfügen", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const pointer = clientPoint(plan, ON_WALL_001, PLAN_CENTRE);

  fireEvent.contextMenu(plan, { button: 2, ...pointer });
  let menu = await screen.findByRole("menu");
  const entry = (name: string) => within(menu).getByRole("menuitem", { name });
  expect(entry("Ausschneiden")).not.toHaveAttribute("aria-disabled");
  expect(entry("Einfügen")).toHaveAttribute("aria-disabled", "true");
  fireEvent.click(entry("Kopieren"));

  fireEvent.contextMenu(plan, { button: 2, ...pointer });
  menu = await screen.findByRole("menu");
  await waitFor(() => expect(entry("Einfügen")).not.toHaveAttribute("aria-disabled"));
  fireEvent.click(entry("Einfügen"));

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-004"]));
});

test("after „Projekt schließen“ and opening it again, Einfügen is greyed out and Strg+V sends nothing", async () => {
  const backend = musterhausBackend();
  const pasteFromClipboard = vi.spyOn(backend, "pasteFromClipboard");
  const plan = await openPlan(backend);
  selectAll(plan);
  ctrl("c");
  await waitFor(() => {
    const menu = editMenu();
    expect(within(menu).getByRole("menuitem", { name: "Einfügen" })).toBeEnabled();
    fireEvent.keyDown(menu, { key: "Escape" });
  });

  await chooseFromMenu("Projekt", "Projekt schließen");
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");

  const menu = editMenu();
  expect(within(menu).getByRole("menuitem", { name: "Einfügen" })).toBeDisabled();
  fireEvent.keyDown(menu, { key: "Escape" });
  ctrl("v");
  expect(pasteFromClipboard).not.toHaveBeenCalled();
  expect(screen.queryByRole("alert")).toBeNull();
});

test("in 3D Strg+C copies the selection, and Strg+V pastes it on the Storey of the floor plan shown last, selected", async () => {
  const backend = musterhausBackend();
  const copyToClipboard = vi.spyOn(backend, "copyToClipboard");
  const pasteFromClipboard = vi.spyOn(backend, "pasteFromClipboard");
  await openPlan(backend);
  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Obergeschoss · main" }));
  await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  fireEvent.keyDown(document.body, { key: "F3" });
  const view = await screen.findByRole("img", { name: "3D" });
  ctrl("a");
  expect(modelViewportContent(view)?.highlightedIds).toEqual(["wall-001", "wall-003"]);

  ctrl("c");
  await waitFor(() =>
    expect(copyToClipboard).toHaveBeenCalledExactlyOnceWith(["wall-001", "wall-003"]),
  );
  await waitFor(() => {
    const menu = editMenu();
    expect(within(menu).getByRole("menuitem", { name: "Einfügen" })).toBeEnabled();
    fireEvent.keyDown(menu, { key: "Escape" });
  });
  ctrl("v");

  await waitFor(() =>
    expect(modelViewportContent(view)?.highlightedIds).toEqual(["wall-004", "wall-005"]),
  );
  expect(pasteFromClipboard).toHaveBeenCalledExactlyOnceWith("storey-upper");
  const walls = await wallsByStorey(backend);
  expect(walls["storey-upper"].map((wall) => wall.entityId)).toEqual(["wall-004", "wall-005"]);
});

test("in 3D Strg+X cuts the selection out", async () => {
  const backend = musterhausBackend();
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  await openPlan(backend);
  fireEvent.keyDown(document.body, { key: "F3" });
  const view = await screen.findByRole("img", { name: "3D" });
  ctrl("a");

  ctrl("x");

  await waitFor(() => expect(modelViewportContent(view)?.objectIds).toEqual([]));
  expect(deleteObjects).toHaveBeenCalledExactlyOnceWith(["wall-001", "wall-003"]);
  expect(modelViewportContent(view)?.highlightedIds).toEqual([]);
  await waitFor(() => {
    const menu = editMenu();
    expect(within(menu).getByRole("menuitem", { name: "Einfügen" })).toBeEnabled();
  });
});

test("in a text field Strg+C, Strg+X and Strg+V stay the field's own", async () => {
  const backend = musterhausBackend();
  const copyToClipboard = vi.spyOn(backend, "copyToClipboard");
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_WALL_001, PLAN_CENTRE));
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]));
  // A field of the infobox of the selected wall.
  const field = (await screen.findAllByRole("textbox"))[0];
  field.focus();

  // Not prevented: the field copies, cuts and pastes its text.
  expect(ctrl("c", field)).toBe(true);
  expect(ctrl("x", field)).toBe(true);
  expect(ctrl("v", field)).toBe(true);

  expect(copyToClipboard).not.toHaveBeenCalled();
  expect(deleteObjects).not.toHaveBeenCalled();
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-003"]);
});

/** The status bar of the window. */
function statusbar(): HTMLElement {
  return screen.getByRole("contentinfo");
}

/** Ctrl+C, then waits until the menu offers Einfügen, so the Zwischenablage holds the copy. */
async function copyThenWait(): Promise<void> {
  ctrl("c");
  await waitFor(() => {
    const menu = editMenu();
    expect(within(menu).getByRole("menuitem", { name: "Einfügen" })).toBeEnabled();
    fireEvent.keyDown(menu, { key: "Escape" });
  });
}

test("Einfügen on the Storey of the copy says in the status bar that the copies lie exactly on their originals, and selects them", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  selectAll(plan);
  await copyThenWait();

  ctrl("v");

  await waitFor(() =>
    expect(statusbar()).toHaveTextContent(
      "2 Elemente eingefügt. Sie liegen genau auf ihren Originalen.",
    ),
  );
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-004", "wall-005"]);
  expect(viewportContent(plan)?.objectIds).toEqual([
    "wall-001",
    "wall-003",
    "wall-004",
    "wall-005",
  ]);

  // The next action takes the text away, like every other hint.
  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(statusbar()).not.toHaveTextContent("eingefügt"));
});

test("Einfügen of one component on its own Storey says „1 Element eingefügt. Es liegt genau auf seinem Original.“", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_WALL_001, PLAN_CENTRE));
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]));
  await copyThenWait();

  ctrl("v");

  await waitFor(() =>
    expect(statusbar()).toHaveTextContent(
      "1 Element eingefügt. Es liegt genau auf seinem Original.",
    ),
  );
});

test("a click on the spot selects the copy, which lies on top of its original", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_WALL_001, PLAN_CENTRE));
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]));
  await copyThenWait();
  ctrl("v");
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-004"]));
  fireEvent.click(plan, clientPoint(plan, { x: 2, y: 1.2 }, PLAN_CENTRE));
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual([]));

  fireEvent.click(plan, clientPoint(plan, ON_WALL_001, PLAN_CENTRE));

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-004"]));
});

test("Einfügen on another Storey says only how many were pasted", async () => {
  const backend = musterhausBackend();
  const ground = await openPlan(backend);
  selectAll(ground);
  await copyThenWait();
  fireEvent.click(
    within(screen.getByRole("navigation", { name: "Geschoss wechseln" })).getByRole("button", {
      name: "Obergeschoss",
    }),
  );
  const upper = await screen.findByRole("img", { name: "Grundriss Obergeschoss" });

  ctrl("v");

  await waitFor(() => expect(viewportContent(upper)?.highlightedIds).toEqual(["wall-004", "wall-005"]));
  await waitFor(() => expect(statusbar()).toHaveTextContent("2 Elemente eingefügt."));
  expect(statusbar()).not.toHaveTextContent("Originalen");
});

test("after Ausschneiden, Einfügen says only how many were pasted: the originals are gone", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_WALL_001, PLAN_CENTRE));
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]));
  ctrl("x");
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-003"]));

  ctrl("v");

  await waitFor(() => expect(statusbar()).toHaveTextContent("1 Element eingefügt."));
  expect(statusbar()).not.toHaveTextContent("Original");
});

test("in 3D, Einfügen on the Storey the components lie on says it as well", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  fireEvent.keyDown(document.body, { key: "F3" });
  const view = await screen.findByRole("img", { name: "3D" });
  ctrl("a");
  expect(modelViewportContent(view)?.highlightedIds).toEqual(["wall-001", "wall-003"]);
  await copyThenWait();

  ctrl("v");

  await waitFor(() =>
    expect(statusbar()).toHaveTextContent(
      "2 Elemente eingefügt. Sie liegen genau auf ihren Originalen.",
    ),
  );
});

test("when the original was deleted after Kopieren, Einfügen says only how many were pasted", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_WALL_001, PLAN_CENTRE));
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]));
  await copyThenWait();
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-003"]));

  ctrl("v");

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-004"]));
  await waitFor(() => expect(statusbar()).toHaveTextContent("1 Element eingefügt."));
  expect(statusbar()).not.toHaveTextContent("Original");
});

test("when the original was moved after Kopieren, Einfügen says only how many were pasted", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_WALL_001, PLAN_CENTRE));
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]));
  await copyThenWait();
  // A click on the selected body starts „Verschieben“, the next one moves it 1 m down.
  fireEvent.click(plan, clientPoint(plan, ON_WALL_001, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, { x: 2, y: -1.04 }, PLAN_CENTRE));
  await waitFor(async () =>
    expect((await wallsByStorey(backend))["storey-ground"][0].axis[0][1]).toBeCloseTo(-1, 1),
  );

  ctrl("v");

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-004"]));
  await waitFor(() => expect(statusbar()).toHaveTextContent("1 Element eingefügt."));
  expect(statusbar()).not.toHaveTextContent("Original");
});
