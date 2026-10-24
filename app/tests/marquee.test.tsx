import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";
import { findToolButton, toolButton, showOtherPanels } from "./shellButtons";

/*
 * Strg+A und Markierungsbereich (#162): Strg+A wählt alle Bauteile des Geschosses, mit
 * Markierungsbereich nur die, die ihn berühren; ebenso *Suchen & Auswählen* und *Alle
 * gleichen*, und die *3D*-View zeigt nur sie. Der Bereich ist lokal, kein Undo-Schritt.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the views get 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * Musterhaus with the walls wall-001 on y = 0 and wall-002 on y = 3 in the Erdgeschoss, each
 * 4 m along x and 0.24 m thick, and the same two above them in the Obergeschoss, 3 m up:
 * wall-003 on y = 0 and wall-004 on y = 3. The plan of the Erdgeschoss shows its walls in its
 * middle, around (2, 1.5), at about 148 px per metre (80 % of 600 px for 3.24 m): wall-001
 * lies at y ≈ 522 px (504 to 540), wall-002 at y ≈ 78 px (60 to 96), both from x ≈ 104 to
 * 696 px.
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    ...project.storeys,
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
    mockStoreyScene("storey-upper", [
      { entityId: "wall-003", start: { x: 0, y: 0 }, end: { x: 4, y: 0 }, measures: { elevation: 3 } },
      { entityId: "wall-004", start: { x: 0, y: 3 }, end: { x: 4, y: 3 }, measures: { elevation: 3 } },
    ]),
  ];
  return project;
}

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
  await showOtherPanels();
  return plan;
}

/** Presses Strg+A. */
function selectAll(): void {
  fireEvent.keyDown(document.body, { key: "a", ctrlKey: true });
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

test("Strg+A selects every component of the Storey of the floor plan, without calling the backend", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const called = watchBackend(backend);

  selectAll();

  // wall-003 and wall-004 lie in the Obergeschoss.
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
  expect(screen.getByRole("contentinfo")).toHaveTextContent("2 Bauteile ausgewählt");
  expect(called()).toEqual([]);
});

/** A point on the screen, as pointer events give it. */
type ScreenPoint = { readonly clientX: number; readonly clientY: number };

/** Clicks in `plan` at each of `points`, in turn, with the pointer moved there first. */
function clickAt(plan: HTMLElement, ...points: readonly ScreenPoint[]): void {
  for (const point of points) {
    fireEvent.pointerMove(plan, { pointerId: 1, ...point });
    fireEvent.click(plan, { button: 0, ...point });
  }
}

/** The field `name` of the infobox, once it is there. */
async function infoboxField(name: string): Promise<HTMLSelectElement> {
  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  return (await within(infobox).findByRole("combobox", { name })) as HTMLSelectElement;
}

/** The texts of the options of `field`. */
function options(field: HTMLSelectElement): (string | null)[] {
  return within(field)
    .getAllByRole("option")
    .map((option) => option.textContent);
}

/** The project point (x, y), up to half a centimetre. */
function near(x: number, y: number) {
  return { x: expect.closeTo(x, 2), y: expect.closeTo(y, 2) };
}

/** Screen positions on the body of wall-001 and wall-002, beside their axes. */
const ON_WALL_001 = { clientX: 400, clientY: 528 };
const ON_WALL_002 = { clientX: 400, clientY: 72 };

/** Corners of a rectangle of 200 × 80 px across the middle of wall-001 alone. */
const ACROSS_WALL_001 = [
  { clientX: 300, clientY: 480 },
  { clientX: 500, clientY: 560 },
] as const;

test("the tool „Markierungsbereich“ draws a rectangle with two clicks, dashed in the plan; Strg+A then selects only what touches it", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const called = watchBackend(backend);

  fireEvent.click(toolButton("Markierungsbereich"));
  expect(toolButton("Markierungsbereich")).toHaveAttribute("aria-pressed", "true");
  const shape = await infoboxField("Form");
  expect(shape).toHaveDisplayValue("Rechteck");
  expect(options(shape)).toEqual(["Rechteck", "Polygon"]);
  const scope = await infoboxField("Geltung");
  expect(scope).toHaveDisplayValue("einfach");
  expect(options(scope)).toEqual(["einfach", "alle Geschosse"]);

  clickAt(plan, ...ACROSS_WALL_001);

  expect(viewportContent(plan)?.preview).toContainEqual({
    kind: "polygon",
    points: [near(1.325, 0.285), near(2.675, 0.285), near(2.675, -0.255), near(1.325, -0.255)],
    dashed: true,
  });
  expect(called()).toEqual([]);

  selectAll();

  expect(toolButton("Auswahl")).toHaveAttribute("aria-pressed", "true");
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  // The Markierungsbereich stays with „Auswahl“.
  expect(viewportContent(plan)?.preview).toContainEqual(
    expect.objectContaining({ kind: "polygon", dashed: true }),
  );
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.undoSteps).toEqual([]);
});

test("a drag with the tool „Markierungsbereich“ draws the rectangle from corner to corner", async () => {
  const plan = await openPlan(musterhausBackend());
  fireEvent.click(toolButton("Markierungsbereich"));
  const [from, to] = ACROSS_WALL_001;

  fireEvent.pointerDown(plan, { button: 0, buttons: 1, pointerId: 1, ...from });
  fireEvent.pointerMove(plan, { buttons: 1, pointerId: 1, ...to });
  fireEvent.pointerUp(plan, { button: 0, buttons: 0, pointerId: 1, ...to });
  fireEvent.click(plan, { button: 0, ...to });

  expect(marqueeOutlines(plan)).toEqual([
    {
      kind: "polygon",
      points: [near(1.325, 0.285), near(2.675, 0.285), near(2.675, -0.255), near(1.325, -0.255)],
      dashed: true,
    },
  ]);
  selectAll();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
});

test("with the Form „Polygon“ each click sets a point and a click on the first closes it; Strg+A selects what touches the polygon, not what only its bounding box holds", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(toolButton("Markierungsbereich"));
  fireEvent.change(await infoboxField("Form"), { target: { value: "polygon" } });
  expect(await infoboxField("Form")).toHaveDisplayValue("Polygon");

  // A triangle over the left part of wall-001, whose slanted side passes left of wall-002.
  clickAt(plan, { clientX: 60, clientY: 560 }, { clientX: 360, clientY: 560 });
  expect(screen.getByRole("contentinfo")).toHaveTextContent(
    "Klick auf den ersten Punkt, Doppelklick oder Enter schließt",
  );
  clickAt(plan, { clientX: 60, clientY: 40 }, { clientX: 60, clientY: 560 });

  const outlines = viewportContent(plan)?.preview.filter(
    (shape) => shape.kind === "polygon" && shape.dashed === true,
  );
  expect(outlines).toEqual([
    {
      kind: "polygon",
      points: [near(-0.295, -0.255), near(1.73, -0.255), near(-0.295, 3.255)],
      dashed: true,
    },
  ]);

  selectAll();

  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
});

test("Backspace takes back the last point of a polygon being drawn, and deletes nothing selected; Enter closes it", async () => {
  const backend = musterhausBackend();
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const plan = await openPlan(backend);
  fireEvent.click(plan, ON_WALL_002);
  fireEvent.click(toolButton("Markierungsbereich"));
  fireEvent.change(await infoboxField("Form"), { target: { value: "polygon" } });
  clickAt(
    plan,
    { clientX: 60, clientY: 560 },
    { clientX: 360, clientY: 560 },
    { clientX: 360, clientY: 300 },
  );

  fireEvent.keyDown(document.body, { key: "Backspace" });

  expect(deleteObjects).not.toHaveBeenCalled();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  clickAt(plan, { clientX: 60, clientY: 40 });
  fireEvent.keyDown(document.body, { key: "Enter" });
  expect(marqueeOutlines(plan)).toEqual([
    {
      kind: "polygon",
      points: [near(-0.295, -0.255), near(1.73, -0.255), near(-0.295, 3.255)],
      dashed: true,
    },
  ]);
});

/** The dashed outlines of the plan: the Markierungsbereich and the one being drawn. */
function marqueeOutlines(plan: HTMLElement): unknown[] {
  return (viewportContent(plan)?.preview ?? []).filter(
    (shape) => shape.kind === "polygon" && shape.dashed === true,
  );
}

/** Presses Escape. */
function escape(): void {
  fireEvent.keyDown(document.body, { key: "Escape" });
}

test("Escape takes back the area being drawn, then the tool, then the selection, and as its last step the Markierungsbereich; so does the button at the plan", async () => {
  const plan = await openPlan(musterhausBackend());
  fireEvent.click(toolButton("Markierungsbereich"));
  expect(screen.queryByRole("button", { name: "Markierungsbereich entfernen" })).toBeNull();

  clickAt(plan, ACROSS_WALL_001[0]);
  expect(screen.getByRole("contentinfo")).toHaveTextContent(
    "Markierungsbereich: gegenüberliegende Ecke klicken, Escape bricht ab.",
  );
  escape();
  expect(marqueeOutlines(plan)).toEqual([]);
  expect(toolButton("Markierungsbereich")).toHaveAttribute("aria-pressed", "true");

  clickAt(plan, ...ACROSS_WALL_001);
  selectAll();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);

  escape();
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
  expect(marqueeOutlines(plan)).toHaveLength(1);
  escape();
  expect(marqueeOutlines(plan)).toEqual([]);
  selectAll();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);

  fireEvent.click(toolButton("Markierungsbereich"));
  clickAt(plan, ...ACROSS_WALL_001);
  expect(marqueeOutlines(plan)).toHaveLength(1);
  fireEvent.click(screen.getByRole("button", { name: "Markierungsbereich entfernen" }));
  expect(marqueeOutlines(plan)).toEqual([]);
  expect(screen.queryByRole("button", { name: "Markierungsbereich entfernen" })).toBeNull();
});

/** Draws a rectangle across the middle of wall-001 as the Markierungsbereich of `plan`, back with „Auswahl“. */
function markWall001(plan: HTMLElement): void {
  fireEvent.click(toolButton("Markierungsbereich"));
  clickAt(plan, ...ACROSS_WALL_001);
  fireEvent.click(toolButton("Auswahl"));
}

test("with a Markierungsbereich, *Suchen & Auswählen* selects and counts only the hits that touch it", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  markWall001(plan);
  const search = screen.getByRole("region", { name: "Suchen & Auswählen" });

  fireEvent.click(within(search).getByRole("button", { name: "Auswählen" }));

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]));
  expect(within(search).getByRole("status")).toHaveTextContent("1 Treffer");

  // „Abziehen“ takes out only the hits in it, too.
  fireEvent.click(plan, ON_WALL_002);
  fireEvent.click(plan, { ...ON_WALL_001, shiftKey: true });
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
  fireEvent.click(within(search).getByRole("button", { name: "Abziehen" }));
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]));
});

test("with a Markierungsbereich, „Alle gleichen auswählen“ selects only the like components that touch it", async () => {
  const backend = musterhausBackend();
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  const plan = await openPlan(backend);
  markWall001(plan);

  fireEvent.contextMenu(plan, { button: 2, ...ON_WALL_002 });
  const menu = await screen.findByRole("menu");
  fireEvent.click(
    within(menu).getByRole("menuitem", { name: "Alle gleichen auswählen: gleicher Typ" }),
  );

  await waitFor(() => expect(selectByCriteria).toHaveBeenCalled());
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]));
});

/** Opens the tab 3D with the action „3D“; returns its view. */
async function openThreeD(): Promise<HTMLElement> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  return screen.findByRole("img", { name: "3D" });
}

/** Shows the floor plan of `storey` with its tab; returns its plan. */
async function showFloorPlan(storey: string): Promise<HTMLElement> {
  fireEvent.click(screen.getByRole("tab", { name: `Grundriss ${storey}` }));
  const plan = await screen.findByRole("img", { name: `Grundriss ${storey}` });
  await findToolButton("Wand");
  return plan;
}

test("the 3D view shows only the components that touch the Markierungsbereich of the floor plan shown last: „einfach“ those of its Storey, „alle Geschosse“ those of every Storey", async () => {
  await openPlan(musterhausBackend());
  expect(modelViewportContent(await openThreeD())?.objectIds).toEqual([
    "wall-001",
    "wall-002",
    "wall-003",
    "wall-004",
  ]);
  markWall001(await showFloorPlan("Erdgeschoss"));

  expect(modelViewportContent(await openThreeD())?.objectIds).toEqual(["wall-001"]);

  await showFloorPlan("Erdgeschoss");
  fireEvent.click(toolButton("Markierungsbereich"));
  fireEvent.change(await infoboxField("Geltung"), { target: { value: "allStoreys" } });

  expect(modelViewportContent(await openThreeD())?.objectIds).toEqual(["wall-001", "wall-003"]);

  // The Obergeschoss has a Markierungsbereich of its own, none yet.
  const upper = await showFloorPlan("Obergeschoss");
  expect(marqueeOutlines(upper)).toEqual([]);
  selectAll();
  expect(viewportContent(upper)?.highlightedIds).toEqual(["wall-003", "wall-004"]);
  expect(modelViewportContent(await openThreeD())?.objectIds).toHaveLength(4);
  const lower = await showFloorPlan("Erdgeschoss");
  expect(marqueeOutlines(lower)).toHaveLength(1);
});

test("in 3D with a Markierungsbereich, Strg+A and *Suchen & Auswählen* select what it shows; Escape after the selection, or the button, removes it", async () => {
  const plan = await openPlan(musterhausBackend());
  fireEvent.click(toolButton("Markierungsbereich"));
  fireEvent.change(await infoboxField("Geltung"), { target: { value: "allStoreys" } });
  clickAt(plan, ...ACROSS_WALL_001);
  let view = await openThreeD();

  selectAll();
  expect(modelViewportContent(view)?.highlightedIds).toEqual(["wall-001", "wall-003"]);
  escape();
  expect(modelViewportContent(view)?.highlightedIds).toEqual([]);
  const search = screen.getByRole("region", { name: "Suchen & Auswählen" });
  fireEvent.click(within(search).getByRole("button", { name: "Auswählen" }));
  await waitFor(() =>
    expect(modelViewportContent(view)?.highlightedIds).toEqual(["wall-001", "wall-003"]),
  );
  expect(within(search).getByRole("status")).toHaveTextContent("2 Treffer");

  escape();
  escape();
  expect(modelViewportContent(view)?.objectIds).toHaveLength(4);
  expect(screen.queryByRole("button", { name: "Markierungsbereich entfernen" })).toBeNull();
  expect(marqueeOutlines(await showFloorPlan("Erdgeschoss"))).toEqual([]);

  markWall001(await showFloorPlan("Erdgeschoss"));
  view = await openThreeD();
  expect(modelViewportContent(view)?.objectIds).toEqual(["wall-001", "wall-003"]);
  fireEvent.click(screen.getByRole("button", { name: "Markierungsbereich entfernen" }));
  expect(modelViewportContent(view)?.objectIds).toHaveLength(4);
});
