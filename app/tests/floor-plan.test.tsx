import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectViewOverride } from "../src/backend/BackendClient";
import {
  MOCK_EMPTY_PLAN,
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  mockWallMesh,
  type MockWall,
} from "../src/backend/MockBackendClient";
import { viewportContent, type ViewportGridLine } from "../src/viewport";
import { clientPoint } from "./planSupport";
import { findToolButton } from "./shellButtons";

afterEach(() => {
  vi.restoreAllMocks();
});

/** The mock with the project Musterhaus, whose ground storey has the walls `walls`. */
function musterhausBackend(...walls: ReturnType<typeof mockWallMesh>[]): MockBackendClient {
  const project = mockProject("C:\\Projekte\\Musterhaus", "Musterhaus");
  project.scenes = [
    {
      storeyId: "storey-ground",
      parts: [],
      meshes: walls,
      walls: [],
      surfaces: [],
      ...MOCK_EMPTY_PLAN,
    },
  ];
  return new MockBackendClient({
    recentProjects: [
      { folder: project.folder, name: project.name, lastOpened: "2026-10-18T09:30:00Z" },
    ],
    folders: { [project.folder]: { project } },
  });
}

async function openMusterhaus(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
}

test("the tab of the ground storey is titled „Grundriss Erdgeschoss“ and its viewport shows the scene from the backend", async () => {
  await openMusterhaus(
    musterhausBackend(
      mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 }),
      mockWallMesh("wall-002", { x: 4, y: 0 }, { x: 4, y: 3 }),
    ),
  );

  expect(
    await screen.findByRole("tab", { name: "Grundriss Erdgeschoss · main", selected: true }),
  ).toBeInTheDocument();
  const plan = screen.getByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]);
});

/*
 * Durchscheinen (#85): jeder Grundriss zeigt den Storey direkt darunter blass.
 */

/**
 * The mock with Musterhaus of three Storeys, in the file not in the order of their
 * elevation: Obergeschoss (2.8 m) with the walls `upper`, Keller (−2.8 m) with wall-001,
 * Erdgeschoss (0 m) with wall-002 on y = 1. The View Overrides `viewOverrides` draw in their
 * floor plans, `view-001` to `view-003` from the lowest.
 */
function threeStoreysBackend(
  upper: MockWall[] = [],
  viewOverrides: ProjectViewOverride[] = [],
): MockBackendClient {
  const project = mockProject("C:\\Projekte\\Musterhaus", "Musterhaus");
  project.storeys = [
    { id: "storey-upper", name: "Obergeschoss", elevation: 2.8, height: 3 },
    { id: "storey-cellar", name: "Keller", elevation: -2.8, height: 2.8 },
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
  ];
  project.views = [
    { id: "view-001", viewType: "floorPlan", name: "Keller", storeyId: "storey-cellar" },
    { id: "view-002", viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
    { id: "view-003", viewType: "floorPlan", name: "Obergeschoss", storeyId: "storey-upper" },
  ];
  project.viewOverrides = viewOverrides;
  project.scenes = [
    mockStoreyScene("storey-upper", upper),
    mockStoreyScene("storey-cellar", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
    mockStoreyScene("storey-ground", [
      { entityId: "wall-002", start: { x: 0, y: 1 }, end: { x: 4, y: 1 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [
      { folder: project.folder, name: project.name, lastOpened: "2026-10-18T09:30:00Z" },
    ],
    folders: { [project.folder]: { project } },
  });
}

/** Shows the tab `title` and returns its plan. */
async function showPlan(title: string): Promise<HTMLElement> {
  fireEvent.click(await screen.findByRole("tab", { name: `${title} · main` }));
  return screen.getByRole("img", { name: title });
}

/** Switches the wall tool on; the topbar offers it once the plan is there. */
async function chooseWallTool(): Promise<void> {
  fireEvent.click(await findToolButton("Wand"));
}

test("each floor plan shows the Storey directly below by elevation pale, the lowest none", async () => {
  await openMusterhaus(
    threeStoreysBackend([{ entityId: "wall-003", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } }]),
  );

  const upper = await showPlan("Grundriss Obergeschoss");
  expect(viewportContent(upper)).toMatchObject({
    objectIds: ["wall-003"],
    underlayIds: ["wall-002"],
  });
  const ground = await showPlan("Grundriss Erdgeschoss");
  expect(viewportContent(ground)).toMatchObject({
    objectIds: ["wall-002"],
    underlayIds: ["wall-001"],
  });
  const cellar = await showPlan("Grundriss Keller");
  expect(viewportContent(cellar)).toMatchObject({ objectIds: ["wall-001"], underlayIds: [] });
});

test("the pale Storey below is all there, whatever a View Override hides in its own floor plan", async () => {
  await openMusterhaus(
    threeStoreysBackend([], [
      {
        id: "override-001",
        viewId: "view-002",
        entityId: "wall-002",
        values: [{ key: "visibility", value: "hidden" }],
      },
    ]),
  );

  const ground = await showPlan("Grundriss Erdgeschoss");
  expect(viewportContent(ground)).toMatchObject({ objectIds: [], underlayIds: ["wall-001"] });
  const upper = await showPlan("Grundriss Obergeschoss");
  expect(viewportContent(upper)).toMatchObject({ objectIds: [], underlayIds: ["wall-002"] });
});

test("the pale Storey below cannot be selected, by click or rectangle, nor snapped to", async () => {
  // jsdom lays nothing out: the plan gets 800 × 600 px. The Obergeschoss is empty, so it
  // shows the project origin in its middle at 50 px per metre: the point (x, y) lies at
  // (400 + 50·x, 300 − 50·y) px; wall-002 below on y = 1 at y = 250 px.
  const backend = threeStoreysBackend();
  const createWall = vi.spyOn(backend, "createWall");
  await openMusterhaus(backend);
  const upper = await showPlan("Grundriss Obergeschoss");
  expect(viewportContent(upper)?.underlayIds).toEqual(["wall-002"]);

  // „Auswahl“: a click on wall-002 at (2, 1) and a rectangle over it select nothing.
  fireEvent.click(
    await findToolButton("Auswahl"),
  );
  fireEvent.click(upper, clientPoint(upper, { x: 2, y: 1 }));
  expect(viewportContent(upper)?.highlightedIds).toEqual([]);
  fireEvent.pointerDown(upper, {
    button: 0,
    buttons: 1,
    ...clientPoint(upper, { x: -1, y: 2 }),
    pointerId: 1,
  });
  fireEvent.pointerMove(upper, { buttons: 1, ...clientPoint(upper, { x: 3, y: 0 }), pointerId: 1 });
  fireEvent.pointerUp(upper, {
    button: 0,
    buttons: 0,
    ...clientPoint(upper, { x: 3, y: 0 }),
    pointerId: 1,
  });
  fireEvent.click(upper, { button: 0, ...clientPoint(upper, { x: 3, y: 0 }) });
  expect(viewportContent(upper)?.highlightedIds).toEqual([]);

  // „Wand“: a click 1 px beside the end point (0, 1) below starts the wall where it is.
  await chooseWallTool();
  fireEvent.click(upper, clientPoint(upper, { x: 0.02, y: 0.98 }));
  fireEvent.click(upper, clientPoint(upper, { x: 0.02, y: 2.98 }));
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({
    start: [0.02, 0.98],
    end: [0.02, 2.98],
    connections: { start: [], end: [] },
  });
});

test("after a new wall in the Storey below, the plan above shows it pale", async () => {
  // jsdom lays nothing out: the plan gets 800 × 600 px, so that it takes clicks.
  await openMusterhaus(threeStoreysBackend());

  const ground = await showPlan("Grundriss Erdgeschoss");
  await chooseWallTool();
  // The plan shows the wall (0, 1) to (4, 1) in its middle at 160 px per metre.
  const centre = { x: 2, y: 1 };
  fireEvent.click(ground, clientPoint(ground, { x: 0.125, y: 2.25 }, centre));
  fireEvent.click(ground, clientPoint(ground, { x: 0.125, y: -0.25 }, centre));
  await waitFor(() => expect(viewportContent(ground)?.objectIds).toHaveLength(2));
  const groundIds = viewportContent(ground)?.objectIds;

  const upper = await showPlan("Grundriss Obergeschoss");
  expect(viewportContent(upper)?.underlayIds).toEqual(groundIds);
});

/** The spacings of the vertical lines of `lines` (x = const) in m, without repeats. */
function verticalSpacings(lines: readonly ViewportGridLine[]): Set<number> {
  const xs = lines
    .filter(([start, end]) => Math.abs(start.x - end.x) < 1e-9)
    .map(([start]) => start.x)
    .sort((a, b) => a - b);
  return new Set(xs.slice(1).map((x, index) => Math.round((x - xs[index]) * 1e6) / 1e6));
}

test("the status bar shows the zoom of the plan in percent of the paper size at 1:100 and 96 px per inch; it and the construction grid follow the zoom, and the zoom goes when the plan closes (#87, #193)", async () => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  // Two walls of 4 m, 3 m apart, 0.24 m thick: 4 m × 3.24 m fill 80 % of the height, at
  // 148.1 px per metre; a metre on paper at 1:100 is 37.8 px at 96 px per inch, so 392 %.
  await openMusterhaus(
    musterhausBackend(
      mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 }),
      mockWallMesh("wall-002", { x: 0, y: 3 }, { x: 4, y: 3 }),
    ),
  );
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  const status = screen.getByRole("contentinfo");
  expect(within(status).getByLabelText("Zoom")).toHaveTextContent("392 %");
  // The construction grid of M3.2 (1 m, minor 0.1 m = 14.8 px) shows both families.
  let grid = viewportContent(plan)?.grid;
  expect(verticalSpacings(grid?.major ?? [])).toEqual(new Set([1]));
  expect(grid?.minor.length).toBeGreaterThan(0);

  // Ten notches further away: 148.1 / e^1.5 = 33.1 px per metre, 87 %. The minor lines,
  // now 3.3 px apart, are gone; the major lines, 33 px apart, stay.
  // Zooming in the middle of the view, the middle of the two walls.
  const middle = { x: 2, y: 1.5 };
  fireEvent.wheel(plan, { deltaY: 1000, ...clientPoint(plan, middle, middle) });
  expect(within(status).getByLabelText("Zoom")).toHaveTextContent("87 %");
  // The grid follows with the camera, at the next frame.
  await waitFor(() => expect(viewportContent(plan)?.grid?.minor).toEqual([]));
  grid = viewportContent(plan)?.grid;
  expect(verticalSpacings(grid?.major ?? [])).toEqual(new Set([1]));

  // Closing the tab gives the field back: no zoom and no paper scale in the status bar.
  fireEvent.click(screen.getByRole("button", { name: "Grundriss Erdgeschoss · main schließen" }));
  expect(within(status).queryByLabelText("Zoom")).toBeNull();
  expect(within(status).queryByRole("combobox", { name: "Maßstab" })).toBeNull();
});
