import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  type MockWall,
} from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import {
  expectMeasureReference,
  findToolButton,
  queryMeasureReference,
  switchMeasureReference,
  toolButton,
} from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** What the status bar and the dimension line show for the measurement from (0, 0) to (3, 4). */
const FIVE_METRES = "5.00 m · 53.1° · Δx 3.00 · Δy 4.00";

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

/** The mock with the walls `walls` on the Erdgeschoss of Musterhaus. */
function wallsBackend(walls: readonly MockWall[]): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [mockStoreyScene("storey-ground", walls)];
  return new MockBackendClient({
    recentProjects: [
      {
        folder: FOLDER,
        name: "Musterhaus",
        lastOpened: "2026-10-18T09:30:00Z",
      },
    ],
    folders: { [FOLDER]: { project } },
  });
}

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", {
    name: "Grundriss Erdgeschoss",
  });
  await findToolButton("Messen");
  return plan;
}

/** The button of the action `label` in the topbar. */
function action(label: string): Promise<HTMLElement> {
  return within(screen.getByRole("banner")).findByRole("button", {
    name: label,
  });
}

/** The point (x, y) of the project on the plan, in px. */
function at(x: number, y: number) {
  return { clientX: 400 + 50 * x, clientY: 300 - 50 * y };
}

/**
 * Draws the wall from (0, 0) to (3, 4) with the wall tool and waits until it is there and
 * Rückgängig offers to take it back.
 */
async function drawWall(plan: HTMLElement): Promise<void> {
  fireEvent.keyDown(document.body, { key: "w" });
  fireEvent.click(plan, at(0, 0));
  fireEvent.click(plan, at(3, 4));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  await waitFor(async () => expect(await action("Rückgängig")).toBeEnabled());
}

/** The dimension lines among the preview of `plan`. */
function dimensions(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "dimension");
}

/** The field of the status bar with the values of the measurement. */
function measurement(): HTMLElement {
  const field = within(screen.getByRole("contentinfo"))
    .getAllByRole("button")[0]
    ?.closest(".statusbar-measurement");
  if (!(field instanceof HTMLElement)) {
    throw new Error("no measurement in the status bar");
  }
  return field;
}

/** Spies on every method of `backend` that changes the project. */
function changes(backend: MockBackendClient) {
  return [
    vi.spyOn(backend, "createWall"),
    vi.spyOn(backend, "moveObjects"),
    vi.spyOn(backend, "moveCorner"),
    vi.spyOn(backend, "splitWall"),
    vi.spyOn(backend, "changeObjectParameters"),
    vi.spyOn(backend, "changeProjectSettings"),
    vi.spyOn(backend, "changeCadAttributes"),
    vi.spyOn(backend, "deleteObjects"),
    vi.spyOn(backend, "joinCorners"),
    vi.spyOn(backend, "changeStoreys"),
    vi.spyOn(backend, "switchReferenceSides"),
    vi.spyOn(backend, "saveToolPresets"),
    vi.spyOn(backend, "modelCommit"),
    vi.spyOn(backend, "undo"),
    vi.spyOn(backend, "redo"),
  ];
}

test("M and two clicks on wall ends measure between them: dimension line and status bar show distance, angle, Δx and Δy, the backend changes nothing, and Rückgängig still takes back the wall", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await drawWall(plan);
  const spies = changes(backend);
  const undo = spies[spies.length - 2];

  fireEvent.keyDown(document.body, { key: "m" });
  expect(await findToolButton("Messen")).toHaveAttribute("aria-pressed", "true");
  expect(await findToolButton("Messen")).toHaveAttribute("title", "Messen (M)");
  // A little beside each end: the drawing aid snaps onto it.
  fireEvent.click(plan, { clientX: 403, clientY: 302 });
  fireEvent.pointerMove(plan, { clientX: 552, clientY: 103, pointerId: 1 });
  // Between the clicks the preview shows the dimension line to the snapped point.
  await waitFor(() =>
    expect(dimensions(plan)).toEqual([
      {
        kind: "dimension",
        start: { x: 0, y: 0 },
        end: { x: 3, y: 4 },
        text: FIVE_METRES,
      },
    ]),
  );
  fireEvent.click(plan, { clientX: 552, clientY: 103 });

  await waitFor(() =>
    expect(dimensions(plan)).toEqual([
      {
        kind: "dimension",
        start: { x: 0, y: 0 },
        end: { x: 3, y: 4 },
        text: FIVE_METRES,
      },
    ]),
  );
  expect(measurement()).toHaveTextContent(FIVE_METRES);
  for (const spy of spies) {
    expect(spy).not.toHaveBeenCalled();
  }

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(undo).toHaveBeenCalledTimes(1));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));
});

test("two measurements stay; Escape drops a begun one first, then all, then switches back to „Auswahl“", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);

  fireEvent.click(await findToolButton("Messen"));
  fireEvent.click(plan, at(0, 0));
  fireEvent.click(plan, at(3, 4));
  fireEvent.click(plan, at(0, 0));
  fireEvent.click(plan, at(-2, 0));
  // A third, begun.
  fireEvent.click(plan, at(1, 1));
  fireEvent.pointerMove(plan, { ...at(1, 2), pointerId: 1 });
  await waitFor(() => expect(dimensions(plan)).toHaveLength(3));
  expect(dimensions(plan).slice(0, 2)).toEqual([
    {
      kind: "dimension",
      start: { x: 0, y: 0 },
      end: { x: 3, y: 4 },
      text: FIVE_METRES,
    },
    {
      kind: "dimension",
      start: { x: 0, y: 0 },
      end: { x: -2, y: 0 },
      text: "2.00 m · 180.0° · Δx -2.00 · Δy 0.00",
    },
  ]);

  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(dimensions(plan)).toHaveLength(2));
  expect(await findToolButton("Messen")).toHaveAttribute("aria-pressed", "true");

  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(dimensions(plan)).toEqual([]));
  expect(await findToolButton("Messen")).toHaveAttribute("aria-pressed", "true");
  expect(within(screen.getByRole("contentinfo")).queryByText(/Δx/)).toBeNull();

  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(async () =>
    expect(await findToolButton("Messen")).toHaveAttribute("aria-pressed", "false"),
  );
  expect(await findToolButton("Auswahl")).toHaveAttribute("aria-pressed", "true");
});

test("a click on a value of the measurement copies it, as a number in the length unit of the project", async () => {
  const writeText = vi.fn(() => Promise.resolve());
  Object.defineProperty(navigator, "clipboard", {
    value: { writeText },
    configurable: true,
  });
  const backend = musterhausBackend();
  const plan = await openPlan(backend);

  fireEvent.keyDown(document.body, { key: "m" });
  fireEvent.click(plan, at(0, 0));
  fireEvent.click(plan, at(3, 4));
  await waitFor(() => expect(measurement()).toHaveTextContent(FIVE_METRES));

  fireEvent.click(within(measurement()).getByRole("button", { name: "5.00 m" }));
  expect(writeText).toHaveBeenLastCalledWith("5.00");
  fireEvent.click(within(measurement()).getByRole("button", { name: "53.1°" }));
  expect(writeText).toHaveBeenLastCalledWith("53.1");
  fireEvent.click(within(measurement()).getByRole("button", { name: "Δy 4.00" }));
  expect(writeText).toHaveBeenLastCalledWith("4.00");
});

test("switching to „Wand“ removes the measurements", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);

  fireEvent.keyDown(document.body, { key: "m" });
  fireEvent.click(plan, at(0, 0));
  fireEvent.click(plan, at(3, 4));
  await waitFor(() => expect(dimensions(plan)).toHaveLength(1));

  fireEvent.click(await findToolButton("Wand"));
  await waitFor(() => expect(dimensions(plan)).toEqual([]));
  expect(within(screen.getByRole("contentinfo")).queryByText(/Δx/)).toBeNull();

  // Back to „Messen“, nothing of before is there.
  fireEvent.keyDown(document.body, { key: "m" });
  await waitFor(async () => expect(await findToolButton("Messen")).toHaveAttribute("aria-pressed", "true"));
  expect(dimensions(plan)).toEqual([]);
});

test("switching to another Storey removes the measurements, also when coming back", async () => {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys.push({ id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 });
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
  const plan = await openPlan(backend);

  fireEvent.keyDown(document.body, { key: "m" });
  fireEvent.click(plan, at(0, 0));
  fireEvent.click(plan, at(3, 4));
  await waitFor(() => expect(measurement()).toHaveTextContent(FIVE_METRES));

  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Obergeschoss" }));
  const upper = await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  await findToolButton("Messen");
  expect(dimensions(upper)).toEqual([]);
  expect(within(screen.getByRole("contentinfo")).queryByText(/Δx/)).toBeNull();

  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss" }));
  const ground = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Messen");
  expect(dimensions(ground)).toEqual([]);
  expect(within(screen.getByRole("contentinfo")).queryByText(/Δx/)).toBeNull();
});

test("a click with „Messen“ on the body of a wall, beside every snap point, shows its length, thickness, height, area and place, and changes nothing", async () => {
  const backend = wallsBackend([
    {
      entityId: "wall-001",
      start: { x: 0, y: 0 },
      end: { x: 4, y: 0 },
      measures: { thickness: 0.24, height: 2.8 },
    },
  ]);
  const plan = await openPlan(backend);
  const spies = changes(backend);
  // The plan shows the footprint from (0, −0.12) to (4, 0.12) around (2, 0).
  const scale = viewportContent(plan)?.pixelsPerMetre ?? 0;

  fireEvent.keyDown(document.body, { key: "m" });
  // On the body at (1, 0.1): farther from the reference line than the snap radius.
  fireEvent.click(plan, { clientX: 400 + scale * (1 - 2), clientY: 300 - scale * 0.1 });

  const text =
    "Länge 4.00 m · Dicke 0.24 m · Höhe 2.80 m · Fläche 11.20 m² · Anfang 0.00, 0.00 · Ende 4.00, 0.00";
  await waitFor(() =>
    expect(dimensions(plan)).toEqual([
      { kind: "dimension", start: { x: 0, y: 0 }, end: { x: 4, y: 0 }, text, reference: "BL" },
    ]),
  );
  expect(measurement()).toHaveTextContent(text);
  for (const spy of spies) {
    expect(spy).not.toHaveBeenCalled();
  }
  expect(await action("Rückgängig")).toBeDisabled();
});

test("a click with „Messen“ on the body of an arc wall shows the length along the arc", async () => {
  // A half circle bulging to +y from (0, 0) to (4, 0), radius 2 around (2, 0): 2π m long.
  const backend = wallsBackend([
    {
      entityId: "wall-001",
      start: { x: 0, y: 0 },
      end: { x: 4, y: 0 },
      measures: { thickness: 0.5, height: 2.5, arcAngle: 180 },
    },
  ]);
  const plan = await openPlan(backend);
  // The plan shows the footprint from (−0.25, 0) to (4.25, 2.25) around (2, 1.125).
  const scale = viewportContent(plan)?.pixelsPerMetre ?? 0;

  fireEvent.keyDown(document.body, { key: "m" });
  // On the body 0.2 m outside the arc, at 30° from +x around the centre.
  const x = 2 + 2.2 * Math.cos(Math.PI / 6);
  const y = 2.2 * Math.sin(Math.PI / 6);
  fireEvent.click(plan, { clientX: 400 + scale * (x - 2), clientY: 300 - scale * (y - 1.125) });

  await waitFor(() =>
    expect(dimensions(plan)).toEqual([
      {
        kind: "dimension",
        start: { x: 0, y: 0 },
        end: { x: 4, y: 0 },
        text: "Länge 6.28 m · Dicke 0.50 m · Höhe 2.50 m · Fläche 15.71 m² · Anfang 0.00, 0.00 · Ende 4.00, 0.00",
        reference: "BL",
      },
    ]),
  );
});

/** The point (x, y) of the project on `plan`, whose view shows `centre` in its middle. */
function onPlan(plan: HTMLElement, centre: { x: number; y: number }, x: number, y: number) {
  const scale = viewportContent(plan)?.pixelsPerMetre ?? 0;
  return { clientX: 400 + scale * (x - centre.x), clientY: 300 - scale * (y - centre.y) };
}

test("the reference of „Messen“ stands only while „Messen“ is on, as the field „Bezug“ of the infobox and not in the topbar, and goes Bezugslinie → Innenkante → Außenkante → Mitte and back", async () => {
  await openPlan(musterhausBackend());
  const banner = within(screen.getByRole("banner"));
  expect(queryMeasureReference()).toBeNull();
  expect(banner.queryByRole("button", { name: /^Bezug:/ })).toBeNull();
  // „Messen“ is only a tool of the toolbar.
  expect(banner.queryByRole("button", { name: "Messen" })).toBeNull();

  fireEvent.click(toolButton("Messen"));
  await expectMeasureReference("Bezugslinie");
  expect(banner.queryByRole("button", { name: /^Bezug:/ })).toBeNull();
  await switchMeasureReference("Bezugslinie");
  await switchMeasureReference("Innenkante");
  await switchMeasureReference("Außenkante");
  await switchMeasureReference("Mitte");
  await switchMeasureReference("Bezugslinie");

  // Escape switches „Messen“ back to „Auswahl“: the field goes, the reference stays.
  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(queryMeasureReference()).toBeNull());
  expect(toolButton("Auswahl")).toHaveAttribute("aria-pressed", "true");
  fireEvent.keyDown(document.body, { key: "m" });
  await expectMeasureReference("Innenkante");
  // A second click on „Messen“ switches it off again.
  fireEvent.click(toolButton("Messen"));
  await waitFor(() => expect(queryMeasureReference()).toBeNull());
});

test("clicks with „Messen“ on two parallel walls show the perpendicular distance of the chosen reference, the axes or the clear width between the inner edges, with its abbreviation", async () => {
  // Axes 4 m apart, 0.24 m thick, reference side in the middle.
  const backend = wallsBackend([
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    { entityId: "wall-002", start: { x: 0, y: 4 }, end: { x: 4, y: 4 } },
  ]);
  const plan = await openPlan(backend);
  const spies = changes(backend);
  // The plan shows the footprints from (0, −0.12) to (4, 4.12) around (2, 2).
  const centre = { x: 2, y: 2 };

  fireEvent.keyDown(document.body, { key: "m" });
  await expectMeasureReference("Bezugslinie");
  // On each body, beside every snap point.
  fireEvent.click(plan, onPlan(plan, centre, 1, 0.1));
  fireEvent.click(plan, onPlan(plan, centre, 1, 3.9));

  await waitFor(() => expect(dimensions(plan)).toHaveLength(2));
  expect(dimensions(plan)[1]).toEqual({
    kind: "dimension",
    start: { x: 2, y: 0 },
    end: { x: 2, y: 4 },
    text: "Abstand 4.00 m · Winkel 0.0°",
    reference: "BL",
  });
  expect(measurement()).toHaveTextContent("Abstand 4.00 m · Winkel 0.0°");
  const labels = [...document.querySelectorAll(".viewport-dimension-label")].map(
    (label) => label.textContent,
  );
  expect(labels).toContain("BL · Abstand 4.00 m · Winkel 0.0°");

  await switchMeasureReference("Bezugslinie");
  await expectMeasureReference("Innenkante");
  fireEvent.click(plan, onPlan(plan, centre, 1, 0.1));
  fireEvent.click(plan, onPlan(plan, centre, 1, 3.9));

  await waitFor(() => expect(dimensions(plan)).toHaveLength(4));
  expect(dimensions(plan)[3]).toEqual({
    kind: "dimension",
    start: { x: 2, y: 0.12 },
    end: { x: 2, y: 3.88 },
    text: "Abstand 3.76 m · Winkel 0.0°",
    reference: "IK",
  });
  for (const spy of spies) {
    expect(spy).not.toHaveBeenCalled();
  }
});

test("with „Messen“ a point beside the body of a wall snaps onto its long edge, with the marker „Kante“", async () => {
  const backend = wallsBackend([
    {
      entityId: "wall-001",
      start: { x: 0, y: 0 },
      end: { x: 4, y: 0 },
      measures: { thickness: 0.24, height: 2.8 },
    },
  ]);
  const plan = await openPlan(backend);
  // The plan shows the footprint from (0, −0.12) to (4, 0.12) around (2, 0).
  const centre = { x: 2, y: 0 };

  fireEvent.keyDown(document.body, { key: "m" });
  // 0.04 m outside the left long face at y = 0.12, within the snap radius.
  fireEvent.pointerMove(plan, { ...onPlan(plan, centre, 1, 0.16), pointerId: 1 });
  await waitFor(() =>
    expect(
      viewportContent(plan)?.preview.filter((shape) => shape.kind === "snapMarker"),
    ).toEqual([{ kind: "snapMarker", snap: "edge", point: { x: 1, y: 0.12 }, text: "Kante" }]),
  );

  fireEvent.click(plan, onPlan(plan, centre, 1, 0.16));
  fireEvent.click(plan, onPlan(plan, centre, 1, 1));
  await waitFor(() =>
    expect(dimensions(plan)).toEqual([
      {
        kind: "dimension",
        start: { x: 1, y: 0.12 },
        end: { x: 1, y: 1 },
        text: "0.88 m · 90.0° · Δx 0.00 · Δy 0.88",
      },
    ]),
  );
});

test("clicks with „Messen“ on two walls at 90° show the angle between them and no distance", async () => {
  const backend = wallsBackend([
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 3, y: 0 } },
    { entityId: "wall-002", start: { x: 5, y: 1 }, end: { x: 5, y: 3 } },
  ]);
  const plan = await openPlan(backend);
  // The plan shows the footprints from (0, −0.12) to (5.12, 3) around (2.56, 1.44).
  const centre = { x: 2.56, y: 1.44 };

  fireEvent.keyDown(document.body, { key: "m" });
  fireEvent.click(plan, onPlan(plan, centre, 1, 0.1));
  fireEvent.click(plan, onPlan(plan, centre, 5.1, 2.5));

  await waitFor(() => expect(dimensions(plan)).toHaveLength(2));
  // On the crossing of the two reference lines, extended.
  expect(dimensions(plan)[1]).toEqual({
    kind: "dimension",
    start: { x: 5, y: 0 },
    end: { x: 5, y: 0 },
    text: "Winkel 90.0°",
    reference: "BL",
  });
  expect(measurement()).toHaveTextContent("Winkel 90.0°");
  expect(measurement()).not.toHaveTextContent("Abstand");
});

test("with Shift, the second point of „Messen“ snaps onto the direction of the angle list from the first", async () => {
  const plan = await openPlan(musterhausBackend());
  fireEvent.keyDown(document.body, { key: "m" });
  expect(await findToolButton("Messen")).toHaveAttribute("aria-pressed", "true");

  // From (0, 0); the pointer at (4, 0.2), 2.9° above 0°: with Shift on 0°, (4, 0).
  fireEvent.click(plan, at(0, 0));
  fireEvent.pointerMove(plan, { ...at(4, 0.2), pointerId: 1, shiftKey: true });
  expect(viewportContent(plan)?.preview).toContainEqual({
    kind: "guideLine",
    point: { x: 4, y: 0 },
    direction: { x: 1, y: 0 },
    text: "0°",
  });
  fireEvent.click(plan, { ...at(4, 0.2), shiftKey: true });

  await waitFor(() =>
    expect(dimensions(plan)).toEqual([
      expect.objectContaining({ start: { x: 0, y: 0 }, end: { x: 4, y: 0 } }),
    ]),
  );
});

/** Draws wall-001 from (0, 0) to (4, 0), 0.24 m thick around its axis, at 50 px per metre. */
async function drawStraightWall(plan: HTMLElement): Promise<void> {
  fireEvent.keyDown(document.body, { key: "w" });
  fireEvent.click(plan, at(0, 0));
  fireEvent.click(plan, at(4, 0));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  expect(viewportContent(plan)?.pixelsPerMetre).toBe(50);
}

/** What „Messen“ shows for the wall of {@link drawStraightWall}. */
const STRAIGHT_WALL =
  "Länge 4.00 m · Dicke 0.24 m · Höhe 2.80 m · Fläche 11.20 m² · Anfang 0.00, 0.00 · Ende 4.00, 0.00";

test("at 50 px per metre, a click with „Messen“ into the body of a 0.24-m wall measures the wall without Alt, though its reference line lies within the snap radius (#135)", async () => {
  const plan = await openPlan(musterhausBackend());
  await drawStraightWall(plan);
  fireEvent.keyDown(document.body, { key: "m" });

  // In the body, 0.1 m (5 px) beside the reference line: within the snap radius of 10 px.
  fireEvent.click(plan, at(1.5, 0.1));

  await waitFor(() =>
    expect(dimensions(plan)).toEqual([
      {
        kind: "dimension",
        start: { x: 0, y: 0 },
        end: { x: 4, y: 0 },
        text: STRAIGHT_WALL,
        reference: "BL",
      },
    ]),
  );
  expect(measurement()).toHaveTextContent(STRAIGHT_WALL);
});

test("with „Messen“ a click into the body near a wall end still begins a measurement between two points at the end point, and a click just beside the body one on its reference line (#135)", async () => {
  const plan = await openPlan(musterhausBackend());
  await drawStraightWall(plan);
  fireEvent.keyDown(document.body, { key: "m" });

  // In the body, 5.6 px from the start (0, 0): the end point goes before the body.
  fireEvent.click(plan, at(0.1, 0.05));
  fireEvent.click(plan, at(0, 2));
  await waitFor(() =>
    expect(dimensions(plan)).toEqual([
      {
        kind: "dimension",
        start: { x: 0, y: 0 },
        end: { x: 0, y: 2 },
        text: "2.00 m · 90.0° · Δx 0.00 · Δy 2.00",
      },
    ]),
  );

  // 2 px beside the left long face at y = 0.12, which the click hits as the edge of the
  // body; outside the body the reference line, 8 px away, still snaps.
  fireEvent.click(plan, at(1.5, 0.16));
  fireEvent.click(plan, at(1.5, 1));
  await waitFor(() =>
    expect(dimensions(plan).at(-1)).toEqual({
      kind: "dimension",
      start: { x: 1.5, y: 0 },
      end: { x: 1.5, y: 1 },
      text: "1.00 m · 90.0° · Δx 0.00 · Δy 1.00",
    }),
  );
});
