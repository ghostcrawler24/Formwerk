import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import {
  MOCK_EMPTY_PLAN,
  MockBackendClient,
  mockProject,
  mockWallMesh,
} from "../src/backend/MockBackendClient";
import { viewportContent, type ViewportGridLine } from "../src/viewport";

afterEach(() => {
  vi.restoreAllMocks();
});

/** The mock with the project Musterhaus, whose ground storey has the walls `walls`. */
function musterhausBackend(...walls: ReturnType<typeof mockWallMesh>[]): MockBackendClient {
  const project = mockProject("C:\\Projekte\\Musterhaus", "Musterhaus");
  project.scenes = [
    { storeyId: "storey-ground", meshes: walls, walls: [], surfaces: [], ...MOCK_EMPTY_PLAN },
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
    await screen.findByRole("tab", { name: "Grundriss Erdgeschoss", selected: true }),
  ).toBeInTheDocument();
  const plan = screen.getByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]);
});

/** The spacings of the vertical lines of `lines` (x = const) in m, without repeats. */
function verticalSpacings(lines: readonly ViewportGridLine[]): Set<number> {
  const xs = lines
    .filter(([start, end]) => Math.abs(start.x - end.x) < 1e-9)
    .map(([start]) => start.x)
    .sort((a, b) => a - b);
  return new Set(xs.slice(1).map((x, index) => Math.round((x - xs[index]) * 1e6) / 1e6));
}

test("the status bar shows the scale of the plan at 96 px per inch; it and the construction grid follow the zoom, and the scale goes when the plan closes (#87)", async () => {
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
  // The construction grid of M3.2 (1 m, minor 0.1 m = 14.8 px) shows both families.
  let grid = viewportContent(plan)?.grid;
  expect(verticalSpacings(grid?.major ?? [])).toEqual(new Set([1]));
  expect(grid?.minor.length).toBeGreaterThan(0);

  // Ten notches further away: 148.1 / e^1.5 = 33.1 px per metre, 1:114. The minor lines,
  // now 3.3 px apart, are gone; the major lines, 33 px apart, stay.
  fireEvent.wheel(plan, { deltaY: 1000, clientX: 400, clientY: 300 });
  expect(within(status).getByText("1:114")).toBeInTheDocument();
  grid = viewportContent(plan)?.grid;
  expect(grid?.minor).toEqual([]);
  expect(verticalSpacings(grid?.major ?? [])).toEqual(new Set([1]));

  // Closing the tab gives the field back: no scale in the status bar.
  fireEvent.click(screen.getByRole("button", { name: "Grundriss Erdgeschoss schließen" }));
  expect(within(status).queryByText(/^1:\d+$/)).toBeNull();
});
