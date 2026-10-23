import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { findToolButton } from "./shellButtons";

// Konstruktionsmethoden for arcs of the wall tool (#157): „Bogen: Mitte und Radius“, „Bogen:
// drei Punkte“ and „Bogen: tangential“. Each makes one wall with its arc angle, connected
// like „Wand anlegen“.

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px. Its Storey has no walls, so the plan
  // shows the project origin in its middle at 50 px per metre: the point (x, y) lies at
  // (400 + 50·x, 300 − 50·y) px.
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

/** Opens Musterhaus and its floor plan of the Erdgeschoss, with the wall tool on. */
async function openWallTool(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(await findToolButton("Wand"));
  await waitFor(() => expect(hint()).toContain("Dicke"));
  return plan;
}

/** The point (x, y) of the plan on the screen. */
function at(x: number, y: number): { clientX: number; clientY: number } {
  return { clientX: 400 + 50 * x, clientY: 300 - 50 * y };
}

function click(plan: HTMLElement, x: number, y: number): void {
  fireEvent.click(plan, at(x, y));
}

function move(plan: HTMLElement, x: number, y: number): void {
  fireEvent.pointerMove(plan, { ...at(x, y), pointerId: 1 });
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

/** The infobox field „Methode“, once it is there. */
function methodField(): Promise<HTMLElement> {
  return within(
    within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" }),
  ).findByRole("combobox", { name: "Methode" });
}

/** Chooses the method `label` in the palette at the pointer. */
async function chooseMethod(label: string): Promise<void> {
  await methodField();
  fireEvent.click(
    within(screen.getByRole("toolbar", { name: "Methode" })).getByRole("button", { name: label }),
  );
}

/** The hint text and the other fields of the status bar. */
function hint(): string {
  return screen.getByRole("contentinfo").textContent ?? "";
}

/** The field of the status bar with the live values. */
function liveField(): HTMLElement {
  return within(screen.getByRole("contentinfo")).getByLabelText("Länge und Winkel");
}

/** The lines and arcs of the preview of `plan`. */
function lines(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "line");
}

/** The labels at the pointer among the preview of `plan`. */
function labels(plan: HTMLElement): string[] {
  return (viewportContent(plan)?.preview ?? []).flatMap((shape) =>
    shape.kind === "label" ? [shape.text] : [],
  );
}

/** The arc from `start` to `end` with the arc angle `arcAngle`, as the preview shows it. */
function arc(start: [number, number], end: [number, number], arcAngle: number) {
  return {
    kind: "line",
    start: { x: start[0], y: start[1] },
    end: { x: end[0], y: end[1] },
    arcAngle: expect.closeTo(arcAngle, 9),
  };
}

/** The straight line from `start` to `end` of the preview. */
function line(start: [number, number], end: [number, number]) {
  return { kind: "line", start: { x: start[0], y: start[1] }, end: { x: end[0], y: end[1] } };
}

/**
 * The new wall from `start` to `end` with the arc angle `arcAngle` as the wall tool sends it,
 * connected as `connections`.
 */
function sentArc(
  start: [number, number],
  end: [number, number],
  arcAngle: number,
  connections: object = { start: [], end: [] },
) {
  return {
    baseStorey: "storey-ground",
    start: [expect.closeTo(start[0], 9), expect.closeTo(start[1], 9)],
    end: [expect.closeTo(end[0], 9), expect.closeTo(end[1], 9)],
    parameters: expect.arrayContaining([
      { key: "thickness", value: 0.24 },
      { key: "arcAngle", value: expect.closeTo(arcAngle, 9) },
    ]),
    connections,
  };
}

/** The walls of the Erdgeschoss in the backend: axis, arc angle and connections. */
async function walls(backend: MockBackendClient) {
  const state = await backend.projectState();
  if (state.status !== "ok") {
    throw new Error("no open project");
  }
  return state.data.scenes[0].walls.map(({ entityId, axis, arcAngle, connections }) => ({
    entityId,
    axis,
    arcAngle,
    connections,
  }));
}

test("on the way of the user, the method chosen in the infobox field „Methode“ and each point pressed and released, each arc method sends one arc wall (#200)", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);

  // Round the centre (0, 0) from (2, 0) the short way to (0, -2), clockwise.
  fireEvent.change(await methodField(), { target: { value: "arcCentre" } });
  userClick(plan, 0, 0);
  userClick(plan, 2, 0);
  userClick(plan, 0, -3);
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall).toHaveBeenLastCalledWith(sentArc([2, 0], [0, -2], 90));

  fireEvent.change(await methodField(), { target: { value: "arcThreePoints" } });
  userClick(plan, -6, 4);
  userClick(plan, -4, 6);
  userClick(plan, -2, 4);
  await waitFor(() => expect(createWall).toHaveBeenCalledTimes(2));
  expect(createWall).toHaveBeenLastCalledWith(sentArc([-6, 4], [-2, 4], 180));

  // From the end (0, -2) of the first arc on round the same centre, along −x there.
  fireEvent.change(await methodField(), { target: { value: "arcTangential" } });
  await waitFor(async () => expect(await walls(backend)).toHaveLength(2));
  userClick(plan, 0, -2);
  userClick(plan, -2, 0);
  await waitFor(() => expect(createWall).toHaveBeenCalledTimes(3));
  expect(createWall).toHaveBeenLastCalledWith(
    sentArc([0, -2], [-2, 0], 90, { start: [{ wallId: "wall-001", end: "end" }], end: [] }),
  );
});

test("„Bogen: Mitte und Radius“: centre, start and end make one arc wall round the centre, in the direction the pointer goes, with radius and arc angle as live values", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  await chooseMethod("Bogen: Mitte und Radius");
  expect(hint()).toContain("Mittelpunkt klicken.");

  // The centre, then the radius up to the pointer.
  click(plan, 0, 0);
  expect(hint()).toContain("Anfangspunkt klicken, Escape bricht ab.");
  move(plan, 2, 0);
  expect(lines(plan)).toEqual([line([0, 0], [2, 0])]);

  // The start: the arc runs from it round the centre to the pointer's direction, at the
  // radius, counter-clockwise as the pointer goes (bulging right, a negative arc angle).
  click(plan, 2, 0);
  expect(hint()).toContain("Endpunkt klicken, Escape bricht ab.");
  move(plan, 0, 3);
  expect(lines(plan)).toEqual([
    arc([2, 0], [0, 2], -90),
    line([0, 0], [2, 0]),
    line([0, 0], [0, 2]),
  ]);
  expect(labels(plan)).toEqual(["2.00 m · -90.0°"]);
  expect(liveField()).toHaveTextContent("2.00 m · -90.0°");
  // On round beyond the half circle, the arc follows.
  move(plan, -2, 0);
  move(plan, 0, -1);
  expect(lines(plan)[0]).toEqual(arc([2, 0], [0, -2], -270));

  click(plan, 0, -1);

  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall).toHaveBeenCalledWith(sentArc([2, 0], [0, -2], -270));
  await waitFor(async () =>
    expect(await walls(backend)).toEqual([
      {
        entityId: "wall-001",
        axis: [
          [2, 0],
          [expect.closeTo(0, 9), -2],
        ],
        arcAngle: expect.closeTo(-270, 9),
        connections: { start: [], end: [] },
      },
    ]),
  );
  // Ready for the next arc, with the palette again.
  expect(screen.getByRole("toolbar", { name: "Methode" })).toBeInTheDocument();
  expect(hint()).toContain("Mittelpunkt klicken.");
});

test("with „Bogen: Mitte und Radius“ the arc goes clockwise when the pointer does", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  await chooseMethod("Bogen: Mitte und Radius");

  click(plan, 0, 0);
  click(plan, 2, 0);
  move(plan, 1, -1);
  click(plan, 0, -3);

  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall).toHaveBeenCalledWith(sentArc([2, 0], [0, -2], 90));
});

test("„Bogen: drei Punkte“: start, a point on the arc and end make the arc through all three; a point on the chord a straight wall", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  await chooseMethod("Bogen: drei Punkte");
  expect(hint()).toContain("Anfangspunkt klicken.");

  click(plan, 0, 0);
  expect(hint()).toContain("Punkt auf dem Bogen klicken, Escape bricht ab.");
  move(plan, 2, 2);
  expect(lines(plan)).toEqual([line([0, 0], [2, 2])]);
  click(plan, 2, 2);
  expect(hint()).toContain("Endpunkt klicken, Escape bricht ab.");
  move(plan, 4, 0);
  // Through (2, 2) above the chord: a half circle bulging left.
  expect(lines(plan)).toEqual([arc([0, 0], [4, 0], 180)]);
  expect(labels(plan)).toEqual(["2.00 m · 180.0°"]);
  expect(liveField()).toHaveTextContent("2.00 m · 180.0°");
  click(plan, 4, 0);

  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall).toHaveBeenCalledWith(sentArc([0, 0], [4, 0], 180));
  await waitFor(async () =>
    expect((await walls(backend)).map(({ arcAngle }) => arcAngle)).toEqual([
      expect.closeTo(180, 9),
    ]),
  );

  click(plan, 0, 4);
  click(plan, 2, 4);
  click(plan, 4, 4);

  await waitFor(() => expect(createWall).toHaveBeenCalledTimes(2));
  const [straight] = createWall.mock.lastCall ?? [];
  expect(straight).toMatchObject({ start: [0, 4], end: [4, 4] });
  expect(straight?.parameters.map(({ key }) => key)).not.toContain("arcAngle");
});

test("„Bogen: tangential“ starts at a wall end only and goes on in the direction of that wall without a kink, connected there like „Wand anlegen“", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  // wall-001 from (-4, 0) to (0, 0) with „Einzeln“.
  await chooseMethod("Einzeln");
  click(plan, -4, 0);
  click(plan, 0, 0);
  await waitFor(async () => expect(await walls(backend)).toHaveLength(1));
  // This time in the infobox field „Methode“.
  fireEvent.change(await methodField(), { target: { value: "arcTangential" } });
  await waitFor(() => expect(hint()).toContain("Anfangspunkt an einem Wandende klicken."));
  expect(
    within(screen.getByRole("toolbar", { name: "Methode" })).getByRole("button", {
      name: "Bogen: tangential",
    }),
  ).toHaveAttribute("aria-pressed", "true");

  // Away from every wall end the click sets nothing, and the hint says why.
  click(plan, 2, 2);
  expect(hint()).toContain("Tangentialer Bogen beginnt an einem Wandende.");
  expect(screen.getByRole("toolbar", { name: "Methode" })).toBeInTheDocument();
  move(plan, 2, 3);
  expect(lines(plan)).toEqual([]);

  // 5 px beside the end (0, 0): the arc goes on along +x and bends towards the pointer.
  fireEvent.click(plan, { clientX: 405, clientY: 300 });
  expect(hint()).toContain("Endpunkt klicken, Escape bricht ab.");
  move(plan, 2, 2);
  expect(lines(plan)).toEqual([arc([0, 0], [2, 2], -90)]);
  expect(labels(plan)).toEqual(["2.00 m · -90.0°"]);
  expect(liveField()).toHaveTextContent("2.00 m · -90.0°");
  click(plan, 2, 2);

  await waitFor(() => expect(createWall).toHaveBeenCalledTimes(2));
  expect(createWall).toHaveBeenLastCalledWith(
    sentArc([0, 0], [2, 2], -90, { start: [{ wallId: "wall-001", end: "end" }], end: [] }),
  );
  await waitFor(async () =>
    expect(
      (await walls(backend)).map(({ arcAngle, connections }) => [arcAngle, connections]),
    ).toEqual([
      [0, { start: [], end: [{ wallId: "wall-002", end: "start" }] }],
      [expect.closeTo(-90, 9), { start: [{ wallId: "wall-001", end: "end" }], end: [] }],
    ]),
  );

  // From the start of wall-001 it goes on away from the wall, along −x.
  fireEvent.click(plan, { clientX: 205, clientY: 300 });
  click(plan, -6, -2);

  await waitFor(() => expect(createWall).toHaveBeenCalledTimes(3));
  expect(createWall).toHaveBeenLastCalledWith(
    sentArc([-4, 0], [-6, -2], -90, { start: [{ wallId: "wall-001", end: "start" }], end: [] }),
  );
});
