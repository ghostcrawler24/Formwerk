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

/** On the body of wall-002, far from its ends. */
const ON_WALL_002 = { clientX: 560, clientY: 300 };
/** (3.99375, 0), 1 px from the end (4, 0) of wall-002 and on its body. */
const AT_END_OF_WALL_002 = { clientX: 719, clientY: 300 };
/** (4.40625, 0.50625), to the millimetre (4.406, 0.506). */
const TARGET = { clientX: 785, clientY: 219 };

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await within(screen.getByRole("banner")).findByRole("button", { name: "Wand" });
  return plan;
}

/** The open Pet Palette; `null` without one. */
function palette(): HTMLElement | null {
  return screen.queryByRole("menu", { name: "Pet Palette" });
}

/** The names of the entries of the open Pet Palette, in its order. */
function paletteEntries(): (string | null)[] {
  const opened = palette();
  return opened === null
    ? []
    : within(opened)
        .getAllByRole("menuitem")
        .map((entry) => entry.textContent);
}

/** Chooses „Ecke verschieben“ in the open Pet Palette. */
function chooseCornerMove(): void {
  const opened = palette();
  if (opened === null) {
    throw new Error("no Pet Palette is open");
  }
  fireEvent.click(within(opened).getByRole("menuitem", { name: "Ecke verschieben" }));
}

/** Selects wall-002 and opens the Pet Palette at its end. */
function openPaletteAtEnd(plan: HTMLElement): void {
  fireEvent.click(plan, ON_WALL_002);
  fireEvent.click(plan, AT_END_OF_WALL_002);
}

test("on an end point of a selected wall the palette offers „Ecke verschieben“ first and preselected; on its body „Verschieben“ stays first", async () => {
  const plan = await openPlan(musterhausBackend());

  openPaletteAtEnd(plan);
  expect(paletteEntries()).toEqual(["Ecke verschieben", "Verschieben"]);
  expect(within(palette()!).getAllByRole("menuitem")[0]).toHaveFocus();

  fireEvent.keyDown(document.body, { key: "Escape" });
  fireEvent.click(plan, ON_WALL_002);
  expect(paletteEntries()).toEqual(["Verschieben"]);
});

test("„Ecke verschieben“ and one more click move the end to the click to the millimetre, with the wall with its new end as preview between them; Rückgängig names the step", async () => {
  const backend = musterhausBackend();
  const moveCorner = vi.spyOn(backend, "moveCorner");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  openPaletteAtEnd(plan);

  chooseCornerMove();
  expect(palette()).toBeNull();
  expect(statusbar).toHaveTextContent("Neues Ende klicken, Escape bricht ab.");
  fireEvent.pointerMove(plan, { ...TARGET, pointerId: 1 });
  // The outline of wall-002 from (2, 0) to the pointer, 0.24 m thick around its axis.
  const [preview] = viewportContent(plan)?.preview ?? [];
  if (preview?.kind !== "polygon") {
    throw new Error(`the preview is no outline: ${JSON.stringify(preview)}`);
  }
  const [startRight, endRight, endLeft, startLeft] = preview.points;
  const middle = (a: { x: number; y: number }, b: { x: number; y: number }) => ({
    x: (a.x + b.x) / 2,
    y: (a.y + b.y) / 2,
  });
  expect(middle(startRight, startLeft)).toEqual({ x: expect.closeTo(2, 9), y: expect.closeTo(0, 9) });
  expect(middle(endRight, endLeft)).toEqual({
    x: expect.closeTo(4.406, 9),
    y: expect.closeTo(0.506, 9),
  });
  expect(Math.hypot(endLeft.x - endRight.x, endLeft.y - endRight.y)).toBeCloseTo(0.24, 9);
  fireEvent.click(plan, TARGET);

  expect(moveCorner).toHaveBeenCalledExactlyOnceWith({
    corner: { wallId: "wall-002", end: "end" },
    target: [4.406, 0.506],
    connections: [],
  });
  expect(viewportContent(plan)?.preview).toEqual([]);
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", "Rückgängig: Ecke verschieben (Strg+Z)"),
  );
  // The mock moved the end in the scene; the start and the selection stay.
  const state = await backend.projectState();
  const wall = state.status === "ok" ? state.data.scenes[0].walls[1] : undefined;
  expect(wall?.axis).toEqual([
    [2, 0],
    [4.406, 0.506],
  ]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
});

test("Escape cancels „Ecke verschieben“ and keeps the selection; a click on the end itself moves nothing", async () => {
  const backend = musterhausBackend();
  const moveCorner = vi.spyOn(backend, "moveCorner");
  const plan = await openPlan(backend);

  openPaletteAtEnd(plan);
  chooseCornerMove();
  fireEvent.pointerMove(plan, { ...TARGET, pointerId: 1 });
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  expect(screen.getByRole("contentinfo")).not.toHaveTextContent("Neues Ende klicken");

  fireEvent.click(plan, AT_END_OF_WALL_002);
  chooseCornerMove();
  // (4, 0), the end itself.
  fireEvent.click(plan, { clientX: 720, clientY: 300 });
  expect(moveCorner).not.toHaveBeenCalled();
  expect(viewportContent(plan)?.preview).toEqual([]);
});

/**
 * The mock with Musterhaus as a corner: on the Erdgeschoss wall-001 from (0, 0) to (2, 0)
 * and wall-002 from (2, 0) to (4, 0), connected at (2, 0), and wall-003 from (3, 1) to
 * (3, −1), free. The plan shows them at the same scale and place as in
 * {@link musterhausBackend}.
 */
function connectedCornerBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 2, y: 0 } },
    { entityId: "wall-002", start: { x: 2, y: 0 }, end: { x: 4, y: 0 } },
    { entityId: "wall-003", start: { x: 3, y: 1 }, end: { x: 3, y: -1 } },
  ]);
  scene.walls[0].connections.end.push({ wallId: "wall-002", end: "start" });
  scene.walls[1].connections.start.push({ wallId: "wall-001", end: "end" });
  project.scenes = [scene];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

test("a connected corner takes the connected wall along in the preview, and a target near a wall end snaps onto it and connects the corner there", async () => {
  const backend = connectedCornerBackend();
  const moveCorner = vi.spyOn(backend, "moveCorner");
  const plan = await openPlan(backend);
  // Selects wall-001 on its body, then opens the palette 1 px before its end (2, 0).
  fireEvent.click(plan, { clientX: 240, clientY: 300 });
  fireEvent.click(plan, { clientX: 399, clientY: 300 });
  chooseCornerMove();

  // 3 px right of and above the start (3, 1) of wall-003, within the snap radius of 10 px.
  const nearWall003 = { clientX: 563, clientY: 137 };
  fireEvent.pointerMove(plan, { ...nearWall003, pointerId: 1 });
  // Both walls of the corner end exactly at the start of wall-003: wall-001 from (0, 0),
  // wall-002 up to (4, 0).
  const axes = (viewportContent(plan)?.preview ?? []).map((shape) => {
    if (shape.kind !== "polygon") {
      throw new Error(`the preview is no outline: ${JSON.stringify(shape)}`);
    }
    const [startRight, endRight, endLeft, startLeft] = shape.points;
    const middle = (a: { x: number; y: number }, b: { x: number; y: number }) => ({
      x: expect.closeTo((a.x + b.x) / 2, 9),
      y: expect.closeTo((a.y + b.y) / 2, 9),
    });
    return [middle(startRight, startLeft), middle(endRight, endLeft)];
  });
  expect(axes).toEqual([
    [
      { x: 0, y: 0 },
      { x: 3, y: 1 },
    ],
    [
      { x: 3, y: 1 },
      { x: 4, y: 0 },
    ],
  ]);
  fireEvent.click(plan, nearWall003);

  expect(moveCorner).toHaveBeenCalledExactlyOnceWith({
    corner: { wallId: "wall-001", end: "end" },
    target: [3, 1],
    connections: [{ wallId: "wall-003", end: "start" }],
  });
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", "Rückgängig: Ecke verschieben (Strg+Z)"),
  );
  // The mock moved both ends and connected all three walls there.
  const state = await backend.projectState();
  const walls = (state.status === "ok" ? state.data.scenes[0].walls : []).map(
    ({ entityId, axis, connections }) => ({ entityId, axis, connections }),
  );
  expect(walls).toEqual([
    {
      entityId: "wall-001",
      axis: [
        [0, 0],
        [3, 1],
      ],
      connections: {
        start: [],
        end: [
          { wallId: "wall-002", end: "start" },
          { wallId: "wall-003", end: "start" },
        ],
      },
    },
    {
      entityId: "wall-002",
      axis: [
        [3, 1],
        [4, 0],
      ],
      connections: {
        start: [
          { wallId: "wall-001", end: "end" },
          { wallId: "wall-003", end: "start" },
        ],
        end: [],
      },
    },
    {
      entityId: "wall-003",
      axis: [
        [3, 1],
        [3, -1],
      ],
      connections: {
        start: [
          { wallId: "wall-001", end: "end" },
          { wallId: "wall-002", end: "start" },
        ],
        end: [],
      },
    },
  ]);
});

test("like the kernel, the mock blocks a corner moved beside a wall end it is to be connected to", async () => {
  const backend = connectedCornerBackend();
  await openPlan(backend);

  // The corner of wall-001 and wall-002 goes to (2.5, 0.5); the start of wall-003 lies at (3, 1).
  const result = await backend.moveCorner({
    corner: { wallId: "wall-001", end: "end" },
    target: [2.5, 0.5],
    connections: [{ wallId: "wall-003", end: "start" }],
  });

  expect(result.status === "ok" && result.data.status).toBe("blocked");
  expect(result.status === "ok" && result.data.message).toBe(
    "Die Ecke wurde nicht verschoben: wall wall-001 is connected at its end to the start of wall wall-003, but they do not meet in plan; wall wall-002 is connected at its start to the start of wall wall-003, but they do not meet in plan.",
  );
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.scenes[0].walls[0].axis).toEqual([
    [0, 0],
    [2, 0],
  ]);
  expect(state.status === "ok" && state.data.undo).toBeNull();
});

/**
 * The mock with an L corner: on the Erdgeschoss wall-001 from (0, 0) to (4, 0), 0.24 m thick
 * around its axis, and wall-002 from (4, 0) up to (4, 1), with the reference side `right`, so
 * that its body lies left of its axis, from x = 3.76 to x = 4. Both bodies overlap from
 * (3.76, 0) to (4, 0.12). The plan shows them from x = 0 to 4 and y = −0.12 to 1 at 160 px
 * per metre: the point (x, y) lies at (400 + 160·(x − 2), 300 − 160·(y − 0.44)) px, so 6 px
 * are 0.0375 m.
 */
function lCornerBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      {
        entityId: "wall-002",
        start: { x: 4, y: 0 },
        end: { x: 4, y: 1 },
        measures: { referenceSide: "right" },
      },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

test("at an L corner a click on the body of the wall not selected selects it, also within 6 px of an end point or a long edge of the selected one; where both bodies overlap the selected one opens its palette", async () => {
  const plan = await openPlan(lCornerBackend());
  // (1, 0) on the body of wall-001 only, (3.88, 0.6) on the body of wall-002 only.
  const onWall001 = { clientX: 240, clientY: 370.4 };
  const onWall002 = { clientX: 700.8, clientY: 274.4 };
  // (3.9, 0.14): on the body of wall-002, 3.2 px beside the left long edge of wall-001.
  const besideEdgeOfWall001 = { clientX: 704, clientY: 348 };
  // (3.99, −0.02): on the body of wall-001, 3.6 px from the start of wall-002, beside its body.
  const besideStartOfWall002 = { clientX: 718.4, clientY: 373.6 };
  // (3.9, 0.05): on both bodies.
  const onBoth = { clientX: 704, clientY: 362.4 };
  const highlighted = () => viewportContent(plan)?.highlightedIds;

  fireEvent.click(plan, onWall001);
  fireEvent.click(plan, besideEdgeOfWall001);
  expect(palette()).toBeNull();
  expect(highlighted()).toEqual(["wall-002"]);

  fireEvent.click(plan, besideStartOfWall002);
  expect(palette()).toBeNull();
  expect(highlighted()).toEqual(["wall-001"]);

  fireEvent.click(plan, onBoth);
  expect(paletteEntries()).toEqual(["Verschieben"]);
  expect(highlighted()).toEqual(["wall-001"]);

  fireEvent.keyDown(document.body, { key: "Escape" });
  fireEvent.click(plan, onWall002);
  fireEvent.click(plan, onBoth);
  expect(paletteEntries()).toEqual(["Verschieben"]);
  expect(highlighted()).toEqual(["wall-002"]);
});
