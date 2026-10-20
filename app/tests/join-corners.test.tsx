import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, SceneWall } from "../src/backend/BackendClient";
import {
  MOCK_EMPTY_PLAN,
  MockBackendClient,
  mockProject,
  mockWallMesh,
} from "../src/backend/MockBackendClient";

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/** A wall of the scene from `start` to `end`, without connections. */
function wall(entityId: string, start: [number, number], end: [number, number]): SceneWall {
  return {
    entityId,
    axis: [start, end],
    arcAngle: 0,
    connections: { start: [], end: [] },
    thickness: 0.24,
    height: 2.8,
    referenceOffset: 0.12,
  };
}

/**
 * The project Musterhaus: wall-001 from (0, 0) to (4, 0); wall-002 from (4.5, 0.5) to
 * (4.5, 3), across it but apart from it; wall-003 from (0, 3) to (4, 3), parallel to
 * wall-001. When it opens, the plan of the Erdgeschoss shows them in its middle, around
 * (2.31, 1.5), at about 138.5 px per metre.
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  const walls = [
    wall("wall-001", [0, 0], [4, 0]),
    wall("wall-002", [4.5, 0.5], [4.5, 3]),
    wall("wall-003", [0, 3], [4, 3]),
  ];
  project.scenes = [
    {
      storeyId: "storey-ground",
      meshes: walls.map(({ entityId, axis: [start, end] }) =>
        mockWallMesh(entityId, { x: start[0], y: start[1] }, { x: end[0], y: end[1] }),
      ),
      walls,
      surfaces: [],
      ...MOCK_EMPTY_PLAN,
    },
  ];
  return project;
}

/** Screen positions in the plan of {@link musterhaus}. */
const ON_WALL_001 = { clientX: 357, clientY: 508 };
const ON_WALL_002 = { clientX: 703, clientY: 231 };
const ON_WALL_003 = { clientX: 357, clientY: 92 };

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-19T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await within(screen.getByRole("banner")).findByRole("button", { name: "Wand" });
  return plan;
}

/** Waits until the action `label` is enabled, or greyed out with `enabled` false. */
async function actionWhen(label: string, enabled: boolean): Promise<HTMLElement> {
  const button = await within(screen.getByRole("banner")).findByRole("button", { name: label });
  await waitFor(() => (enabled ? expect(button).toBeEnabled() : expect(button).toBeDisabled()));
  return button;
}

/** The walls of the open project in the mock, by ID. */
async function walls(backend: MockBackendClient): Promise<Record<string, SceneWall>> {
  const state = await backend.projectState();
  if (state.status === "error") {
    throw new Error(state.error.message);
  }
  return Object.fromEntries(
    state.data.scenes.flatMap((scene) => scene.walls).map((wall) => [wall.entityId, wall]),
  );
}

/** The axes of the walls of the open project in the mock, by ID. */
async function axes(backend: MockBackendClient): Promise<Record<string, SceneWall["axis"]>> {
  return Object.fromEntries(
    Object.entries(await walls(backend)).map(([entityId, wall]) => [entityId, wall.axis]),
  );
}

test("„Ecken zusammenfügen“ is on only with exactly two selected walls whose axes are not parallel", async () => {
  const plan = await openPlan(musterhausBackend());

  await actionWhen("Ecken zusammenfügen", false);
  fireEvent.click(plan, ON_WALL_001);
  await actionWhen("Ecken zusammenfügen", false);
  fireEvent.click(plan, { ...ON_WALL_003, shiftKey: true });
  await actionWhen("Ecken zusammenfügen", false);
  fireEvent.click(plan, ON_WALL_002);
  fireEvent.click(plan, { ...ON_WALL_003, shiftKey: true });
  await actionWhen("Ecken zusammenfügen", true);
  fireEvent.click(plan, { ...ON_WALL_001, shiftKey: true });
  await actionWhen("Ecken zusammenfügen", false);
});

test("„Ecken zusammenfügen“ sends both walls, which then end in their corner, and Strg+Z takes it back", async () => {
  const backend = musterhausBackend();
  const joinCorners = vi.spyOn(backend, "joinCorners");
  const plan = await openPlan(backend);

  fireEvent.click(plan, ON_WALL_001);
  fireEvent.click(plan, { ...ON_WALL_002, shiftKey: true });
  fireEvent.click(await actionWhen("Ecken zusammenfügen", true));

  expect(joinCorners).toHaveBeenCalledOnce();
  expect(joinCorners).toHaveBeenCalledWith(["wall-001", "wall-002"]);
  expect(
    await actionWhen("Rückgängig", true).then((button) => button.getAttribute("title")),
  ).toBe("Rückgängig: Ecken zusammenfügen (Strg+Z)");
  expect(await axes(backend)).toMatchObject({
    "wall-001": [
      [0, 0],
      [4.5, 0],
    ],
    "wall-002": [
      [4.5, 0],
      [4.5, 3],
    ],
  });
  expect((await walls(backend))["wall-001"].connections).toEqual({
    start: [],
    end: [{ wallId: "wall-002", end: "start" }],
  });

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });

  await waitFor(async () =>
    expect(await axes(backend)).toMatchObject({
      "wall-001": [
        [0, 0],
        [4, 0],
      ],
      "wall-002": [
        [4.5, 0.5],
        [4.5, 3],
      ],
    }),
  );
});
