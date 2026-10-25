import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  type MockWall,
} from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { findToolButton, toolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of its walls, (2, 0.25). */
const PLAN_CENTRE = { x: 2, y: 0.25 };

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (4, 0),
 * 0.24 m thick around its axis, and wall-002 from (4, 0) up to (4, 0.62) with the reference
 * side `right`, connected to wall-001 at (4, 0). Walls `more` follow; those crossing wall-001
 * from y = −0.1 to 0.5 keep the plan from x = 0 to 4 and y = −0.12 to 0.62 at 160 px per
 * metre: the point (x, y) lies at (400 + 160·(x − 2), 300 − 160·(y − 0.25)) px.
 */
function musterhausBackend(...more: MockWall[]): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    {
      entityId: "wall-002",
      start: { x: 4, y: 0 },
      end: { x: 4, y: 0.62 },
      measures: { referenceOffset: 0.24 },
    },
    ...more,
  ]);
  scene.walls[0].connections.end.push({ wallId: "wall-002", end: "start" });
  scene.walls[1].connections.start.push({ wallId: "wall-001", end: "end" });
  project.scenes = [scene];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** A wall crossing wall-001 at (x, 0), from y = −0.1 to 0.5. */
function crossingAt(entityId: string, x: number): MockWall {
  return { entityId, start: { x, y: -0.1 }, end: { x, y: 0.5 } };
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** The outline of a wall 0.24 m thick around its axis on y = 0 from `fromX` to `toX`. */
function outline(fromX: number, toX: number): PreviewShape {
  const point = (x: number, y: number) => ({ x: expect.closeTo(x, 9), y: expect.closeTo(y, 9) });
  return {
    kind: "polygon",
    points: [point(fromX, -0.12), point(toX, -0.12), point(toX, 0.12), point(fromX, 0.12)],
  };
}

async function sceneWalls(backend: MockBackendClient) {
  const state = await backend.projectState();
  return state.status === "ok" ? state.data.scenes[0].walls : [];
}

test("with Strg held over the overhang beyond a crossing wall, the preview marks what falls away, and Strg+Klick trims it as the Undo Step „Stutzen“", async () => {
  const backend = musterhausBackend(crossingAt("wall-003", 3));
  const trimWall = vi.spyOn(backend, "trimWall");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 3.5, y: 0.05 }, PLAN_CENTRE), pointerId: 1, ctrlKey: true });

  expect(viewportContent(plan)?.preview).toEqual([outline(3, 4)]);
  expect(statusbar).toHaveTextContent("Klicken schneidet den markierten Teil der Wand ab.");

  // Without Strg, nothing is marked.
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 3.5, y: 0.05 }, PLAN_CENTRE), pointerId: 1 });
  expect(viewportContent(plan)?.preview).toEqual([]);

  fireEvent.click(plan, { ...clientPoint(plan, { x: 3.5, y: 0.05 }, PLAN_CENTRE), ctrlKey: true });

  expect(trimWall).toHaveBeenCalledExactlyOnceWith({
    wallId: "wall-001",
    point: [expect.closeTo(3.5, 6), expect.closeTo(0.05, 6)],
  });
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", "Rückgängig: Stutzen (Strg+Z)"),
  );
  // The click selected nothing.
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
  const walls = await sceneWalls(backend);
  expect(walls.find((wall) => wall.entityId === "wall-001")).toMatchObject({
    axis: [
      [0, 0],
      [3, 0],
    ],
    connections: { start: [], end: [], endOnBody: ["wall-003"] },
  });
  expect(walls.find((wall) => wall.entityId === "wall-002")?.connections.start).toEqual([]);
  expect(walls.find((wall) => wall.entityId === "wall-003")?.connections.body).toEqual([
    { wallId: "wall-001", end: "end" },
  ]);
});

test("Strg+Alt over the overhang marks nothing, and Strg+Alt+Klick is the Spritze, not „Stutzen“", async () => {
  const backend = musterhausBackend(crossingAt("wall-003", 3));
  const trimWall = vi.spyOn(backend, "trimWall");
  const sprayToolPresets = vi.spyOn(backend, "sprayToolPresets");
  const plan = await openPlan(backend);

  // The Spritze needs settings picked up (#199).
  fireEvent.click(plan, { ...clientPoint(plan, { x: 3.5, y: 0.05 }, PLAN_CENTRE), altKey: true });
  await waitFor(() => expect(toolButton("Wand")).toHaveAttribute("aria-pressed", "true"));
  fireEvent.click(toolButton("Auswahl"));

  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 3.5, y: 0.05 }, PLAN_CENTRE), pointerId: 1, ctrlKey: true, altKey: true });
  expect(viewportContent(plan)?.preview).toEqual([]);

  fireEvent.click(plan, { ...clientPoint(plan, { x: 3.5, y: 0.05 }, PLAN_CENTRE), ctrlKey: true, altKey: true });

  await waitFor(() => expect(sprayToolPresets).toHaveBeenCalledExactlyOnceWith("wall-001"));
  expect(trimWall).not.toHaveBeenCalled();
  const walls = await sceneWalls(backend);
  expect(walls.find((wall) => wall.entityId === "wall-001")?.axis).toEqual([
    [0, 0],
    [4, 0],
  ]);
});

test("Strg+Klick between two crossing walls trims the middle piece, and the wall falls into two", async () => {
  const backend = musterhausBackend(crossingAt("wall-003", 1), crossingAt("wall-004", 3));
  const plan = await openPlan(backend);

  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 2, y: -0.05 }, PLAN_CENTRE), pointerId: 1, ctrlKey: true });
  expect(viewportContent(plan)?.preview).toEqual([outline(1, 3)]);
  fireEvent.click(plan, { ...clientPoint(plan, { x: 2, y: -0.05 }, PLAN_CENTRE), ctrlKey: true });

  await waitFor(async () => expect(await sceneWalls(backend)).toHaveLength(5));
  const walls = await sceneWalls(backend);
  expect(walls.find((wall) => wall.entityId === "wall-001")).toMatchObject({
    axis: [
      [0, 0],
      [1, 0],
    ],
    connections: { start: [], end: [], endOnBody: ["wall-003"] },
  });
  expect(walls.find((wall) => wall.entityId === "wall-005")).toMatchObject({
    axis: [
      [3, 0],
      [4, 0],
    ],
    connections: {
      start: [],
      end: [{ wallId: "wall-002", end: "start" }],
      startOnBody: ["wall-004"],
    },
  });
  expect(walls.find((wall) => wall.entityId === "wall-002")?.connections.start).toEqual([
    { wallId: "wall-005", end: "end" },
  ]);
});

test("after the middle piece is trimmed, both parts of the wall are selected instead of the selection (US 132)", async () => {
  const backend = musterhausBackend(crossingAt("wall-003", 1), crossingAt("wall-004", 3));
  const plan = await openPlan(backend);
  // wall-002 selected, by a click on its body left of its axis.
  fireEvent.click(plan, clientPoint(plan, { x: 3.88, y: 0.4 }, PLAN_CENTRE));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);

  fireEvent.click(plan, { ...clientPoint(plan, { x: 2, y: -0.05 }, PLAN_CENTRE), ctrlKey: true });

  await waitFor(() =>
    expect([...(viewportContent(plan)?.highlightedIds ?? [])].sort()).toEqual([
      "wall-001",
      "wall-005",
    ]),
  );
});

test("without a crossing wall, Strg over the wall shows a hint instead of a preview, and Strg+Klick changes nothing", async () => {
  const backend = musterhausBackend();
  const trimWall = vi.spyOn(backend, "trimWall");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 2, y: 0.05 }, PLAN_CENTRE), pointerId: 1, ctrlKey: true });

  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(statusbar).toHaveTextContent(
    "Keine andere Wand kreuzt diese Wand, es gibt nichts zu stutzen.",
  );

  fireEvent.click(plan, { ...clientPoint(plan, { x: 2, y: 0.05 }, PLAN_CENTRE), ctrlKey: true });

  expect(trimWall).not.toHaveBeenCalled();
  expect(statusbar).toHaveTextContent(
    "Keine andere Wand kreuzt diese Wand, es gibt nichts zu stutzen.",
  );
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
});
