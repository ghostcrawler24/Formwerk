import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The project Musterhaus with the walls wall-001 on y = 0 and wall-002 on y = 3, each 4 m
 * along x. When it opens, the plan of the Erdgeschoss shows them in its middle, around
 * (2, 1.5), at about 148 px per metre: wall-001 lies at y ≈ 522 px, wall-002 at y ≈ 78 px.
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

/**
 * Screen positions in the plan of {@link musterhaus}: on the bodies, about 6 px beside the
 * axes, so off the reference lines, where a click would set a new point.
 */
const ON_WALL_001: Metres = { x: 2, y: -0.04 };
const ON_WALL_002: Metres = { x: 2, y: 2.96 };

/** The middle of the view in {@link musterhaus}: the middle of the two walls. */
const CENTRE: Metres = { x: 2, y: 1.5 };

/** Where `point` lies on the screen in the plan of {@link musterhaus}. */
function at(plan: HTMLElement, point: Metres) {
  return clientPoint(plan, point, CENTRE);
}

/** The mock with the project {@link musterhaus} on disk. */
function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/**
 * Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools
 * listen to the keys and the status bar to them. That is a moment after the plan shows,
 * in the same step in which the tools offer the action „Wand“.
 */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** The button of the action `label` in the topbar. */
function action(label: string): Promise<HTMLElement> {
  return within(screen.getByRole("banner")).findByRole("button", { name: label });
}

/**
 * Waits until the action `label` is enabled, or greyed out with `enabled` false, and gives
 * its button. After a change the topbar follows a moment after the plan.
 */
async function actionWhen(label: string, enabled: boolean): Promise<HTMLElement> {
  const button = await action(label);
  await waitFor(() => (enabled ? expect(button).toBeEnabled() : expect(button).toBeDisabled()));
  return button;
}

test("Entf and Backspace delete all selected walls in one call, without asking, and nothing is selected afterwards", async () => {
  const backend = musterhausBackend();
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const plan = await openPlan(backend);

  fireEvent.click(plan, at(plan, ON_WALL_001));
  fireEvent.click(plan, { ...at(plan, ON_WALL_002), shiftKey: true });
  fireEvent.keyDown(document.body, { key: "Delete" });
  // A second press while the core deletes sends the same IDs no second time.
  fireEvent.keyDown(document.body, { key: "Delete" });

  expect(deleteObjects).toHaveBeenCalledOnce();
  expect(deleteObjects).toHaveBeenCalledWith(["wall-001", "wall-002"]);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
  await waitFor(() => expect(screen.getByRole("contentinfo")).toHaveTextContent("Bereit."));
  // Deleting is one Undo Step.
  const undoButton = await actionWhen("Rückgängig", true);
  await waitFor(() =>
    expect(undoButton).toHaveAttribute("title", "Rückgängig: Löschen (Strg+Z)"),
  );

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]));
  fireEvent.click(plan, at(plan, ON_WALL_002));
  fireEvent.keyDown(document.body, { key: "Backspace" });

  expect(deleteObjects).toHaveBeenCalledTimes(2);
  expect(deleteObjects).toHaveBeenLastCalledWith(["wall-002"]);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
});

test("Entf and Backspace delete nothing in an input field, in a dialog, with Ctrl or without a selection", async () => {
  const backend = musterhausBackend();
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const plan = await openPlan(backend);

  fireEvent.keyDown(document.body, { key: "Delete" });
  fireEvent.click(plan, at(plan, ON_WALL_001));
  fireEvent.keyDown(document.body, { key: "Backspace", ctrlKey: true });
  fireEvent.keyDown(document.body, { key: "Delete", ctrlKey: true });

  fireEvent.click(await action("Model Commit"));
  const dialog = screen.getByRole("dialog", { name: "Model Commit" });
  fireEvent.keyDown(within(dialog).getByRole("textbox", { name: "Titel" }), {
    key: "Backspace",
  });
  fireEvent.keyDown(within(dialog).getByRole("button", { name: "Abbrechen" }), { key: "Delete" });

  expect(deleteObjects).not.toHaveBeenCalled();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
});

test("the action „Löschen“ is greyed out without a selection and deletes the selection", async () => {
  const backend = musterhausBackend();
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const plan = await openPlan(backend);
  expect(await action("Löschen")).toBeDisabled();
  expect(await action("Löschen")).toHaveAttribute("title", "Löschen (Entf)");

  fireEvent.click(plan, at(plan, ON_WALL_002));
  expect(await action("Löschen")).toBeEnabled();
  fireEvent.click(await action("Löschen"));

  expect(deleteObjects).toHaveBeenCalledWith(["wall-002"]);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  await actionWhen("Löschen", false);
});

test("Entf during a move deletes the selection and cancels the move, so the next click moves nothing", async () => {
  const backend = musterhausBackend();
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  fireEvent.click(plan, at(plan, ON_WALL_001));
  // The second click on the selected wall starts the move.
  fireEvent.click(plan, at(plan, ON_WALL_001));
  expect(statusbar).toHaveTextContent("Zielpunkt klicken, Escape bricht ab.");
  fireEvent.keyDown(document.body, { key: "Delete" });

  expect(deleteObjects).toHaveBeenCalledWith(["wall-001"]);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-002"]));
  await waitFor(() => expect(statusbar).toHaveTextContent("Bereit."));
  expect(viewportContent(plan)?.preview).toEqual([]);
  fireEvent.click(plan, at(plan, { x: 2.7, y: 1.5 }));
  expect(moveObjects).not.toHaveBeenCalled();
});

test("a blocked deletion and an error of the backend show their message as a toast, and the selection stays", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const before = await backend.projectState();
  if (before.status !== "ok") {
    throw new Error(before.error.message);
  }
  const message = "Die Bauteile wurden nicht gelöscht: wall wall-002 must declare parameters.height.";
  const deleteObjects = vi
    .spyOn(backend, "deleteObjects")
    .mockResolvedValueOnce({
      status: "ok",
      data: { status: "blocked", report: [], message, state: before.data, entries: [] },
    })
    .mockResolvedValueOnce({
      status: "error",
      error: { message: "invalid change: cannot delete wall-001: no Project Entity has this ID" },
    });

  fireEvent.click(plan, at(plan, ON_WALL_001));
  fireEvent.keyDown(document.body, { key: "Delete" });

  expect(await screen.findByRole("alert")).toHaveTextContent(message);
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  expect(await action("Löschen")).toBeEnabled();

  fireEvent.keyDown(document.body, { key: "Backspace" });

  await waitFor(() =>
    expect(screen.getByRole("alert")).toHaveTextContent(
      "invalid change: cannot delete wall-001: no Project Entity has this ID",
    ),
  );
  expect(deleteObjects).toHaveBeenCalledTimes(2);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
});
