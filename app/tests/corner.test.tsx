import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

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

/** On the body of wall-002, far from its ends and 5 px beside its reference line. */
const ON_WALL_002: Metres = { x: 3, y: -0.031 };
/** (3.99375, 0), 1 px from the end (4, 0) of wall-002 and on its body. */
const AT_END_OF_WALL_002: Metres = { x: 3.994, y: 0 };
/** (4.40625, 0.50625), to the millimetre (4.406, 0.506). */
const TARGET: Metres = { x: 4.406, y: 0.506 };

/** The middle of the view in {@link musterhausBackend} and {@link connectedCornerBackend}. */
const CENTRE: Metres = { x: 2, y: 0 };

/**
 * Where `point` lies on the screen in the plan, which shows `centre` in its middle (by
 * default {@link CENTRE}).
 */
function at(plan: HTMLElement, point: Metres, centre: Metres = CENTRE) {
  return clientPoint(plan, point, centre);
}

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** The Pet Palette beside the click on a hotspot, if open (#143). */
function palette(): HTMLElement | null {
  return screen.queryByRole("toolbar", { name: "Pet Palette" });
}

/** Selects wall-002 and clicks at its end, which starts „Ecke verschieben“ directly. */
function startAtEnd(plan: HTMLElement): void {
  fireEvent.click(plan, at(plan, ON_WALL_002));
  fireEvent.click(plan, at(plan, AT_END_OF_WALL_002));
}

test("a click on an end point of a selected wall starts „Ecke verschieben“ directly, the Pet Palette beside it; a click on its body starts a move", async () => {
  const plan = await openPlan(musterhausBackend());
  const statusbar = screen.getByRole("contentinfo");

  startAtEnd(plan);
  expect(palette()).not.toBeNull();
  expect(statusbar).toHaveTextContent("Neues Ende klicken, Escape bricht ab.");

  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(palette()).toBeNull();
  fireEvent.click(plan, at(plan, ON_WALL_002));
  expect(palette()).not.toBeNull();
  expect(statusbar).toHaveTextContent("Zielpunkt klicken, Escape bricht ab.");
});

test("a click on the end and one more click move the end to the click to the millimetre, with the wall with its new end as preview between them; Rückgängig names the step", async () => {
  const backend = musterhausBackend();
  const moveCorner = vi.spyOn(backend, "moveCorner");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  startAtEnd(plan);

  expect(palette()).not.toBeNull();
  expect(statusbar).toHaveTextContent("Neues Ende klicken, Escape bricht ab.");
  fireEvent.pointerMove(plan, { ...at(plan, TARGET), pointerId: 1 });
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
  fireEvent.click(plan, at(plan, TARGET));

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

  startAtEnd(plan);
  fireEvent.pointerMove(plan, { ...at(plan, TARGET), pointerId: 1 });
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  expect(screen.getByRole("contentinfo")).not.toHaveTextContent("Neues Ende klicken");

  fireEvent.click(plan, at(plan, AT_END_OF_WALL_002));
  // (4, 0), the end itself.
  fireEvent.click(plan, at(plan, { x: 4, y: 0 }));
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

test("a connected corner with both walls selected takes the connected wall along in the preview, and a target near a wall end snaps onto it and connects the corner there", async () => {
  const backend = connectedCornerBackend();
  const moveCorner = vi.spyOn(backend, "moveCorner");
  const plan = await openPlan(backend);
  // Selects wall-001 on its body and wall-002 at (3.75, −0.03) with it, then starts at 1 px
  // before the end (2, 0) of wall-001.
  fireEvent.click(plan, at(plan, { x: 1, y: 0 }));
  fireEvent.click(plan, { ...at(plan, { x: 3.75, y: -0.031 }), shiftKey: true });
  fireEvent.click(plan, at(plan, { x: 1.994, y: 0 }));

  // 3 px right of and above the start (3, 1) of wall-003, within the snap radius of 10 px.
  const nearWall003: Metres = { x: 3.019, y: 1.019 };
  fireEvent.pointerMove(plan, { ...at(plan, nearWall003), pointerId: 1 });
  // Both walls of the corner end exactly at the start of wall-003: wall-001 from (0, 0),
  // wall-002 up to (4, 0). Besides them the preview has the snap marker of the drawing aid.
  const preview = viewportContent(plan)?.preview ?? [];
  expect(preview.filter((shape) => shape.kind === "snapMarker")).toEqual([
    { kind: "snapMarker", snap: "endpoint", point: { x: 3, y: 1 }, text: "Endpunkt" },
  ]);
  // Without the shapes of the drawing aid: snap marker and label (#107).
  const aid: string[] = ["snapMarker", "label"];
  const axes = preview.filter((shape) => !aid.includes(shape.kind)).map((shape) => {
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
  fireEvent.click(plan, at(plan, nearWall003));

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

test("the corner of a wall selected alone leaves its partner that is not selected in place: the preview shows only the selected wall, and the move names the partner as staying", async () => {
  const backend = connectedCornerBackend();
  const moveCorner = vi.spyOn(backend, "moveCorner");
  const plan = await openPlan(backend);
  // Selects wall-001 on its body, then starts at 1 px before its end (2, 0).
  fireEvent.click(plan, at(plan, { x: 1, y: 0 }));
  fireEvent.click(plan, at(plan, { x: 1.994, y: 0 }));

  // (2, 1), free of other walls.
  const free: Metres = { x: 2, y: 1 };
  fireEvent.pointerMove(plan, { ...at(plan, free), pointerId: 1 });
  const outlines = (viewportContent(plan)?.preview ?? []).filter(
    (shape) => shape.kind === "polygon",
  );
  // Only wall-001 with its new end; wall-002 stays as the plan shows it.
  expect(outlines).toHaveLength(1);
  fireEvent.click(plan, at(plan, free));

  expect(moveCorner).toHaveBeenCalledExactlyOnceWith({
    corner: { wallId: "wall-001", end: "end" },
    target: [2, 1],
    connections: [],
    staying: ["wall-002"],
  });
  // The mock, like the kernel, leaves wall-002 in place and dissolves the connection.
  await waitFor(async () => {
    const state = await backend.projectState();
    const walls = state.status === "ok" ? state.data.scenes[0].walls : [];
    expect(walls.slice(0, 2).map(({ entityId, axis, connections }) => ({ entityId, axis, connections }))).toEqual([
      {
        entityId: "wall-001",
        axis: [
          [0, 0],
          [2, 1],
        ],
        connections: { start: [], end: [] },
      },
      {
        entityId: "wall-002",
        axis: [
          [2, 0],
          [4, 0],
        ],
        connections: { start: [], end: [] },
      },
    ]);
  });
});

test("a target within 10 px of the reference line of a wall, between its ends, snaps onto the line and connects the corner there as T", async () => {
  const backend = connectedCornerBackend();
  const moveCorner = vi.spyOn(backend, "moveCorner");
  const plan = await openPlan(backend);
  // Selects wall-002 at (3.75, −0.03), then starts at 1 px before its end (4, 0).
  fireEvent.click(plan, at(plan, { x: 3.75, y: -0.031 }));
  fireEvent.click(plan, at(plan, AT_END_OF_WALL_002));

  // (3.03125, 0.5): 5 px right of the reference line of wall-003 from (3, 1) to (3, −1).
  const nearWall003: Metres = { x: 3.031, y: 0.5 };
  fireEvent.pointerMove(plan, { ...at(plan, nearWall003), pointerId: 1 });
  fireEvent.click(plan, at(plan, nearWall003));

  expect(moveCorner).toHaveBeenCalledExactlyOnceWith({
    corner: { wallId: "wall-002", end: "end" },
    target: [3, 0.5],
    connections: [],
    bodies: ["wall-003"],
  });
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

/** The middle of the view in {@link lCornerBackend}: the middle of its walls. */
const L_CENTRE: Metres = { x: 2, y: 0.44 };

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
        measures: { referenceOffset: 0.24 },
      },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

test("at an L corner a click on the body of the wall not selected selects it, also within 6 px of an end point of the selected one or beside its long edge; where both bodies overlap the selected one starts a move", async () => {
  const plan = await openPlan(lCornerBackend());
  // (1, 0) on the body of wall-001 only, (3.88, 0.6) on the body of wall-002 only.
  const onWall001: Metres = { x: 1, y: 0 };
  const onWall002: Metres = { x: 3.88, y: 0.6 };
  // (3.9, 0.14): on the body of wall-002, 3.2 px beside the left long edge of wall-001.
  const besideEdgeOfWall001: Metres = { x: 3.9, y: 0.14 };
  // (3.99, −0.02): on the body of wall-001, 3.6 px from the start of wall-002, beside its body.
  const besideStartOfWall002: Metres = { x: 3.99, y: -0.02 };
  // (3.9, 0.05): on both bodies.
  const onBoth: Metres = { x: 3.9, y: 0.05 };
  const highlighted = () => viewportContent(plan)?.highlightedIds;
  const statusbar = screen.getByRole("contentinfo");

  fireEvent.click(plan, at(plan, onWall001, L_CENTRE));
  fireEvent.click(plan, at(plan, besideEdgeOfWall001, L_CENTRE));
  expect(palette()).toBeNull();
  expect(highlighted()).toEqual(["wall-002"]);

  fireEvent.click(plan, at(plan, besideStartOfWall002, L_CENTRE));
  expect(palette()).toBeNull();
  expect(highlighted()).toEqual(["wall-001"]);

  fireEvent.click(plan, at(plan, onBoth, L_CENTRE));
  expect(statusbar).toHaveTextContent("Zielpunkt klicken, Escape bricht ab.");
  expect(highlighted()).toEqual(["wall-001"]);

  fireEvent.keyDown(document.body, { key: "Escape" });
  fireEvent.click(plan, at(plan, onWall002, L_CENTRE));
  expect(highlighted()).toEqual(["wall-002"]);
  fireEvent.click(plan, at(plan, onBoth, L_CENTRE));
  expect(statusbar).toHaveTextContent("Zielpunkt klicken, Escape bricht ab.");
  expect(highlighted()).toEqual(["wall-002"]);
});
