import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockWallMesh } from "../src/backend/MockBackendClient";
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
    {
      storeyId: "storey-ground",
      meshes: [
        mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 2, y: 0 }),
        mockWallMesh("wall-002", { x: 2, y: 0 }, { x: 4, y: 0 }),
      ],
      walls: [],
    },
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

test("without a selection G shows a hint instead and the action „Verschieben“ is greyed out", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  expect(await action("Verschieben")).toBeDisabled();
  expect(await action("Verschieben")).toHaveAttribute("title", "Verschieben (G)");

  fireEvent.keyDown(document.body, { key: "g" });
  expect(statusbar).toHaveTextContent("Zuerst Bauteile auswählen.");
  fireEvent.click(plan, REFERENCE);
  fireEvent.click(plan, TARGET);

  expect(moveObjects).not.toHaveBeenCalled();
  expect(viewportContent(plan)?.preview).toEqual([]);
  fireEvent.click(plan, ON_WALL_001);
  expect(await action("Verschieben")).toBeEnabled();
  expect(statusbar).toHaveTextContent("wall-001");
});

test("G and two clicks move the selection by the offset between the points to the millimetre, with a preview between them, and the selection stays", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  selectBoth(plan);

  fireEvent.keyDown(document.body, { key: "g" });
  expect(statusbar).toHaveTextContent("Bezugspunkt klicken.");
  expect(await action("Verschieben")).toHaveAttribute("aria-pressed", "true");
  fireEvent.click(plan, REFERENCE);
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
  await waitFor(async () =>
    expect(await action("Rückgängig")).toHaveAttribute(
      "title",
      "Rückgängig: Verschieben (Strg+Z)",
    ),
  );
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
  expect(statusbar).toHaveTextContent("2 Bauteile ausgewählt");
  expect(await action("Verschieben")).toHaveAttribute("aria-pressed", "false");
  // The mock moved the walls: the first corner of wall-001, (0, −0.12), is at (1.025, −0.658).
  const state = await backend.projectState();
  const moved = state.status === "ok" ? state.data.scenes[0].meshes[0] : undefined;
  expect(moved?.entityId).toBe("wall-001");
  expect(moved?.positions.slice(0, 2)).toEqual([
    expect.closeTo(1.025, 9),
    expect.closeTo(-0.658, 9),
  ]);
});

test("Escape cancels a move begun with G or with the action and keeps the selection; the next Escape clears it", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  selectBoth(plan);

  fireEvent.keyDown(document.body, { key: "g" });
  fireEvent.click(plan, REFERENCE);
  fireEvent.pointerMove(plan, { ...TARGET, pointerId: 1 });
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
  expect(statusbar).toHaveTextContent("2 Bauteile ausgewählt");

  fireEvent.click(await action("Verschieben"));
  expect(statusbar).toHaveTextContent("Bezugspunkt klicken.");
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(statusbar).toHaveTextContent("2 Bauteile ausgewählt");

  // Without a move, a click selects again.
  fireEvent.click(plan, ON_WALL_002);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
  expect(moveObjects).not.toHaveBeenCalled();
});

test("Q and the action „Auswahl“ cancel a move like W and keep the selection", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  selectBoth(plan);

  fireEvent.keyDown(document.body, { key: "g" });
  fireEvent.click(plan, REFERENCE);
  fireEvent.pointerMove(plan, { ...TARGET, pointerId: 1 });
  fireEvent.keyDown(document.body, { key: "q" });
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(statusbar).toHaveTextContent("2 Bauteile ausgewählt");
  expect(await action("Verschieben")).toHaveAttribute("aria-pressed", "false");

  fireEvent.keyDown(document.body, { key: "g" });
  fireEvent.click(plan, REFERENCE);
  fireEvent.click(await action("Auswahl"));
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(statusbar).toHaveTextContent("2 Bauteile ausgewählt");

  // The next click selects again instead of being a target point.
  fireEvent.click(plan, ON_WALL_002);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  expect(moveObjects).not.toHaveBeenCalled();
});

test("Strg+Z cancels a begun reference point", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  selectBoth(plan);
  fireEvent.keyDown(document.body, { key: "g" });
  fireEvent.click(plan, REFERENCE);

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });

  await waitFor(() => expect(viewportContent(plan)?.preview).toEqual([]));
  expect(statusbar).not.toHaveTextContent("Zielpunkt klicken");
  fireEvent.click(plan, ON_WALL_001);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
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

  fireEvent.keyDown(document.body, { key: "g" });
  fireEvent.click(plan, REFERENCE);
  fireEvent.click(plan, TARGET);
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Die Bauteile wurden nicht verschoben: wall wall-001 placement.axis is invalid.",
  );

  fireEvent.keyDown(document.body, { key: "g" });
  fireEvent.click(plan, REFERENCE);
  fireEvent.click(plan, TARGET);
  await waitFor(() =>
    expect(screen.getByRole("alert")).toHaveTextContent(
      "invalid change: wall-001 is no 3D Object of the project",
    ),
  );
  expect(moveObjects).toHaveBeenCalledTimes(2);
});
