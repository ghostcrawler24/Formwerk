import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, SceneWall } from "../src/backend/BackendClient";
import {
  MOCK_EMPTY_PLAN,
  MockBackendClient,
  mockProject,
  mockWallMesh,
} from "../src/backend/MockBackendClient";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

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
    floor: 0,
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
      parts: [],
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
const ON_WALL_001: Metres = { x: 2, y: 0 };
const ON_WALL_002: Metres = { x: 4.5, y: 2 };
const ON_WALL_003: Metres = { x: 2, y: 3 };
/** (4.5, 0.5), the start of wall-002, which a click on it snaps to. */
const AT_START_OF_WALL_002: Metres = { x: 4.5, y: 0.5 };
/** (4, 3), the end of wall-003, away from wall-002. */
const AT_END_OF_WALL_003: Metres = { x: 4, y: 3 };

/** The middle of the view in {@link musterhaus}: the middle of the walls. */
const CENTRE: Metres = { x: 2.31, y: 1.5 };

/** Where `point` lies on the screen in the plan of {@link musterhaus}. */
function at(plan: HTMLElement, point: Metres) {
  return clientPoint(plan, point, CENTRE);
}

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
  await findToolButton("Wand");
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

test("„Schnittpunkt“ is on only with exactly two selected walls whose axes are not parallel", async () => {
  const plan = await openPlan(musterhausBackend());

  await actionWhen("Schnittpunkt", false);
  fireEvent.click(plan, at(plan, ON_WALL_001));
  await actionWhen("Schnittpunkt", false);
  fireEvent.click(plan, { ...at(plan, ON_WALL_003), shiftKey: true });
  await actionWhen("Schnittpunkt", false);
  fireEvent.click(plan, at(plan, ON_WALL_002));
  fireEvent.click(plan, { ...at(plan, ON_WALL_003), shiftKey: true });
  await actionWhen("Schnittpunkt", true);
  fireEvent.click(plan, { ...at(plan, ON_WALL_001), shiftKey: true });
  await actionWhen("Schnittpunkt", false);
});

test("„Schnittpunkt“ sends both walls, which then end in their corner, and Strg+Z takes it back", async () => {
  const backend = musterhausBackend();
  const joinCorners = vi.spyOn(backend, "joinCorners");
  const plan = await openPlan(backend);

  fireEvent.click(plan, at(plan, ON_WALL_001));
  fireEvent.click(plan, { ...at(plan, ON_WALL_002), shiftKey: true });
  fireEvent.click(await actionWhen("Schnittpunkt", true));

  expect(joinCorners).toHaveBeenCalledOnce();
  expect(joinCorners).toHaveBeenCalledWith(["wall-001", "wall-002"]);
  const undoButton = await actionWhen("Rückgängig", true);
  await waitFor(() =>
    expect(undoButton).toHaveAttribute("title", "Rückgängig: Schnittpunkt (Strg+Z)"),
  );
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

/** The Pet Palette, if open. */
function palette(): HTMLElement | null {
  return screen.queryByRole("toolbar", { name: "Pet Palette" });
}

/** The entry `name` of the open Pet Palette. */
function paletteEntry(name: string): HTMLElement {
  const open = palette();
  if (open === null) {
    throw new Error("no Pet Palette is open");
  }
  return within(open).getByRole("button", { name });
}

test("at an end of two selected walls the Pet Palette offers „Schnittpunkt“ last; choosing it joins both instead of moving the corner and closes the palette", async () => {
  const backend = musterhausBackend();
  const joinCorners = vi.spyOn(backend, "joinCorners");
  const moveCorner = vi.spyOn(backend, "moveCorner");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_001));
  fireEvent.click(plan, { ...at(plan, ON_WALL_002), shiftKey: true });

  fireEvent.click(plan, at(plan, AT_START_OF_WALL_002));
  const open = palette();
  expect(open).not.toBeNull();
  expect(
    within(open as HTMLElement)
      .getAllByRole("button")
      .map((entry) => entry.getAttribute("aria-label")),
  ).toEqual(["Ecke verschieben", "Verschieben", "Anpassen", "Schnittpunkt"]);
  expect(paletteEntry("Schnittpunkt")).not.toHaveAttribute("aria-disabled");

  fireEvent.click(paletteEntry("Schnittpunkt"));

  expect(joinCorners).toHaveBeenCalledExactlyOnceWith(["wall-001", "wall-002"]);
  expect(palette()).toBeNull();
  expect(screen.getByRole("contentinfo")).not.toHaveTextContent("Escape bricht ab.");
  const undoButton = await actionWhen("Rückgängig", true);
  await waitFor(() =>
    expect(undoButton).toHaveAttribute("title", "Rückgängig: Schnittpunkt (Strg+Z)"),
  );
  expect(moveCorner).not.toHaveBeenCalled();
  expect((await axes(backend))["wall-002"]).toEqual([
    [4.5, 0],
    [4.5, 3],
  ]);
});

test("in the Pet Palette „Schnittpunkt“ is greyed out with the reason in its title: with one wall selected, and with two parallel ones", async () => {
  const backend = musterhausBackend();
  const joinCorners = vi.spyOn(backend, "joinCorners");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_002));

  fireEvent.click(plan, at(plan, AT_START_OF_WALL_002));
  expect(paletteEntry("Schnittpunkt")).toHaveAttribute("aria-disabled", "true");
  expect(paletteEntry("Schnittpunkt")).toHaveAttribute(
    "title",
    "Schnittpunkt: Schnittpunkt braucht genau zwei ausgewählte Wände.",
  );
  fireEvent.click(paletteEntry("Schnittpunkt"));
  expect(joinCorners).not.toHaveBeenCalled();
  fireEvent.keyDown(document.body, { key: "Escape" });

  fireEvent.click(plan, at(plan, ON_WALL_001));
  fireEvent.click(plan, { ...at(plan, ON_WALL_003), shiftKey: true });
  fireEvent.click(plan, at(plan, AT_END_OF_WALL_003));
  expect(paletteEntry("Schnittpunkt")).toHaveAttribute(
    "title",
    "Schnittpunkt: Die beiden Wände sind parallel und haben keinen Schnittpunkt.",
  );
  fireEvent.click(paletteEntry("Schnittpunkt"));
  expect(joinCorners).not.toHaveBeenCalled();
});

test("the context menu offers „Schnittpunkt“ for two selected walls, greyed out for one", async () => {
  const backend = musterhausBackend();
  const joinCorners = vi.spyOn(backend, "joinCorners");
  const plan = await openPlan(backend);

  fireEvent.contextMenu(plan, { button: 2, ...at(plan, ON_WALL_001) });
  let menu = await screen.findByRole("menu");
  expect(within(menu).getByRole("menuitem", { name: "Schnittpunkt" })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
  fireEvent.keyDown(document.activeElement as HTMLElement, { key: "Escape" });

  fireEvent.click(plan, { ...at(plan, ON_WALL_002), shiftKey: true });
  fireEvent.contextMenu(plan, { button: 2, ...at(plan, ON_WALL_002) });
  menu = await screen.findByRole("menu");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Schnittpunkt" }));

  expect(joinCorners).toHaveBeenCalledExactlyOnceWith(["wall-001", "wall-002"]);
  expect(screen.queryByRole("menu")).toBeNull();
  const undoButton = await actionWhen("Rückgängig", true);
  await waitFor(() =>
    expect(undoButton).toHaveAttribute("title", "Rückgängig: Schnittpunkt (Strg+Z)"),
  );
});
