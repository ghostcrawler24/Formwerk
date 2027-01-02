import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MOCK_EMPTY_PLAN, MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import {
  chooseMethod,
  expectMethod,
  findMethodGroup,
  findToolButton,
  queryMethodGroup,
} from "./shellButtons";
import { clientPoint } from "./planSupport";

// Konstruktionsmethoden of the wall tool (#141): Einzeln, Polywand and Rechteck, chosen in
// the infobox field „Methode“ (#201: there is no palette at the pointer).

const FOLDER = "C:\\Projekte\\Musterhaus";

// Its Storeys have no walls, so the
// plan shows the project origin in its middle at 50 px per metre: the point (x, y) lies
// at (400 + 50·x, 300 − 50·y) px.

afterEach(() => {
  vi.restoreAllMocks();
});

/** The mock with the empty project Musterhaus: an Erdgeschoss and an Obergeschoss. */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys.push({ id: "storey-upper", name: "Obergeschoss", elevation: 2.8, height: 3 });
  project.scenes.push({
    storeyId: "storey-upper",
    parts: [],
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

/** Clicks the point (x, y) of `plan`. */
function click(plan: HTMLElement, x: number, y: number): void {
  fireEvent.click(plan, clientPoint(plan, { x, y }));
}

/**
 * Clicks the point (x, y) of `plan` as the user does: the pointer moves there, presses and
 * releases, and the browser sends the click (#200).
 */
function userClick(plan: HTMLElement, x: number, y: number): void {
  const pointer = { ...clientPoint(plan, { x, y }), pointerId: 1, button: 0 };
  fireEvent.pointerMove(plan, pointer);
  fireEvent.pointerDown(plan, { ...pointer, buttons: 1 });
  fireEvent.pointerUp(plan, pointer);
  fireEvent.click(plan, pointer);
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

test("the infobox field „Methode“ is the only place to choose the method: it offers all of them, no palette shows at the pointer, and the choice stays for the session", async () => {
  const plan = await openWallTool(musterhausBackend());
  const group = await findMethodGroup();

  expect(
    within(group)
      .getAllByRole("button")
      .map((button) => button.getAttribute("aria-label")),
  ).toEqual([
    "Einzeln",
    "Polywand",
    "Rechteck",
    "Gedrehtes Rechteck",
    "Bogen: Mitte und Radius",
    "Bogen: drei Punkte",
    "Bogen: tangential",
  ]);
  await expectMethod("Einzeln");
  expect(screen.queryByRole("toolbar", { name: "Methode" })).toBeNull();

  await chooseMethod("Rechteck");
  await expectMethod("Rechteck");

  // With the first point the field stays, and still no palette.
  click(plan, 0, 0);
  expect(screen.queryByRole("toolbar", { name: "Methode" })).toBeNull();
  await expectMethod("Rechteck");

  // „Auswahl“, then „Wand“ again, and the floor plan of another Storey: still Rechteck.
  fireEvent.keyDown(document.body, { key: "Escape" });
  fireEvent.keyDown(document.body, { key: "q" });
  expect(queryMethodGroup()).toBeNull();
  fireEvent.click(await screen.findByRole("tab", { name: "Grundriss Obergeschoss · main" }));
  fireEvent.click(await findToolButton("Wand"));
  await expectMethod("Rechteck");
});

test("„Einzeln“ draws one wall from two clicks with „Wand anlegen“, as before", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  await findMethodGroup();

  click(plan, 0, 0);
  click(plan, 4, 0);

  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall).toHaveBeenCalledWith(sentWall([0, 0], [4, 0]));
});

test("an arc angle in the Werkzeug-Voreinstellungen, e.g. picked up with the Pipette from an arc wall, bends no wall: „Einzeln“, chosen from the start, and „Rechteck“ draw straight walls (#329)", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
    toolPresets: { wall: { arcAngle: -197.6710293287206 } },
  });
  const createWall = vi.spyOn(backend, "createWall");
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await expectMethod("Einzeln");

  click(plan, 0, 0);
  click(plan, 4, 0);
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.lastCall?.[0].parameters.map(({ key }) => key)).not.toContain("arcAngle");

  await chooseMethod("Rechteck");
  click(plan, 0, 2);
  click(plan, 4, 5);
  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  for (const wall of createWalls.mock.lastCall?.[0] ?? []) {
    expect(wall.parameters.map(({ key }) => key)).not.toContain("arcAngle");
  }
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.scenes[0].walls.map(({ arcAngle }) => arcAngle)).toEqual(
    [0, 0, 0, 0, 0],
  );
});

test("the slab tool on „Kreis“ and on an arc segment leaves the wall tool on „Einzeln“, drawing a straight wall, and its segment on „Gerade“ (#329)", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  await expectMethod("Einzeln");
  const segment = async (name: string) =>
    within(await screen.findByRole("toolbar", { name: "Segment" })).getByRole("button", { name });

  // The slab tool: „Kreis“, then „Polygon“ with the next piece an arc, given up with Escape.
  fireEvent.click(await findToolButton("Decke"));
  await chooseMethod("Kreis");
  await expectMethod("Kreis");
  await chooseMethod("Polygon");
  click(plan, 0, 0);
  fireEvent.click(await segment("Bogen: drei Punkte"));
  expect(await segment("Bogen: drei Punkte")).toHaveAttribute("aria-pressed", "true");
  fireEvent.keyDown(document.body, { key: "Escape" });

  // The wall tool as it was: „Einzeln“, and two clicks make a straight wall (the presets of
  // the mock hold no arc angle).
  fireEvent.click(await findToolButton("Wand"));
  await expectMethod("Einzeln");
  click(plan, 0, 2);
  click(plan, 4, 2);
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.lastCall?.[0].parameters.map(({ key }) => key)).not.toContain("arcAngle");
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.scenes[0].walls.map(({ arcAngle }) => arcAngle)).toEqual(
    [0],
  );

  // „Polywand“ starts its next piece straight.
  await chooseMethod("Polywand");
  click(plan, 0, 4);
  expect(await segment("Gerade")).toHaveAttribute("aria-pressed", "true");

  // And the other way round: an arc of the Polywand leaves the slab tool as it was.
  fireEvent.click(await segment("Bogen: drei Punkte"));
  expect(await segment("Bogen: drei Punkte")).toHaveAttribute("aria-pressed", "true");
  fireEvent.keyDown(document.body, { key: "Escape" });
  fireEvent.click(await findToolButton("Decke"));
  await expectMethod("Polygon");
  click(plan, 0, 6);
  expect(await segment("Gerade")).toHaveAttribute("aria-pressed", "true");
});

test("„Polywand“ draws point by point and ends with Enter: the walls go as one open chain „Wände anlegen“, one Undo Step", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await chooseMethod("Polywand");

  click(plan, 0, 0);
  click(plan, 4, 0);
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 4, y: 3 }), pointerId: 1 });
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
  await waitFor(() =>
    expect(undoCommand()).toHaveAttribute("title", "Rückgängig: Wände anlegen (Strg+Z)"),
  );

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
  fireEvent.dblClick(plan, clientPoint(plan, { x: 3, y: 2 }));

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenLastCalledWith(
    [sentWall([0, 0], [3, 0]), sentWall([3, 0], [3, 2])],
    "open",
  );

  // Back on the first point, 4 px beside it: the ring is closed.
  click(plan, -5, 0);
  click(plan, -1, 0);
  click(plan, -1, 2);
  fireEvent.click(plan, clientPoint(plan, { x: -4.92, y: 0.06 }));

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
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 2, y: 2 }), pointerId: 1 });
  expect(lines(plan)).toEqual([
    { kind: "line", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    { kind: "line", start: { x: 4, y: 0 }, end: { x: 2, y: 2 } },
  ]);

  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(lines(plan)).toEqual([]);
  // The tool stays on with its method, ready for a new chain.
  await expectMethod("Polywand");
  fireEvent.keyDown(document.body, { key: "Enter" });
  expect(createWalls).not.toHaveBeenCalled();
});

test("the Polywand connects its start and its end to the wall ends they snap to, like „Wand anlegen“, and takes typed lengths", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await findMethodGroup();
  // wall-001 from (0, 0) to (0, 4) with „Einzeln“.
  click(plan, 0, 0);
  click(plan, 0, 4);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  await chooseMethod("Polywand");

  // 5 px beside the end (0, 4), then 3 m typed along +x, then the start (0, 0).
  fireEvent.click(plan, clientPoint(plan, { x: 0.1, y: 4 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 2, y: 4 }), pointerId: 1 });
  fireEvent.keyDown(document.body, { key: "3" });
  fireEvent.keyDown(await screen.findByRole("textbox", { name: "Länge" }), { key: "Enter" });
  fireEvent.click(plan, clientPoint(plan, { x: 0.08, y: -0.06 }));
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
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 5, y: 4 }), pointerId: 1 });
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
  await waitFor(() =>
    expect(undoCommand()).toHaveAttribute("title", "Rückgängig: Wände anlegen (Strg+Z)"),
  );

  fireEvent.click(undoCommand());
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));
});

test("on the way of the user, the method chosen in the infobox field „Methode“ and each point pressed and released, „Rechteck“ and „Gedrehtes Rechteck“ send their four walls as one closed chain (#200)", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);

  await chooseMethod("Rechteck");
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

  await chooseMethod("Gedrehtes Rechteck");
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

test("choosing another method in the infobox while a chain is being drawn drops the points set so far (#201)", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await chooseMethod("Polywand");

  click(plan, 0, 0);
  click(plan, 4, 0);
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 4, y: 3 }), pointerId: 1 });
  expect(lines(plan)).toHaveLength(2);

  await chooseMethod("Rechteck");
  await expectMethod("Rechteck");
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 5, y: 5 }), pointerId: 1 });
  expect(lines(plan)).toEqual([]);
  expect(statusbar()).toHaveTextContent("Anfangspunkt klicken.");
  fireEvent.keyDown(document.body, { key: "Enter" });
  expect(createWalls).not.toHaveBeenCalled();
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
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 3, y: 2 }), pointerId: 1 });
  expect(lines(plan)).toEqual([{ kind: "line", start: { x: 0, y: -2 }, end: { x: 3, y: 2 } }]);
  click(plan, 3, 2);
  expect(statusbar()).toHaveTextContent("Tiefe klicken, Escape bricht ab.");
  expect(createWalls).not.toHaveBeenCalled();

  // The pointer 2.5 m to the left of the side and 1 m along it beyond its end: only the
  // distance from the side counts, the rectangle does not slide along it.
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 1.6, y: 4.3 }), pointerId: 1 });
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
  await waitFor(() =>
    expect(undoCommand()).toHaveAttribute("title", "Rückgängig: Wände anlegen (Strg+Z)"),
  );
  // Ready for the next rectangle.
  expect(statusbar()).toHaveTextContent("Anfangspunkt klicken.");
  expect(screen.queryByRole("toolbar", { name: "Methode" })).toBeNull();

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
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 4.4, y: 2.2 }), pointerId: 1 });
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
  await findMethodGroup();
  // wall-001 from (5, 0) to (5, 3) with „Einzeln“.
  click(plan, 5, 0);
  click(plan, 5, 3);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  await chooseMethod("Gedrehtes Rechteck");

  // The side from (0, 0) to (4, 0), then 5 px below the end (5, 3): it snaps there, and the
  // rectangle is 3 m deep, its corners connected among themselves only.
  click(plan, 0, 0);
  click(plan, 4, 0);
  fireEvent.click(plan, clientPoint(plan, { x: 5, y: 2.9 }));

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
