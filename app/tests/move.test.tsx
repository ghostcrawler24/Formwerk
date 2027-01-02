import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { geometriesOf } from "./meshSupport";
import { findToolButton } from "./shellButtons";
import { type Metres, clientPoint } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of wall-001 and wall-002, (2, 0). */
const PLAN_CENTRE = { x: 2, y: 0 };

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

/**
 * Points (in metres) in the plan of {@link musterhausBackend}: on the bodies, 5 px beside the
 * axes, so off the reference lines, where a click would set a new point.
 */
const ON_WALL_001 = { x: 1, y: -0.03125 };
const ON_WALL_002 = { x: 3, y: -0.03125 };
/**
 * (2.50625, 0.1) on the body of wall-002, away from its ends and 16 px from its reference
 * line, beyond the snap radius; to the millimetre (2.506, 0.1).
 */
const REFERENCE = { x: 2.50625, y: 0.1 };
/** (3.03125, −0.51875), to the millimetre (3.031, −0.519). */
const TARGET = { x: 3.03125, y: -0.51875 };
/** From {@link REFERENCE} to {@link TARGET}, both to the millimetre. */
const OFFSET = { x: 0.525, y: -0.619 };

/**
 * Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools
 * listen to the keys and the status bar to them. That is a moment after the plan shows,
 * in the same step in which the tools offer the action „Wand“.
 */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** The button of the action `label` in the topbar. */
function action(label: string): Promise<HTMLElement> {
  return within(screen.getByRole("banner")).findByRole("button", { name: label });
}

/** Selects both walls. */
function selectBoth(plan: HTMLElement): void {
  fireEvent.click(plan, clientPoint(plan, ON_WALL_001, PLAN_CENTRE));
  fireEvent.click(plan, { ...clientPoint(plan, ON_WALL_002, PLAN_CENTRE), shiftKey: true });
}

/** The Pet Palette beside the click on a hotspot, if open (#143). */
function palette(): HTMLElement | null {
  return screen.queryByRole("toolbar", { name: "Pet Palette" });
}

/** Starts a move with a click at `at` on the selection, at once, with the Pet Palette beside it. */
function startMove(plan: HTMLElement, at: Metres = REFERENCE): void {
  fireEvent.click(plan, clientPoint(plan, at, PLAN_CENTRE));
}

test("a click on the body of a selected wall starts the move directly, the Pet Palette beside it, and the target click moves the selection by the rounded offset; a click on a wall not selected selects it", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  fireEvent.click(plan, clientPoint(plan, ON_WALL_001, PLAN_CENTRE));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  expect(statusbar).not.toHaveTextContent("Zielpunkt klicken");
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  expect(statusbar).not.toHaveTextContent("Zielpunkt klicken");

  fireEvent.click(plan, clientPoint(plan, REFERENCE, PLAN_CENTRE));
  expect(palette()).not.toBeNull();
  expect(screen.queryByRole("menuitem")).toBeNull();
  expect(statusbar).toHaveTextContent("Zielpunkt klicken, Escape bricht ab.");
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  fireEvent.click(plan, clientPoint(plan, TARGET, PLAN_CENTRE));

  expect(moveObjects).toHaveBeenCalledExactlyOnceWith(["wall-002"], [OFFSET.x, OFFSET.y]);
  expect(palette()).toBeNull();
});

test("a click on the selection and one more click move the selection by the offset from the click on it to the millimetre, with a preview between them, and the selection stays", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  selectBoth(plan);

  startMove(plan);
  expect(statusbar).toHaveTextContent("Zielpunkt klicken, Escape bricht ab.");
  fireEvent.pointerMove(plan, { ...clientPoint(plan, TARGET, PLAN_CENTRE), pointerId: 1 });
  expect(viewportContent(plan)?.preview).toEqual([
    { kind: "line", start: { x: 2.506, y: 0.1 }, end: { x: 3.031, y: -0.519 } },
    { kind: "outlines", entityIds: ["wall-001", "wall-002"], offset: OFFSET },
    // Length and angle of the way (Live-Anzeige, #107).
    { kind: "label", point: { x: 3.031, y: -0.519 }, text: "0.81 m · 310.3°" },
  ]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
  fireEvent.click(plan, clientPoint(plan, TARGET, PLAN_CENTRE));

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
  // The mock moved the walls: the first corner of wall-001, (0, −0.12), is at (0.525, −0.739).
  const state = await backend.projectState();
  const moved = state.status === "ok" ? state.data.scenes[0].meshes[0] : undefined;
  expect(moved?.entityId).toBe("wall-001");
  const [{ positions }] = await geometriesOf(backend, [moved!]);
  expect([...positions.slice(0, 2)]).toEqual([
    expect.closeTo(0.525, 6),
    expect.closeTo(-0.739, 6),
  ]);
});

/**
 * The mock with wall-001 along x with the reference side `left`: its axis, the reference
 * line, is the left long edge on y = 0.12, its body lies below down to the right long edge on
 * y = −0.12 (at 319.2 px). The plan shows it like Musterhaus, at 160 px per metre around
 * (2, 0).
 */
function leftReferenceSideBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      {
        entityId: "wall-001",
        start: { x: 0, y: 0.12 },
        end: { x: 4, y: 0.12 },
        measures: { referenceOffset: 0 },
      },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

test("a click on the long edge opposite the reference line moves the wall like its body and changes no thickness", async () => {
  const backend = leftReferenceSideBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const changeObjectParameters = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));

  // (2.50625, −0.10625), 2 px inside the right long edge; to the millimetre (2.506, −0.106).
  fireEvent.click(plan, clientPoint(plan, { x: 2.50625, y: -0.10625 }, PLAN_CENTRE));
  expect(statusbar).toHaveTextContent("Zielpunkt klicken, Escape bricht ab.");
  fireEvent.click(plan, clientPoint(plan, TARGET, PLAN_CENTRE));

  expect(moveObjects).toHaveBeenCalledExactlyOnceWith(["wall-001"], [0.525, -0.413]);
  expect(changeObjectParameters).not.toHaveBeenCalled();
  expect(palette()).toBeNull();
});

test("a click just outside the long edge opposite the reference line, on the edge drawn, moves the wall like its body", async () => {
  const backend = leftReferenceSideBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));

  // (2.50625, −0.13125), 1.8 px outside the right long edge; to the millimetre
  // (2.506, −0.131).
  fireEvent.click(plan, clientPoint(plan, { x: 2.50625, y: -0.13125 }, PLAN_CENTRE));
  expect(statusbar).toHaveTextContent("Zielpunkt klicken, Escape bricht ab.");
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  fireEvent.click(plan, clientPoint(plan, TARGET, PLAN_CENTRE));

  expect(moveObjects).toHaveBeenCalledExactlyOnceWith(["wall-001"], [0.525, -0.388]);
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
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  fireEvent.keyDown(document.body, { key: "Escape" });
  fireEvent.click(plan, clientPoint(plan, TARGET, PLAN_CENTRE));

  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(moveObjects).not.toHaveBeenCalled();
});

test("Escape cancels a begun move and keeps the selection; the next Escape clears the selection", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  selectBoth(plan);

  startMove(plan);
  fireEvent.pointerMove(plan, { ...clientPoint(plan, TARGET, PLAN_CENTRE), pointerId: 1 });
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
  expect(statusbar).toHaveTextContent("2 Bauteile ausgewählt");
  expect(statusbar).not.toHaveTextContent("Zielpunkt klicken");

  // Without a move, a click selects again.
  fireEvent.click(plan, { ...clientPoint(plan, ON_WALL_002, PLAN_CENTRE), shiftKey: true });
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
  expect(moveObjects).not.toHaveBeenCalled();
});

test("Q, the action „Auswahl“ and W cancel a begun move; Q and „Auswahl“ keep the selection", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  selectBoth(plan);

  startMove(plan);
  fireEvent.pointerMove(plan, { ...clientPoint(plan, TARGET, PLAN_CENTRE), pointerId: 1 });
  fireEvent.keyDown(document.body, { key: "q" });
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(statusbar).toHaveTextContent("2 Bauteile ausgewählt");

  startMove(plan);
  fireEvent.click(await findToolButton("Auswahl"));
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(statusbar).toHaveTextContent("2 Bauteile ausgewählt");

  // The next click starts a move again instead of being a target point; W cancels it.
  startMove(plan);
  expect(statusbar).toHaveTextContent("Zielpunkt klicken, Escape bricht ab.");
  fireEvent.keyDown(document.body, { key: "w" });
  expect(statusbar).not.toHaveTextContent("Zielpunkt klicken");
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(moveObjects).not.toHaveBeenCalled();
});

test("Strg+Z cancels a begun move", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  selectBoth(plan);

  startMove(plan);
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(viewportContent(plan)?.preview).toEqual([]));
  expect(statusbar).not.toHaveTextContent("Zielpunkt klicken");
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
  fireEvent.click(plan, clientPoint(plan, TARGET, PLAN_CENTRE));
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
        entries: [],
      },
    })
    .mockResolvedValueOnce({
      status: "error",
      error: { message: "invalid change: wall-001 is no 3D Object of the project" },
    });
  fireEvent.click(plan, clientPoint(plan, ON_WALL_001, PLAN_CENTRE));

  startMove(plan, ON_WALL_001);
  fireEvent.click(plan, clientPoint(plan, TARGET, PLAN_CENTRE));
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Die Bauteile wurden nicht verschoben: wall wall-001 placement.axis is invalid.",
  );

  startMove(plan, ON_WALL_001);
  fireEvent.click(plan, clientPoint(plan, TARGET, PLAN_CENTRE));
  await waitFor(() =>
    expect(screen.getByRole("alert")).toHaveTextContent(
      "invalid change: wall-001 is no 3D Object of the project",
    ),
  );
  expect(moveObjects).toHaveBeenCalledTimes(2);
});
