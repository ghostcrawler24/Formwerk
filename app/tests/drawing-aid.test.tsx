import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** The preview of `plan` without the labels at the pointer, which `live-display.test.tsx` tests. */
function withoutLabels(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind !== "label");
}

/** The mock with the empty project Musterhaus: its plan shows the origin in the middle at 50 px per metre. */
function emptyBackend(): MockBackendClient {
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

/**
 * The mock with wall-001 from (0, 0) to (2, 0) and wall-002 from (2, 0) to (4, 0) on the
 * Erdgeschoss: its plan shows them at 160 px per metre, the point (x, y) at
 * (400 + 160·(x − 2), 300 − 160·y) px.
 */
function twoWallsBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 2, y: 0 } },
      { entityId: "wall-002", start: { x: 2, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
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

/** The middle of the view in {@link twoWallsBackend}: the middle of the two walls. */
const TWO_WALLS: Metres = { x: 2, y: 0 };

/**
 * Where `point` lies on the screen in `plan`, which shows `centre` in its middle: by default
 * the origin, as an empty plan does.
 */
function at(plan: HTMLElement, point: Metres, centre: Metres = { x: 0, y: 0 }) {
  return clientPoint(plan, point, centre);
}

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", {
    name: "Grundriss Erdgeschoss",
  });
  await wallTool();
  return plan;
}

function wallTool(): Promise<HTMLElement> {
  return findToolButton("Wand");
}

/** The snap markers among the preview of `plan`. */
function markers(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "snapMarker");
}

/** Draws wall-001 from (0, 0) to (4, 0) in the empty plan at 50 px per metre. */
async function drawFirstWall(plan: HTMLElement): Promise<void> {
  fireEvent.click(await wallTool());
  fireEvent.click(plan, at(plan, { x: 0, y: 0 }));
  fireEvent.click(plan, at(plan, { x: 4, y: 0 }));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
}

test("with the pointer within 10 px of a wall end, the plan shows the snap marker „Endpunkt“ exactly on that end, before and after the first point; beside it none", async () => {
  const plan = await openPlan(emptyBackend());
  await drawFirstWall(plan);

  // 6 px right of and 5 px above the end (4, 0).
  fireEvent.pointerMove(plan, { ...at(plan, { x: 4.12, y: 0.1 }), pointerId: 1 });
  expect(markers(plan)).toEqual([
    {
      kind: "snapMarker",
      snap: "endpoint",
      point: { x: 4, y: 0 },
      text: "Endpunkt",
    },
  ]);

  // Its hint text stands in the plan beside it.
  expect(plan).toHaveTextContent("Endpunkt");

  // 12 px right of the end: no snap, no marker.
  fireEvent.pointerMove(plan, { ...at(plan, { x: 4.24, y: 0 }), pointerId: 1 });
  expect(markers(plan)).toEqual([]);
  expect(plan).not.toHaveTextContent("Endpunkt");

  // After a first point at (4, 3), 8 px below the start (0, 0): the line and the marker end there.
  fireEvent.click(plan, at(plan, { x: 4, y: 3 }));
  fireEvent.pointerMove(plan, { ...at(plan, { x: 0, y: -0.16 }), pointerId: 1 });
  expect(withoutLabels(plan)).toEqual([
    { kind: "line", start: { x: 4, y: 3 }, end: { x: 0, y: 0 } },
    {
      kind: "snapMarker",
      snap: "endpoint",
      point: { x: 0, y: 0 },
      text: "Endpunkt",
    },
  ]);

  // Escape drops the first point; once the tool is off, there is no marker either.
  fireEvent.keyDown(document.body, { key: "Escape" });
  fireEvent.keyDown(document.body, { key: "Escape" });
  fireEvent.pointerMove(plan, { ...at(plan, { x: 4.12, y: 0.1 }), pointerId: 1 });
  expect(withoutLabels(plan)).toEqual([]);
});

test("with the pointer within 10 px of the reference line between the ends, the plan shows the snap marker „Auf Bezugslinie“ on the line", async () => {
  const plan = await openPlan(emptyBackend());
  await drawFirstWall(plan);

  // 6 px below the reference line, at x = 1, far from its middle (2, 0).
  fireEvent.pointerMove(plan, { ...at(plan, { x: 1, y: -0.12 }), pointerId: 1 });
  expect(markers(plan)).toEqual([
    {
      kind: "snapMarker",
      snap: "referenceLine",
      point: { x: 1, y: 0 },
      text: "Auf Bezugslinie",
    },
  ]);
});

test("„Ecke verschieben“ shows the snap marker like the wall tool", async () => {
  const plan = await openPlan(twoWallsBackend());
  // Selects wall-002, then clicks 1 px before its end (4, 0): „Ecke verschieben“.
  fireEvent.click(plan, at(plan, { x: 3, y: -0.031 }, TWO_WALLS));
  fireEvent.click(plan, at(plan, { x: 3.994, y: 0 }, TWO_WALLS));

  // 3 px right of and above the start (0, 0) of wall-001.
  fireEvent.pointerMove(plan, { ...at(plan, { x: 0.019, y: 0.019 }, TWO_WALLS), pointerId: 1 });
  expect(markers(plan)).toEqual([
    {
      kind: "snapMarker",
      snap: "endpoint",
      point: { x: 0, y: 0 },
      text: "Endpunkt",
    },
  ]);

  // Far from every wall: none.
  fireEvent.pointerMove(plan, { ...at(plan, { x: 1.375, y: 0.9375 }, TWO_WALLS), pointerId: 1 });
  expect(markers(plan)).toEqual([]);
});

test("„Wand teilen“ shows the snap marker like the wall tool", async () => {
  const plan = await openPlan(twoWallsBackend());
  // Selects wall-001 on its body, then clicks on its reference line at (1, 0): a new point.
  fireEvent.click(plan, at(plan, { x: 1, y: -0.031 }, TWO_WALLS));
  fireEvent.click(plan, at(plan, { x: 1, y: 0 }, TWO_WALLS));

  // 3 px right of and above the start (0, 0) of wall-001.
  fireEvent.pointerMove(plan, { ...at(plan, { x: 0.019, y: 0.019 }, TWO_WALLS), pointerId: 1 });
  expect(markers(plan)).toEqual([
    {
      kind: "snapMarker",
      snap: "endpoint",
      point: { x: 0, y: 0 },
      text: "Endpunkt",
    },
  ]);
});

/** The mock with the walls `walls` on the Erdgeschoss of Musterhaus. */
function wallsBackend(walls: Parameters<typeof mockStoreyScene>[1]): MockBackendClient {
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

test("with the pointer near the middle of a wall, the point lies exactly on the middle, marked „Mitte“, and a new wall ending there is connected to the body (T)", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  await drawFirstWall(plan);

  // From (2, 3) to 3 px right of and 4 px below the middle (2, 0) of wall-001.
  fireEvent.click(plan, at(plan, { x: 2, y: 3 }));
  fireEvent.pointerMove(plan, { ...at(plan, { x: 2.06, y: -0.08 }), pointerId: 1 });
  expect(withoutLabels(plan)).toEqual([
    { kind: "line", start: { x: 2, y: 3 }, end: { x: 2, y: 0 } },
    { kind: "snapMarker", snap: "midpoint", point: { x: 2, y: 0 }, text: "Mitte" },
  ]);
  expect(plan).toHaveTextContent("Mitte");
  fireEvent.click(plan, at(plan, { x: 2.06, y: -0.08 }));

  expect(createWall).toHaveBeenLastCalledWith(
    expect.objectContaining({
      start: [2, 3],
      end: [2, 0],
      connections: { start: [], end: [], endOnBody: ["wall-001"] },
    }),
  );
});

test("with the pointer near the middle of an arc wall, the point lies on the middle of the arc", async () => {
  // A half circle bulging to +y from (0, 0) to (4, 0), radius 2 around (2, 0): its middle is (2, 2).
  const plan = await openPlan(
    wallsBackend([
      {
        entityId: "wall-001",
        start: { x: 0, y: 0 },
        end: { x: 4, y: 0 },
        measures: { arcAngle: 180 },
      },
    ]),
  );
  // The plan shows all: the footprint from (−0.12, 0) to (4.12, 2.12) fills it around (2, 1.06).
  const middle = clientPoint(plan, { x: 2, y: 2 }, { x: 2, y: 1.06 });
  const near = { clientX: middle.clientX + 4, clientY: middle.clientY };
  // With the wall tool, 4 px beside the middle, along the arc.
  fireEvent.click(await wallTool());
  fireEvent.pointerMove(plan, { ...near, pointerId: 1 });
  expect(markers(plan)).toEqual([
    {
      kind: "snapMarker",
      snap: "midpoint",
      point: { x: expect.closeTo(2, 9), y: expect.closeTo(2, 9) },
      text: "Mitte",
    },
  ]);
});

test("with the pointer near where the extended reference lines of two walls cross, the point lies exactly there, marked „Schnittpunkt“, connected to nothing", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  fireEvent.click(await wallTool());
  // wall-001 from (0, 0) to (2, 0), wall-002 from (3, 1) to (3, 3): their lines cross at (3, 0).
  fireEvent.click(plan, at(plan, { x: 0, y: 0 }));
  fireEvent.click(plan, at(plan, { x: 2, y: 0 }));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  fireEvent.click(plan, at(plan, { x: 3, y: 1 }));
  fireEvent.click(plan, at(plan, { x: 3, y: 3 }));
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );

  // 4 px right of and 3 px above (3, 0).
  fireEvent.pointerMove(plan, { ...at(plan, { x: 3.08, y: 0.06 }), pointerId: 1 });
  expect(markers(plan)).toEqual([
    { kind: "snapMarker", snap: "intersection", point: { x: 3, y: 0 }, text: "Schnittpunkt" },
  ]);
  expect(plan).toHaveTextContent("Schnittpunkt");

  // A wall from there to (5, 2) is connected to nothing.
  fireEvent.click(plan, at(plan, { x: 3.08, y: 0.06 }));
  fireEvent.click(plan, at(plan, { x: 5, y: 2 }));
  expect(createWall).toHaveBeenLastCalledWith(
    expect.objectContaining({
      start: [3, 0],
      end: [5, 2],
      connections: { start: [], end: [] },
    }),
  );
});

test("a wall end within the radius wins over a middle that is nearer", async () => {
  // wall-001 from (0, 0) to (0.2, 0) at 50 px per metre: 10 px long, its middle 5 px from each end.
  const plan = await openPlan(emptyBackend());
  fireEvent.click(await wallTool());
  fireEvent.click(plan, at(plan, { x: 0, y: 0 }));
  fireEvent.click(plan, at(plan, { x: 0.2, y: 0 }));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));

  // 3 px from the start, 2 px from the middle.
  fireEvent.pointerMove(plan, { ...at(plan, { x: 0.06, y: 0 }), pointerId: 1 });
  expect(markers(plan)).toEqual([
    { kind: "snapMarker", snap: "endpoint", point: { x: 0, y: 0 }, text: "Endpunkt" },
  ]);
});
