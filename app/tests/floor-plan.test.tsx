import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import {
  MOCK_EMPTY_PLAN,
  MockBackendClient,
  mockProject,
  mockWallMesh,
} from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";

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
