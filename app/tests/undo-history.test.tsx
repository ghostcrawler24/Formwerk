import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";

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

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await within(screen.getByRole("main")).findByRole("button", { name: "Wand" });
  return plan;
}

function banner(): HTMLElement {
  return screen.getByRole("banner");
}

/** The button next to Rückgängig that folds out its history. */
function historyButton(): Promise<HTMLElement> {
  return within(banner()).findByRole("button", { name: "Rückgängig-Verlauf" });
}

/** Draws `count` walls one above the other and waits until each is there. */
async function drawWalls(plan: HTMLElement, count: number): Promise<void> {
  fireEvent.keyDown(document.body, { key: "w" });
  const ids: string[] = [];
  for (let index = 0; index < count; index += 1) {
    const y = 300 - 100 * index;
    fireEvent.click(plan, { clientX: 400, clientY: y });
    fireEvent.click(plan, { clientX: 600, clientY: y });
    ids.push(`wall-00${index + 1}`);
    await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(ids));
  }
}

test("the history next to Rückgängig is greyed out without steps and lists them newest first", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  expect(await historyButton()).toBeDisabled();

  await drawWalls(plan, 2);
  await waitFor(async () => expect(await historyButton()).toBeEnabled());
  fireEvent.click(await historyButton());

  const menu = within(banner()).getByRole("menu", { name: "Rückgängig-Verlauf" });
  const items = within(menu).getAllByRole("menuitem");
  expect(items.map((item) => item.textContent)).toEqual(["Wand anlegen", "Wand anlegen"]);
  expect(await historyButton()).toHaveAttribute("aria-expanded", "true");
});

test("an entry takes back its step and all newer ones in one call; Wiederholen brings them back one by one", async () => {
  const backend = musterhausBackend();
  const undo = vi.spyOn(backend, "undo");
  const plan = await openPlan(backend);
  await drawWalls(plan, 3);
  await waitFor(async () => expect(await historyButton()).toBeEnabled());

  fireEvent.click(await historyButton());
  const items = within(within(banner()).getByRole("menu")).getAllByRole("menuitem");
  expect(items).toHaveLength(3);
  fireEvent.click(items[1]);

  expect(undo).toHaveBeenCalledExactlyOnceWith(2);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  expect(within(banner()).queryByRole("menu")).toBeNull();
  const redo = await within(banner()).findByRole("button", { name: "Wiederholen" });
  await waitFor(() => expect(redo).toBeEnabled());
  fireEvent.click(redo);
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );
  fireEvent.click(redo);
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
});

test("an entry drops a wall being drawn", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  await drawWalls(plan, 1);
  await waitFor(async () => expect(await historyButton()).toBeEnabled());

  // The first point of a second wall at (0, 2).
  fireEvent.click(plan, { clientX: 400, clientY: 200 });
  expect(viewportContent(plan)?.preview).not.toEqual([]);
  fireEvent.click(await historyButton());
  fireEvent.click(within(within(banner()).getByRole("menu")).getAllByRole("menuitem")[0]);

  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));
  expect(viewportContent(plan)?.preview).toEqual([]);
  fireEvent.click(plan, { clientX: 500, clientY: 200 });
  expect(createWall).toHaveBeenCalledOnce();
});

test("a step blocked in the middle shows the core's message as a toast", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await drawWalls(plan, 2);
  await waitFor(async () => expect(await historyButton()).toBeEnabled());
  const before = await backend.projectState();
  if (before.status !== "ok") {
    throw new Error(before.error.message);
  }
  const message =
    "Rückgängig ist nicht möglich: objects/wall-001/object.json wurde außerhalb von Formwerk geändert.";
  vi.spyOn(backend, "undo").mockResolvedValue({
    status: "ok",
    data: {
      status: "blocked",
      report: [],
      message,
      state: { ...before.data, undoSteps: [], redo: null },
    },
  });

  fireEvent.click(await historyButton());
  fireEvent.click(within(within(banner()).getByRole("menu")).getAllByRole("menuitem")[1]);

  expect(await screen.findByRole("alert")).toHaveTextContent(message);
  await waitFor(async () => expect(await historyButton()).toBeDisabled());
});

test("the mock takes back count steps and stops at none left", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await drawWalls(plan, 2);

  const undone = await backend.undo(2);

  expect(undone.status === "ok" && undone.data.state.undoSteps).toEqual([]);
  expect(undone.status === "ok" && undone.data.state.redo).toBe("Wand anlegen");
});
