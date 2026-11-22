import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findToolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of the walls, (2, 1.5). */
const PLAN_CENTRE = { x: 2, y: 1.5 };

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The project Musterhaus with the walls wall-001 on y = 0 and wall-002 on y = 3, each 4 m
 * along x and 0.24 m thick, the axis in the middle. When it opens, the plan of the
 * Erdgeschoss shows them in its middle, around (2, 1.5), at about 148 px per metre:
 * wall-001 lies at y ≈ 522 px, wall-002 at y ≈ 78 px.
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  return project;
}

/** Points (in metres) in the plan of {@link musterhaus}. */
const ON_WALL_001 = { x: 2, y: 0.0015 };
const ON_WALL_002 = { x: 2, y: 2.9985 };

/** The mock with the project {@link musterhaus} on disk. */
function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/**
 * Waits until the action `label` in the topbar is enabled, or greyed out with `enabled`
 * false, and gives its button.
 */
async function actionWhen(label: string, enabled: boolean): Promise<HTMLElement> {
  const button = await within(screen.getByRole("banner")).findByRole("button", { name: label });
  await waitFor(() => (enabled ? expect(button).toBeEnabled() : expect(button).toBeDisabled()));
  return button;
}

/** The reference line of `entityId` from `start` to `end`, as the plan shows it. */
function referenceLine(entityId: string, start: [number, number], end: [number, number]) {
  return {
    entityId,
    ends: [
      { x: expect.closeTo(start[0], 9), y: expect.closeTo(start[1], 9) },
      { x: expect.closeTo(end[0], 9), y: expect.closeTo(end[1], 9) },
    ],
  };
}

test("the plan shows the reference line of each selected wall, and none without a selection", async () => {
  const plan = await openPlan(musterhausBackend());
  expect(viewportContent(plan)?.referenceLines).toEqual([]);

  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));

  await waitFor(() =>
    expect(viewportContent(plan)?.referenceLines).toEqual([
      referenceLine("wall-002", [0, 3], [4, 3]),
    ]),
  );
  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(viewportContent(plan)?.referenceLines).toEqual([]));
});

test("„Bezugsseite“ is greyed out without a selection and switches all selected walls in one call and one Undo Step", async () => {
  const backend = musterhausBackend();
  const switchReferenceSides = vi.spyOn(backend, "switchReferenceSides");
  const plan = await openPlan(backend);
  const button = await actionWhen("Bezugsseite", false);
  fireEvent.click(button);
  expect(switchReferenceSides).not.toHaveBeenCalled();

  fireEvent.click(plan, clientPoint(plan, ON_WALL_001, PLAN_CENTRE));
  fireEvent.click(plan, { ...clientPoint(plan, ON_WALL_002, PLAN_CENTRE), shiftKey: true });
  fireEvent.click(await actionWhen("Bezugsseite", true));

  expect(switchReferenceSides).toHaveBeenCalledOnce();
  expect(switchReferenceSides).toHaveBeenCalledWith(["wall-001", "wall-002"]);
  // From the middle to the right edge: looking along x, right is −y; the body stays.
  await waitFor(() =>
    expect(viewportContent(plan)?.referenceLines).toEqual([
      referenceLine("wall-001", [0, -0.12], [4, -0.12]),
      referenceLine("wall-002", [0, 2.88], [4, 2.88]),
    ]),
  );
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
  const undoButton = await actionWhen("Rückgängig", true);
  await waitFor(() =>
    expect(undoButton).toHaveAttribute("title", "Rückgängig: Bezugsseite ändern (Strg+Z)"),
  );

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() =>
    expect(viewportContent(plan)?.referenceLines).toEqual([
      referenceLine("wall-001", [0, 0], [4, 0]),
      referenceLine("wall-002", [0, 3], [4, 3]),
    ]),
  );
});
