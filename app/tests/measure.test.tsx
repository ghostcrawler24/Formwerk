import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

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
import { clientPoint } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** What the status bar and the dimension line show for the measurement from (0, 0) to (3, 4). */
const FIVE_METRES = "5.00 m · 53.1° · Δx 3.00 · Δy 4.00";

// The project has no walls, so the
// plan shows the project origin in its middle at 50 px per metre: the point (x, y) lies
// at (400 + 50·x, 300 − 50·y) px.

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

/**
 * Draws the wall from (0, 0) to (3, 4) with the wall tool and waits until it is there and
 * Rückgängig offers to take it back.
 */
async function drawWall(plan: HTMLElement): Promise<void> {
  fireEvent.keyDown(document.body, { key: "w" });
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.click(plan, clientPoint(plan, { x: 3, y: 4 }));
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

/** The temporary grey areas of „Messen“ among the preview of `plan`. */
function areas(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "area");
}

/** The lines among the preview of `plan`: the segments of „Messen“. */
function lines(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "line");
}

/** The field `name` of the tracker at the pointer. */
function trackerField(name: string): HTMLInputElement {
  const field = within(document.querySelector<HTMLElement>(".pointer-input")!).getByRole("textbox", {
    name,
  });
  return field as HTMLInputElement;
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

test("each click of „Messen“ begins a new segment: after two clicks the tracker and the status bar show length, angle, Δx and Δy of the segment to the pointer, the sum of all segments and the area of the polygon, which the plan shows as a grey area, without dimension lines (#163)", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const spies = changes(backend);

  fireEvent.keyDown(document.body, { key: "m" });
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.click(plan, clientPoint(plan, { x: 4, y: 0 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 4, y: 3 }), pointerId: 1 });

  const text = "3.00 m · 90.0° · Δx 0.00 · Δy 3.00 · Summe 7.00 m · Fläche 6.00 m²";
  await waitFor(() => expect(measurement()).toHaveTextContent(text));
  expect(dimensions(plan)).toEqual([]);
  expect(areas(plan)).toEqual([
    {
      kind: "area",
      points: [
        { x: 0, y: 0 },
        { x: 4, y: 0 },
        { x: 4, y: 3 },
      ],
    },
  ]);
  expect(lines(plan)).toEqual([
    { kind: "line", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    { kind: "line", start: { x: 4, y: 0 }, end: { x: 4, y: 3 } },
  ]);
  expect(trackerField("Länge")).toHaveAttribute("placeholder", "3.00");
  expect(trackerField("Winkel")).toHaveAttribute("placeholder", "90.0");
  expect(trackerField("Δx")).toHaveAttribute("placeholder", "0.00");
  expect(trackerField("Δy")).toHaveAttribute("placeholder", "3.00");
  expect(trackerField("Summe")).toHaveValue("7.00");
  expect(trackerField("Summe")).toHaveAttribute("readonly");
  expect(trackerField("Fläche")).toHaveValue("6.00");
  expect(trackerField("Fläche")).toHaveAttribute("readonly");
  for (const spy of spies) {
    expect(spy).not.toHaveBeenCalled();
  }
});

/** The IDs `plan` shows highlighted. */
function highlighted(plan: HTMLElement): readonly string[] {
  return viewportContent(plan)?.highlightedIds ?? [];
}

/** Whether the status bar shows no measurement. */
function noMeasurement(): boolean {
  return document.querySelector(".statusbar-measurement") === null;
}

test("M and two clicks on wall ends measure between them: the segment to the pointer in the status bar, then its length as the sum; the backend changes nothing, and Rückgängig still takes back the wall", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await drawWall(plan);
  const spies = changes(backend);
  const undo = spies[spies.length - 2];

  fireEvent.keyDown(document.body, { key: "m" });
  expect(await findToolButton("Messen")).toHaveAttribute("aria-pressed", "true");
  expect(await findToolButton("Messen")).toHaveAttribute("title", "Messen (M)");
  // A little beside each end: the drawing aid snaps onto it.
  fireEvent.click(plan, clientPoint(plan, { x: 0.06, y: -0.04 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 3.04, y: 3.94 }), pointerId: 1 });
  // Between the clicks the preview shows the segment to the snapped point.
  await waitFor(() =>
    expect(lines(plan)).toEqual([{ kind: "line", start: { x: 0, y: 0 }, end: { x: 3, y: 4 } }]),
  );
  expect(measurement()).toHaveTextContent(FIVE_METRES);
  fireEvent.click(plan, clientPoint(plan, { x: 3.04, y: 3.94 }));

  // The next segment begins at the second point; the sum is the first.
  await waitFor(() =>
    expect(measurement()).toHaveTextContent(
      "0.00 m · 0.0° · Δx 0.00 · Δy 0.00 · Summe 5.00 m · Fläche 0.00 m²",
    ),
  );
  expect(lines(plan)).toEqual([{ kind: "line", start: { x: 0, y: 0 }, end: { x: 3, y: 4 } }]);
  expect(dimensions(plan)).toEqual([]);
  for (const spy of spies) {
    expect(spy).not.toHaveBeenCalled();
  }

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(undo).toHaveBeenCalledTimes(1));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));
});

test("Escape ends the measurement and nothing of it stays; the next Escape switches back to „Auswahl“ (#163)", async () => {
  const plan = await openPlan(musterhausBackend());

  fireEvent.click(await findToolButton("Messen"));
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.click(plan, clientPoint(plan, { x: 4, y: 0 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 4, y: 3 }), pointerId: 1 });
  await waitFor(() => expect(areas(plan)).toHaveLength(1));
  expect(screen.getByText(/Messen: nächsten Punkt klicken/)).toBeInTheDocument();

  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(lines(plan)).toEqual([]));
  expect(areas(plan)).toEqual([]);
  expect(dimensions(plan)).toEqual([]);
  expect(noMeasurement()).toBe(true);
  expect(document.querySelector(".pointer-input")).toBeNull();
  expect(await findToolButton("Messen")).toHaveAttribute("aria-pressed", "true");
  expect(screen.getByText("Messen: Anfangspunkt klicken.")).toBeInTheDocument();

  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(async () =>
    expect(await findToolButton("Messen")).toHaveAttribute("aria-pressed", "false"),
  );
  expect(await findToolButton("Auswahl")).toHaveAttribute("aria-pressed", "true");
});

test("Backspace takes back the last point of „Messen“, one after the other, and deletes nothing selected (#163)", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await drawStraightWall(plan);
  fireEvent.keyDown(document.body, { key: "q" });
  fireEvent.click(plan, clientPoint(plan, { x: 1.5, y: 0.1 }));
  await waitFor(() => expect(highlighted(plan)).toEqual(["wall-001"]));
  const deleteObjects = vi.spyOn(backend, "deleteObjects");

  fireEvent.keyDown(document.body, { key: "m" });
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 2 }));
  fireEvent.click(plan, clientPoint(plan, { x: 4, y: 2 }));
  fireEvent.click(plan, clientPoint(plan, { x: 4, y: 5 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 0, y: 5 }), pointerId: 1 });
  await waitFor(() =>
    expect(measurement()).toHaveTextContent(
      "4.00 m · 180.0° · Δx -4.00 · Δy 0.00 · Summe 11.00 m · Fläche 12.00 m²",
    ),
  );

  fireEvent.keyDown(document.body, { key: "Backspace" });
  await waitFor(() =>
    expect(measurement()).toHaveTextContent(
      "5.00 m · 143.1° · Δx -4.00 · Δy 3.00 · Summe 9.00 m · Fläche 6.00 m²",
    ),
  );
  expect(areas(plan)).toEqual([
    {
      kind: "area",
      points: [
        { x: 0, y: 2 },
        { x: 4, y: 2 },
        { x: 0, y: 5 },
      ],
    },
  ]);

  fireEvent.keyDown(document.body, { key: "Backspace" });
  await waitFor(() =>
    expect(measurement()).toHaveTextContent(/^3\.00 m · 90\.0° · Δx 0\.00 · Δy 3\.00$/),
  );
  expect(areas(plan)).toEqual([]);
  expect(lines(plan)).toEqual([{ kind: "line", start: { x: 0, y: 2 }, end: { x: 0, y: 5 } }]);
  expect(document.querySelector(".pointer-input input[aria-label='Summe']")).toBeNull();

  fireEvent.keyDown(document.body, { key: "Backspace" });
  await waitFor(() => expect(noMeasurement()).toBe(true));
  expect(lines(plan)).toEqual([]);
  expect(deleteObjects).not.toHaveBeenCalled();
  expect(highlighted(plan)).toEqual(["wall-001"]);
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
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.click(plan, clientPoint(plan, { x: 4, y: 0 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 4, y: 3 }), pointerId: 1 });
  await waitFor(() => expect(measurement()).toHaveTextContent("Summe 7.00 m"));

  fireEvent.click(within(measurement()).getByRole("button", { name: "3.00 m" }));
  expect(writeText).toHaveBeenLastCalledWith("3.00");
  fireEvent.click(within(measurement()).getByRole("button", { name: "90.0°" }));
  expect(writeText).toHaveBeenLastCalledWith("90.0");
  fireEvent.click(within(measurement()).getByRole("button", { name: "Δy 3.00" }));
  expect(writeText).toHaveBeenLastCalledWith("3.00");
  fireEvent.click(within(measurement()).getByRole("button", { name: "Summe 7.00 m" }));
  expect(writeText).toHaveBeenLastCalledWith("7.00");
  fireEvent.click(within(measurement()).getByRole("button", { name: "Fläche 6.00 m²" }));
  expect(writeText).toHaveBeenLastCalledWith("6.00");
});

test("switching to „Wand“ ends the measurement", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);

  fireEvent.keyDown(document.body, { key: "m" });
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.click(plan, clientPoint(plan, { x: 3, y: 4 }));
  await waitFor(() => expect(lines(plan)).toHaveLength(1));

  fireEvent.click(await findToolButton("Wand"));
  await waitFor(() => expect(lines(plan)).toEqual([]));
  expect(noMeasurement()).toBe(true);

  // Back to „Messen“, nothing of before is there.
  fireEvent.keyDown(document.body, { key: "m" });
  await waitFor(async () => expect(await findToolButton("Messen")).toHaveAttribute("aria-pressed", "true"));
  expect(lines(plan)).toEqual([]);
  expect(noMeasurement()).toBe(true);
});

test("switching to another Storey ends the measurement, also when coming back", async () => {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys.push({ id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 });
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
  const plan = await openPlan(backend);

  fireEvent.keyDown(document.body, { key: "m" });
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 3, y: 4 }), pointerId: 1 });
  await waitFor(() => expect(measurement()).toHaveTextContent(FIVE_METRES));

  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Obergeschoss · main" }));
  const upper = await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  await findToolButton("Messen");
  expect(lines(upper)).toEqual([]);
  expect(noMeasurement()).toBe(true);

  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss · main" }));
  const ground = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Messen");
  expect(lines(ground)).toEqual([]);
  expect(noMeasurement()).toBe(true);
});

test("a click with „Messen“ on the body of a wall, beside every snap point, highlights it and shows its length, thickness, height, area and place in the status bar and with its reference in the tracker, without a dimension line, and changes nothing", async () => {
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

  fireEvent.keyDown(document.body, { key: "m" });
  // On the body at (1, 0.1): farther from the reference line than the snap radius.
  fireEvent.click(plan, clientPoint(plan, { x: 1, y: 0.1 }, { x: 2, y: 0 }));

  const text =
    "Länge 4.00 m · Dicke 0.24 m · Höhe 2.80 m · Fläche 11.20 m² · Anfang 0.00, 0.00 · Ende 4.00, 0.00";
  await waitFor(() => expect(measurement()).toHaveTextContent(text));
  expect(highlighted(plan)).toEqual(["wall-001"]);
  expect(dimensions(plan)).toEqual([]);
  expect(trackerField("Bezug")).toHaveValue("BL");
  expect(trackerField("Länge")).toHaveValue("4.00");
  expect(trackerField("Dicke")).toHaveValue("0.24");
  expect(trackerField("Höhe")).toHaveValue("2.80");
  expect(trackerField("Fläche")).toHaveValue("11.20");
  for (const spy of spies) {
    expect(spy).not.toHaveBeenCalled();
  }
  expect(await action("Rückgängig")).toBeDisabled();

  // Escape ends it: the wall is no longer highlighted.
  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(highlighted(plan)).toEqual([]));
  expect(noMeasurement()).toBe(true);
  expect(document.querySelector(".pointer-input")).toBeNull();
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

  fireEvent.keyDown(document.body, { key: "m" });
  // On the body 0.2 m outside the arc, at 30° from +x around the centre.
  const x = 2 + 2.2 * Math.cos(Math.PI / 6);
  const y = 2.2 * Math.sin(Math.PI / 6);
  fireEvent.click(plan, clientPoint(plan, { x, y }, { x: 2, y: 1.125 }));

  await waitFor(() =>
    expect(measurement()).toHaveTextContent(
      "Länge 6.28 m · Dicke 0.50 m · Höhe 2.50 m · Fläche 15.71 m² · Anfang 0.00, 0.00 · Ende 4.00, 0.00",
    ),
  );
  expect(dimensions(plan)).toEqual([]);
});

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

test("clicks with „Messen“ on two parallel walls highlight both and show the perpendicular distance of the chosen reference, the axes or the clear width between the inner edges, with its abbreviation in the tracker", async () => {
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
  fireEvent.click(plan, clientPoint(plan, { x: 1, y: 0.1 }, centre));
  fireEvent.click(plan, clientPoint(plan, { x: 1, y: 3.9 }, centre));

  await waitFor(() => expect(measurement()).toHaveTextContent("Abstand 4.00 m · Winkel 0.0°"));
  expect([...highlighted(plan)].sort()).toEqual(["wall-001", "wall-002"]);
  expect(trackerField("Bezug")).toHaveValue("BL");
  expect(trackerField("Abstand")).toHaveValue("4.00");
  expect(trackerField("Winkel")).toHaveValue("0.0");
  expect(dimensions(plan)).toEqual([]);

  await switchMeasureReference("Bezugslinie");
  await expectMeasureReference("Innenkante");
  fireEvent.click(plan, clientPoint(plan, { x: 1, y: 0.1 }, centre));
  fireEvent.click(plan, clientPoint(plan, { x: 1, y: 3.9 }, centre));

  await waitFor(() => expect(measurement()).toHaveTextContent("Abstand 3.76 m · Winkel 0.0°"));
  expect(trackerField("Bezug")).toHaveValue("IK");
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
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 1, y: 0.16 }, centre), pointerId: 1 });
  await waitFor(() =>
    expect(
      viewportContent(plan)?.preview.filter((shape) => shape.kind === "snapMarker"),
    ).toEqual([{ kind: "snapMarker", snap: "edge", point: { x: 1, y: 0.12 }, text: "Kante" }]),
  );

  fireEvent.click(plan, clientPoint(plan, { x: 1, y: 0.16 }, centre));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 1, y: 1 }, centre), pointerId: 1 });
  await waitFor(() =>
    expect(lines(plan)).toEqual([{ kind: "line", start: { x: 1, y: 0.12 }, end: { x: 1, y: 1 } }]),
  );
  expect(measurement()).toHaveTextContent("0.88 m · 90.0° · Δx 0.00 · Δy 0.88");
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
  fireEvent.click(plan, clientPoint(plan, { x: 1, y: 0.1 }, centre));
  fireEvent.click(plan, clientPoint(plan, { x: 5.1, y: 2.5 }, centre));

  await waitFor(() => expect(measurement()).toHaveTextContent("Winkel 90.0°"));
  expect(measurement()).not.toHaveTextContent("Abstand");
  expect(trackerField("Winkel")).toHaveValue("90.0");
  expect(document.querySelector(".pointer-input input[aria-label='Abstand']")).toBeNull();
  expect(dimensions(plan)).toEqual([]);
});

test("with Shift, the second point of „Messen“ snaps onto the direction of the angle list from the first", async () => {
  const plan = await openPlan(musterhausBackend());
  fireEvent.keyDown(document.body, { key: "m" });
  expect(await findToolButton("Messen")).toHaveAttribute("aria-pressed", "true");

  // From (0, 0); the pointer at (4, 0.2), 2.9° above 0°: with Shift on 0°, (4, 0).
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 4, y: 0.2 }), pointerId: 1, shiftKey: true });
  expect(viewportContent(plan)?.preview).toContainEqual({
    kind: "guideLine",
    point: { x: 4, y: 0 },
    direction: { x: 1, y: 0 },
    text: "0°",
  });
  await waitFor(() =>
    expect(lines(plan)).toEqual([{ kind: "line", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } }]),
  );
  fireEvent.click(plan, { ...clientPoint(plan, { x: 4, y: 0.2 }), shiftKey: true });

  await waitFor(() => expect(measurement()).toHaveTextContent("Summe 4.00 m"));
});

/** Draws wall-001 from (0, 0) to (4, 0), 0.24 m thick around its axis, at 50 px per metre. */
async function drawStraightWall(plan: HTMLElement): Promise<void> {
  fireEvent.keyDown(document.body, { key: "w" });
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.click(plan, clientPoint(plan, { x: 4, y: 0 }));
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
  fireEvent.click(plan, clientPoint(plan, { x: 1.5, y: 0.1 }));

  await waitFor(() => expect(measurement()).toHaveTextContent(STRAIGHT_WALL));
  expect(highlighted(plan)).toEqual(["wall-001"]);
  expect(lines(plan)).toEqual([]);
});

test("with „Messen“ a click into the body near a wall end still sets a point at the end point, and a click just beside the body one on its reference line (#135)", async () => {
  const plan = await openPlan(musterhausBackend());
  await drawStraightWall(plan);
  fireEvent.keyDown(document.body, { key: "m" });

  // In the body, 5.6 px from the start (0, 0): the end point goes before the body.
  fireEvent.click(plan, clientPoint(plan, { x: 0.1, y: 0.05 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 0, y: 2 }), pointerId: 1 });
  await waitFor(() =>
    expect(lines(plan)).toEqual([{ kind: "line", start: { x: 0, y: 0 }, end: { x: 0, y: 2 } }]),
  );
  expect(measurement()).toHaveTextContent("2.00 m · 90.0° · Δx 0.00 · Δy 2.00");
  expect(highlighted(plan)).toEqual([]);
  fireEvent.keyDown(document.body, { key: "Backspace" });
  await waitFor(() => expect(lines(plan)).toEqual([]));

  // 2 px beside the left long face at y = 0.12, which the click hits as the edge of the
  // body; outside the body the reference line, 8 px away, still snaps.
  fireEvent.click(plan, clientPoint(plan, { x: 1.5, y: 0.16 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 1.5, y: 1 }), pointerId: 1 });
  await waitFor(() =>
    expect(lines(plan)).toEqual([{ kind: "line", start: { x: 1.5, y: 0 }, end: { x: 1.5, y: 1 } }]),
  );
  expect(measurement()).toHaveTextContent("1.00 m · 90.0° · Δx 0.00 · Δy 1.00");
});

/** Whether the tool button `name` is pressed, as its `aria-pressed`. */
function pressed(name: "Auswahl" | "Wand" | "Messen"): string | null {
  return toolButton(name).getAttribute("aria-pressed");
}

test("with „Wand“ and its first point set, M lays „Messen“ over the wall tool; Enter ends the measurement and puts its sum into the length of the tracker of the wall, and Enter there creates the wall with that length (#164)", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const createWall = vi.spyOn(backend, "createWall");

  fireEvent.keyDown(document.body, { key: "w" });
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 1, y: 0 }), pointerId: 1 });
  await waitFor(() =>
    expect(lines(plan)).toEqual([{ kind: "line", start: { x: 0, y: 0 }, end: { x: 1, y: 0 } }]),
  );

  fireEvent.keyDown(document.body, { key: "m" });
  await waitFor(() => expect(pressed("Messen")).toBe("true"));
  // The clicks are points of the measurement, 3 m and 4 m apart, not of the wall.
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 3 }));
  fireEvent.click(plan, clientPoint(plan, { x: 3, y: 3 }));
  fireEvent.click(plan, clientPoint(plan, { x: 3, y: 7 }));
  await waitFor(() => expect(measurement()).toHaveTextContent("Summe 7.00 m"));
  expect(createWall).not.toHaveBeenCalled();

  fireEvent.keyDown(document.body, { key: "Enter" });
  await waitFor(() => expect(pressed("Wand")).toBe("true"));
  expect(pressed("Messen")).toBe("false");
  expect(noMeasurement()).toBe(true);
  expect(trackerField("Länge")).toHaveValue("7.00");
  expect(trackerField("Länge")).toHaveFocus();
  expect(createWall).not.toHaveBeenCalled();

  // From the first point towards the pointer before M.
  fireEvent.keyDown(trackerField("Länge"), { key: "Enter" });
  await waitFor(() => expect(createWall).toHaveBeenCalledTimes(1));
  expect(createWall.mock.calls[0][0]).toMatchObject({ start: [0, 0], end: [7, 0] });
});

test("Escape from „Messen“ over „Wand“ goes back to the wall tool as it was, its first point and the pointer kept and no length taken; its next click creates the wall (#164)", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const createWall = vi.spyOn(backend, "createWall");

  fireEvent.keyDown(document.body, { key: "w" });
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 2, y: 0 }), pointerId: 1 });
  await waitFor(() => expect(lines(plan)).toHaveLength(1));

  fireEvent.keyDown(document.body, { key: "m" });
  await waitFor(() => expect(pressed("Messen")).toBe("true"));
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 3 }));
  fireEvent.click(plan, clientPoint(plan, { x: 3, y: 3 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 3, y: 6 }), pointerId: 1 });
  await waitFor(() => expect(measurement()).toHaveTextContent("Summe 6.00 m"));
  expect(
    screen.getByText(
      "Messen: nächsten Punkt klicken, Backspace nimmt den letzten zurück, Enter übernimmt den Wert in die Länge von „Wand“, Escape kehrt ohne ihn zurück.",
    ),
  ).toBeInTheDocument();

  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(pressed("Wand")).toBe("true"));
  expect(pressed("Messen")).toBe("false");
  expect(noMeasurement()).toBe(true);
  expect(areas(plan)).toEqual([]);
  expect(document.querySelector(".pointer-input")).toBeNull();
  // The wall from its first point to the pointer before M, as before.
  expect(lines(plan)).toEqual([{ kind: "line", start: { x: 0, y: 0 }, end: { x: 2, y: 0 } }]);
  expect(createWall).not.toHaveBeenCalled();

  fireEvent.click(plan, clientPoint(plan, { x: 5, y: 0 }));
  await waitFor(() => expect(createWall).toHaveBeenCalledTimes(1));
  expect(createWall.mock.calls[0][0]).toMatchObject({ start: [0, 0], end: [5, 0] });
});

test("over „Wand“ without a first point, Enter only ends the measurement and goes back to the wall tool, which takes no value: its next two clicks make a wall (#164)", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const createWall = vi.spyOn(backend, "createWall");

  fireEvent.keyDown(document.body, { key: "w" });
  fireEvent.keyDown(document.body, { key: "m" });
  await waitFor(() => expect(pressed("Messen")).toBe("true"));
  expect(
    screen.getByText("Messen: Anfangspunkt klicken, Enter oder Escape kehrt zu „Wand“ zurück."),
  ).toBeInTheDocument();
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.click(plan, clientPoint(plan, { x: 3, y: 4 }));
  await waitFor(() => expect(measurement()).toHaveTextContent("Summe 5.00 m"));
  expect(
    screen.getByText(
      "Messen: nächsten Punkt klicken, Backspace nimmt den letzten zurück, Enter oder Escape kehrt zu „Wand“ zurück.",
    ),
  ).toBeInTheDocument();

  fireEvent.keyDown(document.body, { key: "Enter" });
  await waitFor(() => expect(pressed("Wand")).toBe("true"));
  expect(noMeasurement()).toBe(true);
  expect(document.querySelector(".pointer-input")).toBeNull();
  expect(lines(plan)).toEqual([]);
  expect(createWall).not.toHaveBeenCalled();

  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 1 }));
  fireEvent.click(plan, clientPoint(plan, { x: 2, y: 1 }));
  await waitFor(() => expect(createWall).toHaveBeenCalledTimes(1));
  expect(createWall.mock.calls[0][0]).toMatchObject({ start: [0, 1], end: [2, 1] });
});
