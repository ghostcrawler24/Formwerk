import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, SceneWall } from "../src/backend/BackendClient";
import {
  MOCK_EMPTY_PLAN,
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  mockWallMesh,
} from "../src/backend/MockBackendClient";
import { findToolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of the walls, (2, 1.5). */
const PLAN_CENTRE = { x: 2, y: 1.5 };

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
 * The project Musterhaus with three Storeys, 3 m apart: on the Erdgeschoss wall-001 from
 * (0, 0) to (4, 0) and wall-003 from (0, 3) to (4, 3); the Obergeschoss and the
 * Dachgeschoss are empty. The plan of the Erdgeschoss shows the walls in its middle.
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
    { id: "storey-roof", name: "Dachgeschoss", elevation: 6, height: 3 },
  ];
  const walls = [wall("wall-001", [0, 0], [4, 0]), wall("wall-003", [0, 3], [4, 3])];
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
    mockStoreyScene("storey-upper"),
    mockStoreyScene("storey-roof"),
  ];
  return project;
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

/** Selects both walls of the Erdgeschoss with a rectangle around the plan. */
function selectAll(plan: HTMLElement): void {
  fireEvent.pointerDown(plan, { button: 0, ...clientPoint(plan, { x: -0.66625, y: 3.49125 }, PLAN_CENTRE) });
  fireEvent.pointerMove(plan, { buttons: 1, ...clientPoint(plan, { x: 4.66625, y: -0.49125 }, PLAN_CENTRE) });
  fireEvent.pointerUp(plan, { button: 0, ...clientPoint(plan, { x: 4.66625, y: -0.49125 }, PLAN_CENTRE) });
}

/** Waits until the action `label` is enabled, or greyed out with `enabled` false. */
async function actionWhen(label: string, enabled: boolean): Promise<HTMLElement> {
  const button = await within(screen.getByRole("banner")).findByRole("button", { name: label });
  await waitFor(() => (enabled ? expect(button).toBeEnabled() : expect(button).toBeDisabled()));
  return button;
}

/** Opens the dialog „Auf Geschoss“ for the selection. */
async function openDialog(): Promise<HTMLElement> {
  fireEvent.click(await actionWhen("Auf Geschoss", true));
  return screen.findByRole("dialog", { name: "Auf Geschoss" });
}

/** IDs of the walls of each Storey of the open project in the mock. */
async function wallsByStorey(backend: MockBackendClient): Promise<Record<string, string[]>> {
  const state = await backend.projectState();
  if (state.status === "error") {
    throw new Error(state.error.message);
  }
  return Object.fromEntries(
    state.data.scenes.map((scene) => [scene.storeyId, scene.walls.map((wall) => wall.entityId)]),
  );
}

test("„Auf Geschoss“ is greyed out without a selection", async () => {
  const plan = await openPlan(musterhausBackend());

  await actionWhen("Auf Geschoss", false);
  selectAll(plan);
  await actionWhen("Auf Geschoss", true);
});

test("the dialog moves the selection to the Storey chosen, the Undo Step „Auf Geschoss verschieben“", async () => {
  const backend = musterhausBackend();
  const moveToStoreys = vi.spyOn(backend, "moveToStoreys");
  const plan = await openPlan(backend);
  selectAll(plan);

  const dialog = await openDialog();
  const ok = within(dialog).getByRole("button", { name: "Verschieben" });
  // Nothing chosen yet.
  expect(ok).toBeDisabled();
  fireEvent.click(within(dialog).getByRole("radio", { name: "Obergeschoss" }));
  fireEvent.click(ok);

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Auf Geschoss" })).toBeNull());
  expect(moveToStoreys).toHaveBeenCalledExactlyOnceWith(
    ["wall-001", "wall-003"],
    ["storey-upper"],
    false,
  );
  expect(await wallsByStorey(backend)).toEqual({
    "storey-ground": [],
    "storey-upper": ["wall-001", "wall-003"],
    "storey-roof": [],
  });
  const undoButton = await actionWhen("Rückgängig", true);
  await waitFor(() =>
    expect(undoButton).toHaveAttribute("title", "Rückgängig: Auf Geschoss verschieben (Strg+Z)"),
  );
});

test("with „Kopieren“ the dialog copies the selection to every Storey ticked, the Undo Step „Auf Geschoss kopieren“", async () => {
  const backend = musterhausBackend();
  const moveToStoreys = vi.spyOn(backend, "moveToStoreys");
  const plan = await openPlan(backend);
  selectAll(plan);

  const dialog = await openDialog();
  fireEvent.click(within(dialog).getByRole("radio", { name: "Kopieren" }));
  const ok = within(dialog).getByRole("button", { name: "Kopieren" });
  expect(ok).toBeDisabled();
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Dachgeschoss" }));
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Obergeschoss" }));
  fireEvent.click(ok);

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Auf Geschoss" })).toBeNull());
  // From the bottom to the top, whatever order they were ticked in.
  expect(moveToStoreys).toHaveBeenCalledExactlyOnceWith(
    ["wall-001", "wall-003"],
    ["storey-upper", "storey-roof"],
    true,
  );
  expect(await wallsByStorey(backend)).toEqual({
    "storey-ground": ["wall-001", "wall-003"],
    "storey-upper": ["wall-004", "wall-005"],
    "storey-roof": ["wall-006", "wall-007"],
  });
  const undoButton = await actionWhen("Rückgängig", true);
  await waitFor(() =>
    expect(undoButton).toHaveAttribute("title", "Rückgängig: Auf Geschoss kopieren (Strg+Z)"),
  );
});

test("„Abbrechen“ closes the dialog without a change", async () => {
  const backend = musterhausBackend();
  const moveToStoreys = vi.spyOn(backend, "moveToStoreys");
  const plan = await openPlan(backend);
  selectAll(plan);

  const dialog = await openDialog();
  fireEvent.click(within(dialog).getByRole("radio", { name: "Obergeschoss" }));
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Auf Geschoss" })).toBeNull());
  expect(moveToStoreys).not.toHaveBeenCalled();
});

test("an error of the core stays in the dialog", async () => {
  const backend = musterhausBackend();
  vi.spyOn(backend, "moveToStoreys").mockResolvedValue({
    status: "error",
    error: {
      message:
        "invalid change: the Top Storey of wall-001 cannot go along: the project has no storey 1 above storey-roof",
    },
  });
  const plan = await openPlan(backend);
  selectAll(plan);

  const dialog = await openDialog();
  fireEvent.click(within(dialog).getByRole("radio", { name: "Dachgeschoss" }));
  fireEvent.click(within(dialog).getByRole("button", { name: "Verschieben" }));

  expect(
    await within(dialog).findByText(/the project has no storey 1 above storey-roof/),
  ).toBeInTheDocument();
  expect(screen.getByRole("dialog", { name: "Auf Geschoss" })).toBeInTheDocument();
});
