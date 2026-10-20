import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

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
  return within(screen.getByRole("banner")).findByRole("button", {
    name: "Wand",
  });
}

/** The snap markers among the preview of `plan`. */
function markers(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "snapMarker");
}

/** Draws wall-001 from (0, 0) to (4, 0) in the empty plan at 50 px per metre. */
async function drawFirstWall(plan: HTMLElement): Promise<void> {
  fireEvent.click(await wallTool());
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.click(plan, { clientX: 600, clientY: 300 });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
}

test("with the pointer within 10 px of a wall end, the plan shows the snap marker „Endpunkt“ exactly on that end, before and after the first point; beside it none", async () => {
  const plan = await openPlan(emptyBackend());
  await drawFirstWall(plan);

  // 6 px right of and 5 px above the end (4, 0).
  fireEvent.pointerMove(plan, { clientX: 606, clientY: 295, pointerId: 1 });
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
  fireEvent.pointerMove(plan, { clientX: 612, clientY: 300, pointerId: 1 });
  expect(markers(plan)).toEqual([]);
  expect(plan).not.toHaveTextContent("Endpunkt");

  // After a first point at (4, 3), 8 px below the start (0, 0): the line and the marker end there.
  fireEvent.click(plan, { clientX: 600, clientY: 150 });
  fireEvent.pointerMove(plan, { clientX: 400, clientY: 308, pointerId: 1 });
  expect(viewportContent(plan)?.preview).toEqual([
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
  fireEvent.pointerMove(plan, { clientX: 606, clientY: 295, pointerId: 1 });
  expect(viewportContent(plan)?.preview).toEqual([]);
});

test("with the pointer within 10 px of the reference line between the ends, the plan shows the snap marker „Auf Bezugslinie“ on the line", async () => {
  const plan = await openPlan(emptyBackend());
  await drawFirstWall(plan);

  // 6 px below the reference line, at x = 2.
  fireEvent.pointerMove(plan, { clientX: 500, clientY: 306, pointerId: 1 });
  expect(markers(plan)).toEqual([
    {
      kind: "snapMarker",
      snap: "referenceLine",
      point: { x: 2, y: 0 },
      text: "Auf Bezugslinie",
    },
  ]);
});

test("„Ecke verschieben“ shows the snap marker like the wall tool", async () => {
  const plan = await openPlan(twoWallsBackend());
  // Selects wall-002, then clicks 1 px before its end (4, 0): „Ecke verschieben“.
  fireEvent.click(plan, { clientX: 560, clientY: 305 });
  fireEvent.click(plan, { clientX: 719, clientY: 300 });

  // 3 px right of and above the start (0, 0) of wall-001.
  fireEvent.pointerMove(plan, { clientX: 83, clientY: 297, pointerId: 1 });
  expect(markers(plan)).toEqual([
    {
      kind: "snapMarker",
      snap: "endpoint",
      point: { x: 0, y: 0 },
      text: "Endpunkt",
    },
  ]);

  // Far from every wall: none.
  fireEvent.pointerMove(plan, { clientX: 300, clientY: 150, pointerId: 1 });
  expect(markers(plan)).toEqual([]);
});

test("„Wand teilen“ shows the snap marker like the wall tool", async () => {
  const plan = await openPlan(twoWallsBackend());
  // Selects wall-001 on its body, then clicks on its reference line at (1, 0): a new point.
  fireEvent.click(plan, { clientX: 240, clientY: 305 });
  fireEvent.click(plan, { clientX: 240, clientY: 300 });

  // 3 px right of and above the start (0, 0) of wall-001.
  fireEvent.pointerMove(plan, { clientX: 83, clientY: 297, pointerId: 1 });
  expect(markers(plan)).toEqual([
    {
      kind: "snapMarker",
      snap: "endpoint",
      point: { x: 0, y: 0 },
      text: "Endpunkt",
    },
  ]);
});
