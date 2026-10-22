import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findToolButton } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px. The project has no walls, so the
  // plan shows the project origin in its middle at 50 px per metre: the point (x, y) lies
  // at (400 + 50·x, 300 − 50·y) px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/** The mock with the empty project Musterhaus. */
function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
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

/**
 * Draws the wall from (0, 0) to (4, 0) with the wall tool and waits until it is there and
 * Rückgängig offers to take it back.
 */
async function drawWall(plan: HTMLElement): Promise<void> {
  fireEvent.keyDown(document.body, { key: "w" });
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.click(plan, { clientX: 600, clientY: 300 });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  await actionWhen("Rückgängig", true);
}

test("Strg+Z and Strg+Shift+Z undo and redo through the backend; the titles name the step, and without one the actions are greyed out", async () => {
  const backend = musterhausBackend();
  const undo = vi.spyOn(backend, "undo");
  const redo = vi.spyOn(backend, "redo");
  const plan = await openPlan(backend);
  expect(await action("Rückgängig")).toBeDisabled();
  expect(await action("Rückgängig")).toHaveAttribute("title", "Rückgängig (Strg+Z)");
  expect(await action("Wiederholen")).toBeDisabled();
  expect(await action("Wiederholen")).toHaveAttribute("title", "Wiederholen (Strg+Shift+Z)");

  await drawWall(plan);
  expect(await action("Rückgängig")).toHaveAttribute(
    "title",
    "Rückgängig: Wand anlegen (Strg+Z)",
  );
  expect(await action("Wiederholen")).toBeDisabled();

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  expect(undo).toHaveBeenCalledOnce();
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));
  await actionWhen("Rückgängig", false);
  expect(await actionWhen("Wiederholen", true)).toHaveAttribute(
    "title",
    "Wiederholen: Wand anlegen (Strg+Shift+Z)",
  );

  fireEvent.keyDown(document.body, { key: "Z", ctrlKey: true, shiftKey: true });
  expect(redo).toHaveBeenCalledOnce();
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  await actionWhen("Wiederholen", false);
});

test("the actions „Rückgängig“ and „Wiederholen“ undo and redo through the backend", async () => {
  const backend = musterhausBackend();
  const undo = vi.spyOn(backend, "undo");
  const redo = vi.spyOn(backend, "redo");
  const plan = await openPlan(backend);
  await drawWall(plan);

  fireEvent.click(await action("Rückgängig"));
  expect(undo).toHaveBeenCalledOnce();
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));

  fireEvent.click(await actionWhen("Wiederholen", true));
  expect(redo).toHaveBeenCalledOnce();
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
});

test("in an input field Strg+Z is the field's own and calls nothing", async () => {
  const backend = musterhausBackend();
  const undo = vi.spyOn(backend, "undo");
  const redo = vi.spyOn(backend, "redo");
  const plan = await openPlan(backend);
  await drawWall(plan);

  fireEvent.click(await action("Model Commit"));
  const field = within(screen.getByRole("dialog", { name: "Model Commit" })).getByRole(
    "textbox",
    { name: "Nachricht" },
  );
  fireEvent.keyDown(field, { key: "z", ctrlKey: true });
  fireEvent.keyDown(field, { key: "Z", ctrlKey: true, shiftKey: true });

  expect(undo).not.toHaveBeenCalled();
  expect(redo).not.toHaveBeenCalled();
});

test("Strg+Z drops the first point of a wall being drawn", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  await drawWall(plan);

  // The first point of a second wall at (0, 2).
  fireEvent.click(plan, { clientX: 400, clientY: 200 });
  expect(viewportContent(plan)?.preview).toEqual([
    { kind: "line", start: { x: 0, y: 2 }, end: { x: 0, y: 2 } },
  ]);
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });

  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));
  expect(viewportContent(plan)?.preview).toEqual([]);
  // The next click is a first point again, not the end of the wall from (0, 2).
  fireEvent.click(plan, { clientX: 500, clientY: 200 });
  expect(createWall).toHaveBeenCalledOnce();
});

test("a blocked Rückgängig shows the core's message as a toast", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await drawWall(plan);
  const before = await backend.projectState();
  if (before.status !== "ok") {
    throw new Error(before.error.message);
  }
  // The core found the wall's file changed outside Formwerk and emptied the history.
  const message =
    "Rückgängig ist nicht möglich: objects/wall-001/object.json wurde außerhalb von Formwerk geändert.";
  vi.spyOn(backend, "undo").mockResolvedValue({
    status: "ok",
    data: {
      status: "blocked",
      report: [],
      message,
      state: { ...before.data, undo: null, undoSteps: [], redo: null },
      entries: [],
    },
  });

  fireEvent.click(await action("Rückgängig"));

  expect(await screen.findByRole("alert")).toHaveTextContent(message);
  await actionWhen("Rückgängig", false);
});
