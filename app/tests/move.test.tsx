import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (2, 0)
 * and wall-002 from (2, 0) to (4, 0), 0.24 m thick. When the plan opens, it shows them in
 * its middle at 160 px per metre (80 % of 800 px for 4 m): the point (x, y) lies at
 * (400 + 160·(x − 2), 300 − 160·y) px, so one pixel is 6.25 mm.
 */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 2, y: 0 } },
      { entityId: "wall-002", start: { x: 2, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** Screen positions in the plan of {@link musterhausBackend}. */
const ON_WALL_001 = { clientX: 240, clientY: 300 };
const ON_WALL_002 = { clientX: 560, clientY: 300 };
/** (2.00625, 0.01875), to the millimetre (2.006, 0.019). */
const REFERENCE = { clientX: 401, clientY: 297 };
/** (3.03125, −0.51875), to the millimetre (3.031, −0.519). */
const TARGET = { clientX: 565, clientY: 383 };
/** From {@link REFERENCE} to {@link TARGET}, both to the millimetre. */
const OFFSET = { x: 1.025, y: -0.538 };

/**
 * Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools
 * listen to the keys and the status bar to them. That is a moment after the plan shows,
 * in the same step in which the tools offer the action „Wand“.
 */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await within(screen.getByRole("banner")).findByRole("button", { name: "Wand" });
  return plan;
}

/** The button of the action `label` in the topbar. */
function action(label: string): Promise<HTMLElement> {
  return within(screen.getByRole("banner")).findByRole("button", { name: label });
}

/** Selects both walls. */
function selectBoth(plan: HTMLElement): void {
  fireEvent.click(plan, ON_WALL_001);
  fireEvent.click(plan, { ...ON_WALL_002, shiftKey: true });
}

/** The open Pet Palette; `null` without one. */
function palette(): HTMLElement | null {
  return screen.queryByRole("menu", { name: "Pet Palette" });
}

/** Opens the Pet Palette with a click at `at` on the selection and chooses „Verschieben“. */
function startMove(plan: HTMLElement, at = REFERENCE): void {
  fireEvent.click(plan, at);
  const opened = palette();
  if (opened === null) {
    throw new Error("the click opened no Pet Palette");
  }
  fireEvent.click(within(opened).getByRole("menuitem", { name: "Verschieben" }));
}

test("a click on a selected wall opens the Pet Palette at the pointer with „Verschieben“ preselected; a click on one that is not selected selects it without a palette", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  fireEvent.click(plan, ON_WALL_001);
  expect(palette()).toBeNull();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  fireEvent.click(plan, ON_WALL_002);
  expect(palette()).toBeNull();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);

  fireEvent.click(plan, ON_WALL_002);
  const opened = palette();
  expect(opened).not.toBeNull();
  const entries = within(opened!).getAllByRole("menuitem");
  expect(entries.map((entry) => entry.textContent)).toEqual(["Verschieben"]);
  expect(entries[0]).toHaveFocus();
  expect(opened).toHaveStyle({ left: `${ON_WALL_002.clientX}px`, top: `${ON_WALL_002.clientY}px` });
  // The palette is no part of the plan, and opening it keeps the selection.
  expect(plan).not.toContainElement(opened);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  expect(statusbar).toHaveTextContent("wall-002");
});

test("„Verschieben“ from the palette and one more click move the selection by the offset from the click on it to the millimetre, with a preview between them, and the selection stays", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  selectBoth(plan);

  startMove(plan);
  expect(palette()).toBeNull();
  expect(statusbar).toHaveTextContent("Zielpunkt klicken, Escape bricht ab.");
  fireEvent.pointerMove(plan, { ...TARGET, pointerId: 1 });
  expect(viewportContent(plan)?.preview).toEqual([
    { kind: "line", start: { x: 2.006, y: 0.019 }, end: { x: 3.031, y: -0.519 } },
    { kind: "outlines", entityIds: ["wall-001", "wall-002"], offset: OFFSET },
  ]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
  fireEvent.click(plan, TARGET);

  expect(moveObjects).toHaveBeenCalledExactlyOnceWith(
    ["wall-001", "wall-002"],
    [OFFSET.x, OFFSET.y],
  );
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(palette()).toBeNull();
  await waitFor(async () =>
    expect(await action("Rückgängig")).toHaveAttribute(
      "title",
      "Rückgängig: Verschieben (Strg+Z)",
    ),
  );
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
  expect(statusbar).toHaveTextContent("2 Bauteile ausgewählt");
  // The mock moved the walls: the first corner of wall-001, (0, −0.12), is at (1.025, −0.658).
  const state = await backend.projectState();
  const moved = state.status === "ok" ? state.data.scenes[0].meshes[0] : undefined;
  expect(moved?.entityId).toBe("wall-001");
  expect(moved?.positions.slice(0, 2)).toEqual([
    expect.closeTo(1.025, 9),
    expect.closeTo(-0.658, 9),
  ]);
});

test("there is neither G nor an action „Verschieben“ any more", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  selectBoth(plan);

  expect(within(screen.getByRole("banner")).queryByRole("button", { name: "Verschieben" })).toBeNull();
  fireEvent.keyDown(document.body, { key: "g" });
  expect(statusbar).not.toHaveTextContent("Zielpunkt klicken");
  fireEvent.click(plan, ON_WALL_002);
  fireEvent.keyDown(document.body, { key: "Escape" });
  fireEvent.click(plan, TARGET);

  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(moveObjects).not.toHaveBeenCalled();
});

test("Escape and a click beside the walls close the palette and keep the selection; Escape cancels a move begun from it; the next Escape clears the selection", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  selectBoth(plan);

  fireEvent.click(plan, REFERENCE);
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(palette()).toBeNull();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);

  // (3.031, −0.519) lies beside both walls.
  fireEvent.click(plan, REFERENCE);
  fireEvent.click(plan, TARGET);
  expect(palette()).toBeNull();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);

  startMove(plan);
  fireEvent.pointerMove(plan, { ...TARGET, pointerId: 1 });
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
  expect(statusbar).toHaveTextContent("2 Bauteile ausgewählt");

  // Without a move, a click selects again.
  fireEvent.click(plan, { ...ON_WALL_002, shiftKey: true });
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
  expect(moveObjects).not.toHaveBeenCalled();
});

test("Q, the action „Auswahl“ and W close the palette and cancel a move, and keep the selection", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  selectBoth(plan);

  fireEvent.click(plan, REFERENCE);
  fireEvent.keyDown(document.body, { key: "q" });
  expect(palette()).toBeNull();
  expect(statusbar).toHaveTextContent("2 Bauteile ausgewählt");

  startMove(plan);
  fireEvent.pointerMove(plan, { ...TARGET, pointerId: 1 });
  fireEvent.keyDown(document.body, { key: "q" });
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(statusbar).toHaveTextContent("2 Bauteile ausgewählt");

  startMove(plan);
  fireEvent.click(await action("Auswahl"));
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(statusbar).toHaveTextContent("2 Bauteile ausgewählt");

  // The next click opens the palette again instead of being a target point; W closes it.
  fireEvent.click(plan, ON_WALL_002);
  expect(palette()).not.toBeNull();
  fireEvent.keyDown(document.body, { key: "w" });
  expect(palette()).toBeNull();
  expect(moveObjects).not.toHaveBeenCalled();
});

test("Strg+Z closes the palette and cancels a begun move", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  selectBoth(plan);
  fireEvent.click(plan, REFERENCE);

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(palette()).toBeNull());
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);

  startMove(plan);
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(viewportContent(plan)?.preview).toEqual([]));
  expect(statusbar).not.toHaveTextContent("Zielpunkt klicken");
  fireEvent.click(plan, TARGET);
  expect(moveObjects).not.toHaveBeenCalled();
});

test("a move the kernel blocks and an error of the backend show their message as a toast", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const state = await backend.projectState();
  if (state.status !== "ok") {
    throw new Error(state.error.message);
  }
  const moveObjects = vi
    .spyOn(backend, "moveObjects")
    .mockResolvedValueOnce({
      status: "ok",
      data: {
        status: "blocked",
        report: [],
        message: "Die Bauteile wurden nicht verschoben: wall wall-001 placement.axis is invalid.",
        state: state.data,
      },
    })
    .mockResolvedValueOnce({
      status: "error",
      error: { message: "invalid change: wall-001 is no 3D Object of the project" },
    });
  fireEvent.click(plan, ON_WALL_001);

  startMove(plan, ON_WALL_001);
  fireEvent.click(plan, TARGET);
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Die Bauteile wurden nicht verschoben: wall wall-001 placement.axis is invalid.",
  );

  startMove(plan, ON_WALL_001);
  fireEvent.click(plan, TARGET);
  await waitFor(() =>
    expect(screen.getByRole("alert")).toHaveTextContent(
      "invalid change: wall-001 is no 3D Object of the project",
    ),
  );
  expect(moveObjects).toHaveBeenCalledTimes(2);
});
