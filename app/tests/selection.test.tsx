import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { BackendProvider } from "../src/backend/BackendContext";
import {
  MOCK_EMPTY_PLAN,
  MockBackendClient,
  mockProject,
  mockWallMesh,
  withMockPlan,
} from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { Workspace } from "../src/workspace/Workspace";
import { findToolButton } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/** Walls of 4 m along x, each 0.24 m thick: wall-001 on y = 0, wall-002 on y = 3. */
const WALL_001 = mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 });
const WALL_002 = mockWallMesh("wall-002", { x: 0, y: 3 }, { x: 4, y: 3 });

/**
 * The state of the project Musterhaus: an Erdgeschoss with the walls `walls`, by default
 * wall-001 and wall-002, and an empty Obergeschoss. With both walls the plan of the
 * Erdgeschoss, when it opens, shows them in its middle, around (2, 1.5), at about 148 px
 * per metre (80 % of 600 px for 3.24 m): wall-001 lies at y ≈ 522 px, wall-002 at y ≈ 78 px,
 * and between them is nothing.
 */
function musterhaus(walls = [WALL_001, WALL_002]): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys.push({ id: "storey-upper", name: "Obergeschoss", elevation: 2.8, height: 3 });
  project.scenes = [
    withMockPlan({
      storeyId: "storey-ground",
      meshes: walls,
      walls: [],
      surfaces: [],
      ...MOCK_EMPTY_PLAN,
    }),
    { storeyId: "storey-upper", meshes: [], walls: [], surfaces: [], ...MOCK_EMPTY_PLAN },
  ];
  return project;
}

/** The mock with the project {@link musterhaus} on disk. */
function musterhausBackend(): MockBackendClient {
  const project = musterhaus();
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** Screen positions in the plan of {@link musterhaus} with both walls. */
const ON_WALL_001 = { clientX: 400, clientY: 522 };
const ON_WALL_002 = { clientX: 400, clientY: 78 };
const BETWEEN_THE_WALLS = { clientX: 400, clientY: 300 };
/** Rectangles from corner to corner, 200 × 80 px, across the middle of one wall each. */
const ACROSS_WALL_001 = [
  { clientX: 300, clientY: 480 },
  { clientX: 500, clientY: 560 },
] as const;
const ACROSS_WALL_002 = [
  { clientX: 300, clientY: 40 },
  { clientX: 500, clientY: 120 },
] as const;
/** Rectangles from corner to corner, 640 × 80 px, around the whole of one wall each. */
const AROUND_WALL_001 = [
  { clientX: 80, clientY: 480 },
  { clientX: 720, clientY: 560 },
] as const;
const AROUND_WALL_002 = [
  { clientX: 80, clientY: 40 },
  { clientX: 720, clientY: 120 },
] as const;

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

test("a click on a wall selects just this wall: the plan shows it highlighted and the hint text its ID", async () => {
  const plan = await openPlan(musterhausBackend());
  const statusbar = screen.getByRole("contentinfo");

  fireEvent.click(plan, ON_WALL_001);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  expect(statusbar).toHaveTextContent("wall-001");

  fireEvent.click(plan, ON_WALL_002);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  expect(statusbar).toHaveTextContent("wall-002");
  expect(statusbar).not.toHaveTextContent("wall-001");
});

test("a click beside every wall and Escape clear the selection, and selecting calls no method of the backend", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  const called = watchBackend(backend);

  fireEvent.click(plan, ON_WALL_001);
  fireEvent.click(plan, BETWEEN_THE_WALLS);
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
  expect(statusbar).toHaveTextContent("Bereit.");

  fireEvent.click(plan, ON_WALL_002);
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
  expect(statusbar).toHaveTextContent("Bereit.");

  expect(called()).toEqual([]);
});

test("Shift+click adds a wall to the selection and takes it out again; with several the hint text counts them", async () => {
  const plan = await openPlan(musterhausBackend());
  const statusbar = screen.getByRole("contentinfo");

  fireEvent.click(plan, ON_WALL_001);
  fireEvent.click(plan, { ...ON_WALL_002, shiftKey: true });
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
  expect(statusbar).toHaveTextContent("2 Bauteile ausgewählt");

  // Shift+click beside every wall leaves the selection as it is.
  fireEvent.click(plan, { ...BETWEEN_THE_WALLS, shiftKey: true });
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);

  fireEvent.click(plan, { ...ON_WALL_001, shiftKey: true });
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  expect(statusbar).toHaveTextContent("wall-002");
  expect(statusbar).not.toHaveTextContent("ausgewählt");

  fireEvent.click(plan, { ...ON_WALL_002, shiftKey: true });
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
  expect(statusbar).toHaveTextContent("Bereit.");
});

test("a rectangle selects the walls it touches instead of the selection, with Shift in addition to it, and calls no method of the backend", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  const called = watchBackend(backend);

  fireEvent.click(plan, ON_WALL_001);
  drag(plan, ...ACROSS_WALL_002);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  expect(statusbar).toHaveTextContent("wall-002");

  drag(plan, ...ACROSS_WALL_001, { shiftKey: true });
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
  expect(statusbar).toHaveTextContent("2 Bauteile ausgewählt");

  // A rectangle between the walls touches none: nothing is selected.
  drag(plan, { clientX: 300, clientY: 250 }, { clientX: 500, clientY: 350 });
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
  expect(statusbar).toHaveTextContent("Bereit.");

  expect(called()).toEqual([]);
});

test("with the Auswahlmethode „vollständig enthalten“ a rectangle selects only the walls it contains, with Shift in addition; „berührt“ is the start", async () => {
  const plan = await openPlan(musterhausBackend());
  const method = await selectionMethodField();
  expect(method).toHaveDisplayValue("berührt");
  expect(within(method).getAllByRole("option").map((option) => option.textContent)).toEqual([
    "berührt",
    "vollständig enthalten",
  ]);

  fireEvent.change(method, { target: { value: "contained" } });
  expect(await selectionMethodField()).toHaveDisplayValue("vollständig enthalten");

  // Across the middle of wall-001 it only touches it: nothing is selected.
  fireEvent.click(plan, ON_WALL_002);
  drag(plan, ...ACROSS_WALL_001);
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);

  drag(plan, ...AROUND_WALL_001);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  drag(plan, ...AROUND_WALL_002, { shiftKey: true });
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
  // With Shift, a rectangle that contains nothing leaves the selection as it is.
  drag(plan, ...ACROSS_WALL_001, { shiftKey: true });
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);

  // Back on „berührt“, the rectangle across the middle selects the wall again.
  fireEvent.change(await selectionMethodField(), { target: { value: "touched" } });
  drag(plan, ...ACROSS_WALL_001);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
});

test("while dragging, the plan previews the rectangle, dashed with „berührt“ and solid with „vollständig enthalten“; once released or cancelled, it does not", async () => {
  await openPlan(musterhausBackend());
  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Obergeschoss" }));
  // The Obergeschoss has no walls: its plan shows the project origin in its middle at
  // 50 px per metre, so the point (x, y) lies at (400 + 50·x, 300 − 50·y) px.
  const plan = screen.getByRole("img", { name: "Grundriss Obergeschoss" });

  // From (1, −1) over (2, 2) to (3, 4).
  fireEvent.pointerDown(plan, { button: 0, buttons: 1, pointerId: 1, clientX: 450, clientY: 350 });
  fireEvent.pointerMove(plan, { buttons: 1, pointerId: 1, clientX: 500, clientY: 200 });
  expect(viewportContent(plan)?.preview).toEqual([
    { kind: "rectangle", corners: [near(1, -1), near(2, 2)], dashed: true },
  ]);
  fireEvent.pointerMove(plan, { buttons: 1, pointerId: 1, clientX: 550, clientY: 100 });
  expect(viewportContent(plan)?.preview).toEqual([
    { kind: "rectangle", corners: [near(1, -1), near(3, 4)], dashed: true },
  ]);
  fireEvent.pointerUp(plan, { button: 0, buttons: 0, pointerId: 1, clientX: 550, clientY: 100 });
  fireEvent.click(plan, { button: 0, clientX: 550, clientY: 100 });
  expect(viewportContent(plan)?.preview).toEqual([]);

  // A drag the browser cancels takes its rectangle with it.
  fireEvent.pointerDown(plan, { button: 0, buttons: 1, pointerId: 1, clientX: 450, clientY: 350 });
  fireEvent.pointerMove(plan, { buttons: 1, pointerId: 1, clientX: 500, clientY: 200 });
  expect(viewportContent(plan)?.preview).toHaveLength(1);
  fireEvent.pointerCancel(plan, { pointerId: 1, clientX: 500, clientY: 200 });
  expect(viewportContent(plan)?.preview).toEqual([]);

  // The method holds for every floor plan: chosen here, the rectangle is solid.
  fireEvent.change(await selectionMethodField(), { target: { value: "contained" } });
  fireEvent.pointerDown(plan, { button: 0, buttons: 1, pointerId: 1, clientX: 450, clientY: 350 });
  fireEvent.pointerMove(plan, { buttons: 1, pointerId: 1, clientX: 500, clientY: 200 });
  expect(viewportContent(plan)?.preview).toEqual([
    { kind: "rectangle", corners: [near(1, -1), near(2, 2)], dashed: false },
  ]);
  fireEvent.pointerCancel(plan, { pointerId: 1, clientX: 500, clientY: 200 });
});

test("Q switches to „Auswahl“ and W to „Wand“, but not in an input field, in a dialog or with Ctrl; Escape at „Wand“ without a wall begun goes back to „Auswahl“", async () => {
  await openPlan(musterhausBackend());
  await expectTool("Auswahl");

  fireEvent.keyDown(document.body, { key: "w" });
  await expectTool("Wand");
  fireEvent.keyDown(document.body, { key: "q" });
  await expectTool("Auswahl");
  fireEvent.keyDown(document.body, { key: "w", ctrlKey: true });
  await expectTool("Auswahl");

  fireEvent.keyDown(document.body, { key: "W" });
  fireEvent.keyDown(document.body, { key: "Escape" });
  await expectTool("Auswahl");

  // In the dialog „Model Commit“, in its message field and on its buttons, Q and W are
  // no shortcuts.
  const banner = screen.getByRole("banner");
  fireEvent.click(await within(banner).findByRole("button", { name: "Model Commit" }));
  const dialog = screen.getByRole("dialog", { name: "Model Commit" });
  fireEvent.keyDown(within(dialog).getByRole("textbox", { name: "Nachricht" }), { key: "w" });
  fireEvent.keyDown(within(dialog).getByRole("button", { name: "Abbrechen" }), { key: "w" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));
  await expectTool("Auswahl");

  fireEvent.keyDown(document.body, { key: "w" });
  fireEvent.click(within(banner).getByRole("button", { name: "Model Commit" }));
  const again = screen.getByRole("dialog", { name: "Model Commit" });
  fireEvent.keyDown(within(again).getByRole("textbox", { name: "Nachricht" }), { key: "q" });
  fireEvent.keyDown(within(again).getByRole("button", { name: "Abbrechen" }), { key: "q" });
  await expectTool("Wand");
});

test("switching to another tab and switching on „Wand“ clear the selection", async () => {
  const plan = await openPlan(musterhausBackend());
  const statusbar = screen.getByRole("contentinfo");

  fireEvent.click(plan, ON_WALL_001);
  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Obergeschoss" }));
  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss" }));
  const again = screen.getByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(viewportContent(again)?.highlightedIds).toEqual([]);
  expect(statusbar).toHaveTextContent("Bereit.");

  fireEvent.click(again, ON_WALL_002);
  expect(viewportContent(again)?.highlightedIds).toEqual(["wall-002"]);
  fireEvent.keyDown(document.body, { key: "w" });
  expect(viewportContent(again)?.highlightedIds).toEqual([]);
  fireEvent.keyDown(document.body, { key: "q" });
  expect(viewportContent(again)?.highlightedIds).toEqual([]);
  expect(statusbar).toHaveTextContent("Bereit.");
});

test("after a change of the project only the IDs still in the scene stay selected", async () => {
  // The workspace gets the state of the project after a change from the app; selecting
  // changes nothing, so the test hands it over itself.
  const backend = musterhausBackend();
  const workspace = (project: ProjectState) => (
    <BackendProvider backend={backend}>
      <Workspace project={project} onChanged={() => {}} onClosed={() => {}} />
    </BackendProvider>
  );
  const { rerender } = render(workspace(musterhaus()));
  const plan = screen.getByRole("img", { name: "Grundriss Erdgeschoss" });
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, ON_WALL_001);

  // A new wall-003 leaves the selection as it is.
  const wall003 = mockWallMesh("wall-003", { x: 0, y: 6 }, { x: 4, y: 6 });
  rerender(workspace(musterhaus([WALL_001, WALL_002, wall003])));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  expect(statusbar).toHaveTextContent("wall-001");

  // Without wall-001 nothing is selected, also once it is back.
  rerender(workspace(musterhaus([WALL_002, wall003])));
  expect(statusbar).not.toHaveTextContent("wall-001");
  expect(statusbar).toHaveTextContent("Bereit.");
  rerender(workspace(musterhaus([WALL_001, WALL_002, wall003])));
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
  expect(statusbar).toHaveTextContent("Bereit.");
});

/**
 * Expects the tool `name` on and the other one off, as the buttons of their actions in the
 * toolbar show it. The toolbar shows an action only once the plan offers it, after the plan
 * itself, so the buttons are waited for.
 */
async function expectTool(name: "Auswahl" | "Wand"): Promise<void> {
  for (const tool of ["Auswahl", "Wand"] as const) {
    expect(await findToolButton(tool)).toHaveAttribute(
      "aria-pressed",
      String(tool === name),
    );
  }
}

/** The field „Auswahlmethode“ of the infobox, once it is there. */
async function selectionMethodField(): Promise<HTMLSelectElement> {
  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  return (await within(infobox).findByRole("combobox", {
    name: "Auswahlmethode",
  })) as HTMLSelectElement;
}

/** A point on the screen, as pointer events give it. */
type ScreenPoint = { readonly clientX: number; readonly clientY: number };

/**
 * Drags in `plan` with the primary button from `from` to `to`, as the browser reports it:
 * press, move, release and then the click.
 */
function drag(
  plan: HTMLElement,
  from: ScreenPoint,
  to: ScreenPoint,
  keys: { shiftKey?: boolean } = {},
): void {
  fireEvent.pointerDown(plan, { button: 0, buttons: 1, pointerId: 1, ...from, ...keys });
  fireEvent.pointerMove(plan, { buttons: 1, pointerId: 1, ...to, ...keys });
  fireEvent.pointerUp(plan, { button: 0, buttons: 0, pointerId: 1, ...to, ...keys });
  fireEvent.click(plan, { button: 0, ...to, ...keys });
}

/** The project point (x, y), up to rounding. */
function near(x: number, y: number) {
  return { x: expect.closeTo(x, 9), y: expect.closeTo(y, 9) };
}

/** Watches every method of `backend`; the result names those called since, in order. */
function watchBackend(backend: MockBackendClient): () => string[] {
  const names = Object.getOwnPropertyNames(MockBackendClient.prototype).filter(
    (name) => name !== "constructor",
  ) as (keyof MockBackendClient)[];
  const spies = names.map((name) => ({ name, spy: vi.spyOn(backend, name) }));
  return () =>
    spies
      .flatMap(({ name, spy }) => spy.mock.invocationCallOrder.map((order) => ({ name, order })))
      .sort((a, b) => a.order - b.order)
      .map(({ name }) => name);
}
