import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MOCK_EMPTY_PLAN, MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { computedColours, contrastRatio } from "./computedColours";
import { findToolButton } from "./shellButtons";

// Konstruktionsmethoden of the wall tool (#141): Einzeln, Polywand and Rechteck, chosen in
// the palette at the pointer or in the infobox field „Methode“.

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px. Its Storeys have no walls, so the
  // plan shows the project origin in its middle at 50 px per metre: the point (x, y) lies
  // at (400 + 50·x, 300 − 50·y) px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/** The mock with the empty project Musterhaus: an Erdgeschoss and an Obergeschoss. */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys.push({ id: "storey-upper", name: "Obergeschoss", elevation: 2.8, height: 3 });
  project.scenes.push({
    storeyId: "storey-upper",
    meshes: [],
    walls: [],
    surfaces: [],
    ...MOCK_EMPTY_PLAN,
  });
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** Opens Musterhaus and its floor plan of the Erdgeschoss, with the wall tool on. */
async function openWallTool(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(await findToolButton("Wand"));
  return plan;
}

/** The point (x, y) of the plan on the screen. */
function at(x: number, y: number): { clientX: number; clientY: number } {
  return { clientX: 400 + 50 * x, clientY: 300 - 50 * y };
}

/** Clicks the point (x, y) of `plan`. */
function click(plan: HTMLElement, x: number, y: number): void {
  fireEvent.click(plan, at(x, y));
}

/**
 * Clicks the point (x, y) of `plan` as the user does: the pointer moves there, presses and
 * releases, and the browser sends the click (#200).
 */
function userClick(plan: HTMLElement, x: number, y: number): void {
  const pointer = { ...at(x, y), pointerId: 1, button: 0 };
  fireEvent.pointerMove(plan, pointer);
  fireEvent.pointerDown(plan, { ...pointer, buttons: 1 });
  fireEvent.pointerUp(plan, pointer);
  fireEvent.click(plan, pointer);
}

/** The palette of the methods at the pointer; throws if it is not there. */
function palette(): HTMLElement {
  return screen.getByRole("toolbar", { name: "Methode" });
}

/** The infobox field „Methode“, once it is there. */
function methodField(): Promise<HTMLElement> {
  return within(
    within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" }),
  ).findByRole("combobox", { name: "Methode" });
}

/** Chooses the method `label` in the palette at the pointer. */
async function chooseMethod(label: string): Promise<void> {
  await methodField();
  fireEvent.click(within(palette()).getByRole("button", { name: label }));
}

/** The command „Rückgängig“ in the topbar. */
function undoCommand(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" });
}

/** The preview of `plan` without the labels and snap markers at the pointer. */
function lines(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "line");
}

/** The new wall from `start` to `end` as the wall tool sends it, connected as `connections`. */
function sentWall(
  start: [number, number],
  end: [number, number],
  connections: object = { start: [], end: [] },
) {
  return {
    baseStorey: "storey-ground",
    start,
    end,
    parameters: expect.arrayContaining([{ key: "thickness", value: 0.24 }]),
    connections,
  };
}

test("until the first point the palette at the pointer offers the methods; its choice and that of the infobox field „Methode“ follow each other and stay for the session", async () => {
  const plan = await openWallTool(musterhausBackend());
  const field = await methodField();

  expect(
    within(palette())
      .getAllByRole("button")
      .map((button) => [button.textContent, button.getAttribute("aria-pressed")]),
  ).toEqual([
    ["Einzeln", "true"],
    ["Polywand", "false"],
    ["Rechteck", "false"],
    ["Gedrehtes Rechteck", "false"],
    ["Bogen: Mitte und Radius", "false"],
    ["Bogen: drei Punkte", "false"],
    ["Bogen: tangential", "false"],
  ]);
  expect(field).toHaveDisplayValue("Einzeln");

  fireEvent.click(within(palette()).getByRole("button", { name: "Polywand" }));
  await waitFor(() => expect(field).toHaveDisplayValue("Polywand"));
  expect(within(palette()).getByRole("button", { name: "Polywand" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );

  fireEvent.change(field, { target: { value: "rectangle" } });
  await waitFor(() =>
    expect(within(palette()).getByRole("button", { name: "Rechteck" })).toHaveAttribute(
      "aria-pressed",
      "true",
    ),
  );

  // With the first point the palette goes; the field stays.
  click(plan, 0, 0);
  expect(screen.queryByRole("toolbar", { name: "Methode" })).toBeNull();
  expect(await methodField()).toHaveDisplayValue("Rechteck");

  // „Auswahl“, then „Wand“ again, and the floor plan of another Storey: still Rechteck.
  fireEvent.keyDown(document.body, { key: "Escape" });
  fireEvent.keyDown(document.body, { key: "q" });
  expect(screen.queryByRole("combobox", { name: "Methode" })).toBeNull();
  fireEvent.click(await screen.findByRole("tab", { name: "Grundriss Obergeschoss" }));
  fireEvent.click(await findToolButton("Wand"));
  expect(await methodField()).toHaveDisplayValue("Rechteck");
});

test("„Einzeln“ draws one wall from two clicks with „Wand anlegen“, as before", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  await methodField();

  click(plan, 0, 0);
  click(plan, 4, 0);

  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall).toHaveBeenCalledWith(sentWall([0, 0], [4, 0]));
});

test("„Polywand“ draws point by point and ends with Enter: the walls go as one open chain „Wände anlegen“, one Undo Step", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await chooseMethod("Polywand");

  click(plan, 0, 0);
  click(plan, 4, 0);
  fireEvent.pointerMove(plan, { ...at(4, 3), pointerId: 1 });
  // The wall set and the next one up to the pointer.
  expect(lines(plan)).toEqual([
    { kind: "line", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    { kind: "line", start: { x: 4, y: 0 }, end: { x: 4, y: 3 } },
  ]);
  click(plan, 4, 3);
  expect(createWalls).not.toHaveBeenCalled();
  fireEvent.keyDown(document.body, { key: "Enter" });

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenCalledWith(
    [sentWall([0, 0], [4, 0]), sentWall([4, 0], [4, 3])],
    "open",
  );
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );
  expect(undoCommand()).toHaveAttribute("title", "Rückgängig: Wände anlegen (Strg+Z)");

  // One step takes back both walls.
  fireEvent.click(undoCommand());
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));
});

test("a double click ends the Polywand at its point; a click on the first point closes it", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await chooseMethod("Polywand");

  // A double click: two clicks at the same point, then the double click.
  click(plan, 0, 0);
  click(plan, 3, 0);
  click(plan, 3, 2);
  click(plan, 3, 2);
  fireEvent.dblClick(plan, at(3, 2));

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenLastCalledWith(
    [sentWall([0, 0], [3, 0]), sentWall([3, 0], [3, 2])],
    "open",
  );

  // Back on the first point, 4 px beside it: the ring is closed.
  click(plan, -5, 0);
  click(plan, -1, 0);
  click(plan, -1, 2);
  fireEvent.click(plan, { clientX: 400 - 50 * 5 + 4, clientY: 300 - 3 });

  await waitFor(() => expect(createWalls).toHaveBeenCalledTimes(2));
  expect(createWalls).toHaveBeenLastCalledWith(
    [sentWall([-5, 0], [-1, 0]), sentWall([-1, 0], [-1, 2]), sentWall([-1, 2], [-5, 0])],
    "closed",
  );
});

test("in the Polywand Backspace takes back the last point and Escape the whole chain", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await chooseMethod("Polywand");

  click(plan, 0, 0);
  click(plan, 4, 0);
  click(plan, 4, 3);
  fireEvent.keyDown(document.body, { key: "Backspace" });
  fireEvent.pointerMove(plan, { ...at(2, 2), pointerId: 1 });
  expect(lines(plan)).toEqual([
    { kind: "line", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    { kind: "line", start: { x: 4, y: 0 }, end: { x: 2, y: 2 } },
  ]);

  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(lines(plan)).toEqual([]);
  // The tool stays on with its method, ready for a new chain.
  expect(palette()).toBeInTheDocument();
  fireEvent.keyDown(document.body, { key: "Enter" });
  expect(createWalls).not.toHaveBeenCalled();
});

test("the Polywand connects its start and its end to the wall ends they snap to, like „Wand anlegen“, and takes typed lengths", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await methodField();
  // wall-001 from (0, 0) to (0, 4) with „Einzeln“.
  click(plan, 0, 0);
  click(plan, 0, 4);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  await chooseMethod("Polywand");

  // 5 px beside the end (0, 4), then 3 m typed along +x, then the start (0, 0).
  fireEvent.click(plan, { clientX: 405, clientY: 100 });
  fireEvent.pointerMove(plan, { ...at(2, 4), pointerId: 1 });
  fireEvent.keyDown(document.body, { key: "3" });
  fireEvent.keyDown(await screen.findByRole("textbox", { name: "Länge" }), { key: "Enter" });
  fireEvent.click(plan, { clientX: 404, clientY: 303 });
  fireEvent.keyDown(document.body, { key: "Enter" });

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenCalledWith(
    [
      sentWall([0, 4], [3, 4], { start: [{ wallId: "wall-001", end: "end" }], end: [] }),
      sentWall([3, 4], [0, 0], { start: [], end: [{ wallId: "wall-001", end: "start" }] }),
    ],
    "open",
  );
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
});

test("„Rechteck“ makes four walls from two opposite corners, connected all round, as one Undo Step", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await chooseMethod("Rechteck");

  click(plan, 0, 0);
  fireEvent.pointerMove(plan, { ...at(5, 4), pointerId: 1 });
  expect(lines(plan)).toEqual([
    { kind: "line", start: { x: 0, y: 0 }, end: { x: 5, y: 0 } },
    { kind: "line", start: { x: 5, y: 0 }, end: { x: 5, y: 4 } },
    { kind: "line", start: { x: 5, y: 4 }, end: { x: 0, y: 4 } },
    { kind: "line", start: { x: 0, y: 4 }, end: { x: 0, y: 0 } },
  ]);
  click(plan, 5, 4);

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenCalledWith(
    [
      sentWall([0, 0], [5, 0]),
      sentWall([5, 0], [5, 4]),
      sentWall([5, 4], [0, 4]),
      sentWall([0, 4], [0, 0]),
    ],
    "closed",
  );
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual([
      "wall-001",
      "wall-002",
      "wall-003",
      "wall-004",
    ]),
  );
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.scenes[0].walls.map((wall) => wall.connections)).toEqual([
    { start: [{ wallId: "wall-004", end: "end" }], end: [{ wallId: "wall-002", end: "start" }] },
    { start: [{ wallId: "wall-001", end: "end" }], end: [{ wallId: "wall-003", end: "start" }] },
    { start: [{ wallId: "wall-002", end: "end" }], end: [{ wallId: "wall-004", end: "start" }] },
    { start: [{ wallId: "wall-003", end: "end" }], end: [{ wallId: "wall-001", end: "start" }] },
  ]);
  expect(undoCommand()).toHaveAttribute("title", "Rückgängig: Wände anlegen (Strg+Z)");

  fireEvent.click(undoCommand());
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));
});

test("on the way of the user, the method chosen in the infobox field „Methode“ and each point pressed and released, „Rechteck“ and „Gedrehtes Rechteck“ send their four walls as one closed chain (#200)", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);

  fireEvent.change(await methodField(), { target: { value: "rectangle" } });
  userClick(plan, 0, 0);
  userClick(plan, 5, 4);
  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenLastCalledWith(
    [
      sentWall([0, 0], [5, 0]),
      sentWall([5, 0], [5, 4]),
      sentWall([5, 4], [0, 4]),
      sentWall([0, 4], [0, 0]),
    ],
    "closed",
  );

  fireEvent.change(await methodField(), { target: { value: "rotatedRectangle" } });
  userClick(plan, -6, -2);
  userClick(plan, -2, -2);
  userClick(plan, -2, -5);
  await waitFor(() => expect(createWalls).toHaveBeenCalledTimes(2));
  expect(createWalls).toHaveBeenLastCalledWith(
    [
      sentWall([-6, -2], [-2, -2]),
      sentWall([-2, -2], [-2, -5]),
      sentWall([-2, -5], [-6, -5]),
      sentWall([-6, -5], [-6, -2]),
    ],
    "closed",
  );
});

test("the pressed button of the palette stays readable: its font is not the colour of its background (#200)", async () => {
  await openWallTool(musterhausBackend());
  await chooseMethod("Rechteck");

  const pressed = within(palette()).getByRole("button", { name: "Rechteck" });
  expect(pressed).toHaveAttribute("aria-pressed", "true");
  const { color, background } = computedColours(pressed);
  // At least 3:1 (WCAG for large text and controls), as white on the accent colour.
  expect(contrastRatio(color, background)).toBeGreaterThanOrEqual(3);
});

// Gedrehtes Rechteck (#156): a side from two clicks, then the depth with a third.

/** The status bar, with the hint of the tool. */
function statusbar(): HTMLElement {
  return screen.getByRole("contentinfo");
}

test("„Gedrehtes Rechteck“ takes a side from two clicks and its depth from a third, on the perpendicular to the side, and makes four walls connected all round, as one Undo Step", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await chooseMethod("Gedrehtes Rechteck");

  // The side from (0, −2) to (3, 2), 5 m long, askew to the axes of the plan.
  click(plan, 0, -2);
  expect(statusbar()).toHaveTextContent("Endpunkt der Seite klicken, Escape bricht ab.");
  fireEvent.pointerMove(plan, { ...at(3, 2), pointerId: 1 });
  expect(lines(plan)).toEqual([{ kind: "line", start: { x: 0, y: -2 }, end: { x: 3, y: 2 } }]);
  click(plan, 3, 2);
  expect(statusbar()).toHaveTextContent("Tiefe klicken, Escape bricht ab.");
  expect(createWalls).not.toHaveBeenCalled();

  // The pointer 2.5 m to the left of the side and 1 m along it beyond its end: only the
  // distance from the side counts, the rectangle does not slide along it.
  fireEvent.pointerMove(plan, { ...at(1.6, 4.3), pointerId: 1 });
  expect(lines(plan)).toEqual([
    { kind: "line", start: { x: 0, y: -2 }, end: { x: 3, y: 2 } },
    { kind: "line", start: { x: 3, y: 2 }, end: { x: 1, y: 3.5 } },
    { kind: "line", start: { x: 1, y: 3.5 }, end: { x: -2, y: -0.5 } },
    { kind: "line", start: { x: -2, y: -0.5 }, end: { x: 0, y: -2 } },
  ]);
  click(plan, 1.6, 4.3);

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenCalledWith(
    [
      sentWall([0, -2], [3, 2]),
      sentWall([3, 2], [1, 3.5]),
      sentWall([1, 3.5], [-2, -0.5]),
      sentWall([-2, -0.5], [0, -2]),
    ],
    "closed",
  );
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual([
      "wall-001",
      "wall-002",
      "wall-003",
      "wall-004",
    ]),
  );
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.scenes[0].walls.map((wall) => wall.connections)).toEqual([
    { start: [{ wallId: "wall-004", end: "end" }], end: [{ wallId: "wall-002", end: "start" }] },
    { start: [{ wallId: "wall-001", end: "end" }], end: [{ wallId: "wall-003", end: "start" }] },
    { start: [{ wallId: "wall-002", end: "end" }], end: [{ wallId: "wall-004", end: "start" }] },
    { start: [{ wallId: "wall-003", end: "end" }], end: [{ wallId: "wall-001", end: "start" }] },
  ]);
  expect(undoCommand()).toHaveAttribute("title", "Rückgängig: Wände anlegen (Strg+Z)");
  // Ready for the next rectangle, with the palette again.
  expect(statusbar()).toHaveTextContent("Anfangspunkt klicken.");
  expect(palette()).toBeInTheDocument();

  fireEvent.click(undoCommand());
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));
});

test("the depth of the „Gedrehtes Rechteck“ shows at right angles to the side in the label and the status bar, and a typed length is the depth", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await chooseMethod("Gedrehtes Rechteck");
  click(plan, 0, -2);
  click(plan, 3, 2);

  // The pointer 1 m to the right of the side and 1 m along it beyond its end, 1.41 m from
  // the end of the side: the depth is 1 m, at right angles to the side (323.1°).
  fireEvent.pointerMove(plan, { ...at(4.4, 2.2), pointerId: 1 });
  expect(
    (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "label"),
  ).toEqual([{ kind: "label", point: { x: 3.8, y: 1.4 }, text: "1.00 m · 323.1°" }]);
  expect(within(statusbar()).getByLabelText("Länge und Winkel")).toHaveTextContent(
    "1.00 m · 323.1°",
  );

  // 2 typed: the rectangle 2 m deep, on the side of the pointer.
  fireEvent.keyDown(document.body, { key: "2" });
  expect(statusbar()).toHaveTextContent("Enter legt die Wände an");
  fireEvent.keyDown(await screen.findByRole("textbox", { name: "Länge" }), { key: "Enter" });

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenCalledWith(
    [
      sentWall([0, -2], [3, 2]),
      sentWall([3, 2], [4.6, 0.8]),
      sentWall([4.6, 0.8], [1.6, -3.2]),
      sentWall([1.6, -3.2], [0, -2]),
    ],
    "closed",
  );
});

test("the depth of the „Gedrehtes Rechteck“ snaps like every point: to a wall end beside the perpendicular, as deep as that end", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await methodField();
  // wall-001 from (5, 0) to (5, 3) with „Einzeln“.
  click(plan, 5, 0);
  click(plan, 5, 3);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  await chooseMethod("Gedrehtes Rechteck");

  // The side from (0, 0) to (4, 0), then 5 px below the end (5, 3): it snaps there, and the
  // rectangle is 3 m deep, its corners connected among themselves only.
  click(plan, 0, 0);
  click(plan, 4, 0);
  fireEvent.click(plan, { clientX: 650, clientY: 155 });

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenCalledWith(
    [
      sentWall([0, 0], [4, 0]),
      sentWall([4, 0], [4, 3]),
      sentWall([4, 3], [0, 3]),
      sentWall([0, 3], [0, 0]),
    ],
    "closed",
  );
});
