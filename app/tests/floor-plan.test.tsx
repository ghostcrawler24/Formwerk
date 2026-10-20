import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  mockWallMesh,
} from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";

afterEach(() => {
  vi.restoreAllMocks();
});

/** The mock with the project Musterhaus, whose ground storey has the walls `walls`. */
function musterhausBackend(...walls: ReturnType<typeof mockWallMesh>[]): MockBackendClient {
  const project = mockProject("C:\\Projekte\\Musterhaus", "Musterhaus");
  project.scenes = [{ storeyId: "storey-ground", meshes: walls, walls: [] }];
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
    await screen.findByRole("tab", { name: "Grundriss Erdgeschoss", selected: true }),
  ).toBeInTheDocument();
  const plan = screen.getByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]);
});

/**
 * The mock with Musterhaus of three Storeys, in the file not in the order of their
 * elevation: Obergeschoss (2.8 m) with wall-003, Keller (−2.8 m) with wall-001, Erdgeschoss
 * (0 m) with wall-002.
 */
function threeStoreysBackend(): MockBackendClient {
  const project = mockProject("C:\\Projekte\\Musterhaus", "Musterhaus");
  project.storeys = [
    { id: "storey-upper", name: "Obergeschoss", elevation: 2.8, height: 3 },
    { id: "storey-cellar", name: "Keller", elevation: -2.8, height: 2.8 },
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
  ];
  project.scenes = [
    mockStoreyScene("storey-upper", [
      { entityId: "wall-003", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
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
  fireEvent.click(await screen.findByRole("tab", { name: title }));
  return screen.getByRole("img", { name: title });
}

test("each floor plan shows the Storey directly below by elevation pale, the lowest none", async () => {
  await openMusterhaus(threeStoreysBackend());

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

test("after a new wall in the Storey below, the plan above shows it pale", async () => {
  // jsdom lays nothing out: the plan gets 800 × 600 px, so that it takes clicks.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
  await openMusterhaus(threeStoreysBackend());

  const ground = await showPlan("Grundriss Erdgeschoss");
  fireEvent.click(await within(screen.getByRole("banner")).findByRole("button", { name: "Wand" }));
  fireEvent.click(ground, { clientX: 100, clientY: 100 });
  fireEvent.click(ground, { clientX: 100, clientY: 500 });
  await waitFor(() =>
    expect(viewportContent(ground)?.objectIds).toEqual(["wall-002", "wall-004"]),
  );

  const upper = await showPlan("Grundriss Obergeschoss");
  expect(viewportContent(upper)?.underlayIds).toEqual(["wall-002", "wall-004"]);
});

test("the status bar shows the scale of the plan at 96 px per inch, and it follows the zoom", async () => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
  // Two walls of 4 m, 3 m apart, 0.24 m thick: 4 m × 3.24 m fill 80 % of the height, at
  // 148.1 px per metre; a metre on the screen is 3779.5 px at 96 px per inch, so 1:26.
  await openMusterhaus(
    musterhausBackend(
      mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 }),
      mockWallMesh("wall-002", { x: 0, y: 3 }, { x: 4, y: 3 }),
    ),
  );
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  const status = screen.getByRole("contentinfo");
  expect(within(status).getByText("1:26")).toBeInTheDocument();

  // Ten notches further away: 148.1 / e^1.5 = 33.1 px per metre, 1:114.
  fireEvent.wheel(plan, { deltaY: 1000, clientX: 400, clientY: 300 });
  expect(within(status).getByText("1:114")).toBeInTheDocument();
  expect(viewportContent(plan)?.gridSpacing).toBe(1);
});
