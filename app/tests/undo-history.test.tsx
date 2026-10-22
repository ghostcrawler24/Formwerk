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

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [
      {
        folder: FOLDER,
        name: "Musterhaus",
        lastOpened: "2026-10-18T09:30:00Z",
      },
    ],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", {
    name: "Grundriss Erdgeschoss",
  });
  await findToolButton("Wand");
  return plan;
}

function banner(): HTMLElement {
  return screen.getByRole("banner");
}

/** The button next to Rückgängig that folds out its history. */
function historyButton(): Promise<HTMLElement> {
  return within(banner()).findByRole("button", { name: "Rückgängig-Verlauf" });
}

/** Folds out the history and gives its entries. */
async function historyEntries(): Promise<HTMLElement[]> {
  fireEvent.click(await historyButton());
  const menu = within(banner()).getByRole("menu", {
    name: "Rückgängig-Verlauf",
  });
  return within(menu).getAllByRole("menuitem");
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
  await waitFor(async () => expect(await historyButton()).toBeEnabled());
}

/**
 * Waits until the action `label` in the topbar is enabled, or greyed out with `enabled`
 * false, and gives its button.
 */
async function actionWhen(label: string, enabled: boolean): Promise<HTMLElement> {
  const button = await within(banner()).findByRole("button", { name: label });
  await waitFor(() => (enabled ? expect(button).toBeEnabled() : expect(button).toBeDisabled()));
  return button;
}

test("the history next to Rückgängig is greyed out without steps and lists them newest first", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  expect(await historyButton()).toBeDisabled();

  await drawWalls(plan, 2);
  // Bezugsseite of wall-001 (from (0, 0) to (4, 0)), chosen with the selection tool.
  fireEvent.keyDown(document.body, { key: "Escape" });
  fireEvent.keyDown(document.body, { key: "q" });
  fireEvent.click(plan, { clientX: 500, clientY: 300 });
  fireEvent.click(await actionWhen("Bezugsseite", true));
  await waitFor(async () =>
    expect(await actionWhen("Rückgängig", true)).toHaveAttribute(
      "title",
      "Rückgängig: Bezugsseite ändern (Strg+Z)",
    ),
  );

  const items = await historyEntries();
  expect(items.map((item) => item.textContent)).toEqual([
    "Bezugsseite ändern",
    "Wand anlegen",
    "Wand anlegen",
  ]);
  expect(await historyButton()).toHaveAttribute("aria-expanded", "true");
  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(within(banner()).queryByRole("menu")).toBeNull());
});

test("an entry takes back its step and all newer ones; Wiederholen brings them back one by one", async () => {
  const backend = musterhausBackend();
  const undo = vi.spyOn(backend, "undo");
  const plan = await openPlan(backend);
  await drawWalls(plan, 3);

  const items = await historyEntries();
  expect(items).toHaveLength(3);
  fireEvent.click(items[1]);

  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  expect(undo).toHaveBeenCalledTimes(2);
  expect(within(banner()).queryByRole("menu")).toBeNull();
  expect(await historyEntries()).toHaveLength(1);
  fireEvent.keyDown(document.body, { key: "Escape" });
  const redo = await actionWhen("Wiederholen", true);
  fireEvent.click(redo);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]));
  fireEvent.click(await actionWhen("Wiederholen", true));
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
  await actionWhen("Wiederholen", false);
});

test("an entry drops a wall being drawn", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  await drawWalls(plan, 1);

  // The first point of a second wall at (0, 2).
  fireEvent.click(plan, { clientX: 400, clientY: 200 });
  expect(viewportContent(plan)?.preview).not.toEqual([]);
  fireEvent.click((await historyEntries())[0]);

  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));
  expect(viewportContent(plan)?.preview).toEqual([]);
  // The next click is a first point again, not the end of the wall from (0, 2).
  fireEvent.click(plan, { clientX: 500, clientY: 200 });
  expect(createWall).toHaveBeenCalledOnce();
});

test("a step blocked in the middle stops there and shows the core's message as a toast", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await drawWalls(plan, 3);
  const message =
    "Rückgängig ist nicht möglich: objects/wall-002/object.json wurde außerhalb von Formwerk geändert.";
  const realUndo = backend.undo.bind(backend);
  // The first step goes back; at the second the core finds the file of wall-002 changed
  // outside Formwerk and empties the history.
  const undo = vi
    .spyOn(backend, "undo")
    .mockImplementationOnce(realUndo)
    .mockImplementationOnce(async () => {
      const state = await backend.projectState();
      if (state.status !== "ok") {
        throw new Error(state.error.message);
      }
      return {
        status: "ok",
        data: {
          status: "blocked",
          report: [],
          message,
          state: { ...state.data, undo: null, undoSteps: [], redo: null },
          entries: [],
        },
      };
    });

  fireEvent.click((await historyEntries())[2]);

  expect(await screen.findByRole("alert")).toHaveTextContent(message);
  expect(undo).toHaveBeenCalledTimes(2);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]));
  await waitFor(async () => expect(await historyButton()).toBeDisabled());
});

test("an error in the middle keeps the steps taken back and shows its message as a toast", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await drawWalls(plan, 3);
  const realUndo = backend.undo.bind(backend);
  vi.spyOn(backend, "undo")
    .mockImplementationOnce(realUndo)
    .mockResolvedValueOnce({
      status: "error",
      error: { message: "Kein Projekt ist offen." },
    });

  fireEvent.click((await historyEntries())[2]);

  expect(await screen.findByRole("alert")).toHaveTextContent("Kein Projekt ist offen.");
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]));
  expect(await historyEntries()).toHaveLength(2);
});

test("the mock names its Undo Steps newest first", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await drawWalls(plan, 2);

  const undone = await backend.undo();

  expect(undone.status === "ok" && undone.data.state.undoSteps).toEqual(["Wand anlegen"]);
  expect(undone.status === "ok" && undone.data.state.redo).toBe("Wand anlegen");
});
