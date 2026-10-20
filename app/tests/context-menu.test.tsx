import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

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

/**
 * Screen positions in the plan of {@link musterhaus}: on the bodies, about 6 px beside the
 * axes, so off the reference lines; and between the walls, beside both.
 */
const ON_WALL_001 = { clientX: 400, clientY: 528 };
const ON_WALL_002 = { clientX: 400, clientY: 84 };
const BESIDE = { clientX: 400, clientY: 300 };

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
  await within(screen.getByRole("banner")).findByRole("button", { name: "Wand" });
  return plan;
}

/** A right click at `position` in the plan, as the browser sends it. */
function rightClick(plan: HTMLElement, position: { clientX: number; clientY: number }) {
  fireEvent.contextMenu(plan, { button: 2, ...position });
}

test("a right click on a wall not selected selects it and opens the menu at the pointer; „Löschen“ deletes it like Entf, in one Undo Step", async () => {
  const backend = musterhausBackend();
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const plan = await openPlan(backend);
  fireEvent.click(plan, ON_WALL_002);

  rightClick(plan, ON_WALL_001);

  const menu = await screen.findByRole("menu");
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  expect(menu).toHaveStyle({ left: "400px", top: "528px" });
  const items = within(menu).getAllByRole("menuitem");
  expect(items.map((item) => item.textContent)).toEqual(["Löschen", "Bezugsseite", "Eigenschaften"]);
  expect(within(menu).getByRole("menuitem", { name: "Eigenschaften" })).toHaveAttribute(
    "aria-disabled",
    "true",
  );

  fireEvent.click(within(menu).getByRole("menuitem", { name: "Löschen" }));

  expect(screen.queryByRole("menu")).toBeNull();
  expect(deleteObjects).toHaveBeenCalledOnce();
  expect(deleteObjects).toHaveBeenCalledWith(["wall-001"]);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-002"]));
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]));
});

test("a right click on a wall of a multiple selection keeps the selection; „Bezugsseite“ switches all selected walls in one call", async () => {
  const backend = musterhausBackend();
  const switchReferenceSides = vi.spyOn(backend, "switchReferenceSides");
  const plan = await openPlan(backend);
  fireEvent.click(plan, ON_WALL_001);
  fireEvent.click(plan, { ...ON_WALL_002, shiftKey: true });

  rightClick(plan, ON_WALL_002);
  const menu = await screen.findByRole("menu");

  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Bezugsseite" }));
  expect(switchReferenceSides).toHaveBeenCalledExactlyOnceWith(["wall-001", "wall-002"]);
  expect(screen.queryByRole("menu")).toBeNull();
  const undo = within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" });
  await waitFor(() =>
    expect(undo).toHaveAttribute("title", "Rückgängig: Bezugsseite ändern (Strg+Z)"),
  );
});

test("a right click beside every wall opens no menu and keeps the selection", async () => {
  const plan = await openPlan(musterhausBackend());
  fireEvent.click(plan, ON_WALL_001);

  rightClick(plan, BESIDE);

  expect(screen.queryByRole("menu")).toBeNull();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
});

test("a right click cancels a begun move like Escape and opens no menu; the selection stays", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, ON_WALL_001);
  // A click on the body of the selected wall starts the move.
  fireEvent.click(plan, ON_WALL_001);
  expect(statusbar).toHaveTextContent("Zielpunkt klicken");

  rightClick(plan, ON_WALL_002);

  expect(statusbar).not.toHaveTextContent("Zielpunkt klicken");
  expect(screen.queryByRole("menu")).toBeNull();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  fireEvent.click(plan, ON_WALL_002);
  expect(moveObjects).not.toHaveBeenCalled();
});

test("a right click drops the first point of a wall like Escape and opens no menu", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  fireEvent.keyDown(document.body, { key: "w" });
  fireEvent.click(plan, BESIDE);

  rightClick(plan, ON_WALL_001);

  expect(screen.queryByRole("menu")).toBeNull();
  // The next click is a first point again.
  fireEvent.click(plan, { clientX: 500, clientY: 300 });
  expect(createWall).not.toHaveBeenCalled();
});

test("Escape and a click beside close the menu without a change; the selection stays", async () => {
  const backend = musterhausBackend();
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const plan = await openPlan(backend);

  rightClick(plan, ON_WALL_001);
  fireEvent.keyDown(await screen.findByRole("menu"), { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);

  rightClick(plan, ON_WALL_001);
  // The menu lies on a backdrop over the whole window; a click beside the menu hits it.
  const backdrop = (await screen.findByRole("menu")).parentElement as HTMLElement;
  fireEvent.pointerDown(backdrop, { button: 0 });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  expect(deleteObjects).not.toHaveBeenCalled();
});

test("the arrow keys move between the entries that are not greyed out, Enter runs one", async () => {
  const backend = musterhausBackend();
  const switchReferenceSides = vi.spyOn(backend, "switchReferenceSides");
  const plan = await openPlan(backend);
  rightClick(plan, ON_WALL_001);
  const menu = await screen.findByRole("menu");
  const entry = (name: string) => within(menu).getByRole("menuitem", { name });
  const press = (key: string) => fireEvent.keyDown(document.activeElement as HTMLElement, { key });
  expect(entry("Löschen")).toHaveFocus();

  press("ArrowDown");
  expect(entry("Bezugsseite")).toHaveFocus();
  // „Eigenschaften“ is greyed out: down goes round to the first.
  press("ArrowDown");
  expect(entry("Löschen")).toHaveFocus();
  press("ArrowUp");
  expect(entry("Bezugsseite")).toHaveFocus();
  fireEvent.click(entry("Eigenschaften"));
  expect(screen.getByRole("menu")).toBe(menu);

  press("Enter");

  expect(switchReferenceSides).toHaveBeenCalledExactlyOnceWith(["wall-001"]);
  expect(screen.queryByRole("menu")).toBeNull();
});

test("a blocked deletion from the menu shows its message as a toast, and the selection stays", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const before = await backend.projectState();
  if (before.status !== "ok") {
    throw new Error(before.error.message);
  }
  const message = "Die Bauteile wurden nicht gelöscht: wall wall-001 must declare parameters.height.";
  vi.spyOn(backend, "deleteObjects").mockResolvedValueOnce({
    status: "ok",
    data: { status: "blocked", report: [], message, state: before.data },
  });

  rightClick(plan, ON_WALL_001);
  const menu = await screen.findByRole("menu");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Löschen" }));

  expect(await screen.findByRole("alert")).toHaveTextContent(message);
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
});
