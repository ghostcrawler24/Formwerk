import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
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

/**
 * The mock with the empty project Musterhaus: its plan shows the origin in the middle at
 * 50 px per metre, the point (x, y) at (400 + 50·x, 300 − 50·y) px.
 */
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

/** Opens Musterhaus from the start screen and switches the wall tool on; returns the plan. */
async function openWallTool(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(
    await within(screen.getByRole("banner")).findByRole("button", { name: "Wand" }),
  );
  return plan;
}

/** Draws a wall with clicks at the pixels `from` and `to` and waits until it is there. */
async function drawWall(
  plan: HTMLElement,
  from: [number, number],
  to: [number, number],
  count: number,
): Promise<void> {
  fireEvent.click(plan, { clientX: from[0], clientY: from[1] });
  fireEvent.click(plan, { clientX: to[0], clientY: to[1] });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toHaveLength(count));
}

/** The guide lines among the preview of `plan`. */
function guideLines(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "guideLine");
}

/** The axis of the wall being drawn in the preview of `plan`. */
function axis(plan: HTMLElement): PreviewShape | undefined {
  return viewportContent(plan)?.preview.find((shape) => shape.kind === "line");
}

test("3° beside vertical, the end lies exactly above the first point, with the guide line and „90°“", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);

  // First point (0, 0); the pointer at (0.2, 4), 2.9° right of vertical.
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.pointerMove(plan, { clientX: 410, clientY: 100, pointerId: 1 });
  expect(axis(plan)).toEqual({ kind: "line", start: { x: 0, y: 0 }, end: { x: 0, y: 4 } });
  expect(guideLines(plan)).toEqual([
    { kind: "guideLine", point: { x: 0, y: 4 }, direction: { x: 0, y: 1 }, text: "90°" },
  ]);
  expect(plan).toHaveTextContent("90°");

  fireEvent.click(plan, { clientX: 410, clientY: 100 });
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({ start: [0, 0], end: [0, 4] });
  // Ready for the next wall, the guide line is gone.
  expect(guideLines(plan)).toEqual([]);
  expect(plan).not.toHaveTextContent("90°");

  // Escape drops a first point, and its guide line with it: from (2, 0) to (2.2, 4).
  fireEvent.click(plan, { clientX: 500, clientY: 300 });
  fireEvent.pointerMove(plan, { clientX: 510, clientY: 100, pointerId: 1 });
  expect(guideLines(plan)).toHaveLength(1);
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(guideLines(plan)).toEqual([]);
  expect(plan).not.toHaveTextContent("90°");
});

test("the length stays and is rounded to millimetres, also onto 0°, 180° and 270°", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);

  // First point (0, 0); the pointer at (3.0012, −0.1), 1.9° below 0°.
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.pointerMove(plan, { clientX: 550.06, clientY: 305, pointerId: 1 });
  expect(axis(plan)).toEqual({ kind: "line", start: { x: 0, y: 0 }, end: { x: 3.001, y: 0 } });
  expect(guideLines(plan)).toEqual([
    { kind: "guideLine", point: { x: 3.001, y: 0 }, direction: { x: 1, y: 0 }, text: "0°" },
  ]);

  // At (−2, 0.1), 2.9° beside 180°; at (0.1, −2), 2.9° beside 270°.
  fireEvent.pointerMove(plan, { clientX: 300, clientY: 295, pointerId: 1 });
  expect(axis(plan)).toEqual({ kind: "line", start: { x: 0, y: 0 }, end: { x: -2, y: 0 } });
  expect(guideLines(plan)).toEqual([
    { kind: "guideLine", point: { x: -2, y: 0 }, direction: { x: -1, y: 0 }, text: "180°" },
  ]);
  fireEvent.pointerMove(plan, { clientX: 405, clientY: 400, pointerId: 1 });
  expect(axis(plan)).toEqual({ kind: "line", start: { x: 0, y: 0 }, end: { x: 0, y: -2 } });
  expect(guideLines(plan)).toEqual([
    { kind: "guideLine", point: { x: 0, y: -2 }, direction: { x: 0, y: -1 }, text: "270°" },
  ]);

  fireEvent.click(plan, { clientX: 405, clientY: 400 });
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({ start: [0, 0], end: [0, -2] });
});

test("8° beside vertical, the end follows the pointer freely, without a guide line", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);

  // First point (0, 0); the pointer at (0.56, 4), 8.0° right of vertical.
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.pointerMove(plan, { clientX: 428, clientY: 100, pointerId: 1 });
  expect(axis(plan)).toEqual({ kind: "line", start: { x: 0, y: 0 }, end: { x: 0.56, y: 4 } });
  expect(guideLines(plan)).toEqual([]);
  expect(plan).not.toHaveTextContent("90°");

  fireEvent.click(plan, { clientX: 428, clientY: 100 });
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({ start: [0, 0], end: [0.56, 4] });
});

test("with Alt held, the end follows the pointer freely 3° beside vertical, and a wall end within the radius still snaps", async () => {
  const backend = emptyBackend();
  const plan = await openWallTool(backend);
  // wall-001 from (2, 2) to (4, 2).
  await drawWall(plan, [500, 200], [600, 200], 1);
  const createWall = vi.spyOn(backend, "createWall");

  // First point (0, 0); with Alt the pointer at (0.2, 4), 2.9° right of vertical.
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.pointerMove(plan, { clientX: 410, clientY: 100, pointerId: 1, altKey: true });
  expect(axis(plan)).toEqual({ kind: "line", start: { x: 0, y: 0 }, end: { x: 0.2, y: 4 } });
  expect(guideLines(plan)).toEqual([]);

  // With Alt 3 px right of and 2 px above the end (2, 2) of wall-001: it snaps.
  fireEvent.pointerMove(plan, { clientX: 503, clientY: 198, pointerId: 1, altKey: true });
  expect(axis(plan)).toEqual({ kind: "line", start: { x: 0, y: 0 }, end: { x: 2, y: 2 } });

  fireEvent.click(plan, { clientX: 410, clientY: 100, altKey: true });
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({ start: [0, 0], end: [0.2, 4] });
});

test("with the switch „Fang“ off, the end follows the pointer freely 3° beside vertical", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Fang" }));

  // First point (0, 0); the pointer at (0.2, 4), 2.9° right of vertical.
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.pointerMove(plan, { clientX: 410, clientY: 100, pointerId: 1 });
  expect(axis(plan)).toEqual({ kind: "line", start: { x: 0, y: 0 }, end: { x: 0.2, y: 4 } });
  expect(guideLines(plan)).toEqual([]);

  fireEvent.click(plan, { clientX: 410, clientY: 100 });
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({ start: [0, 0], end: [0.2, 4] });
});

test("a wall end just beside vertical wins over the angle snap", async () => {
  const backend = emptyBackend();
  const plan = await openWallTool(backend);
  // wall-001 from (0.2, 4) to (2, 4).
  await drawWall(plan, [410, 100], [500, 100], 1);
  const createWall = vi.spyOn(backend, "createWall");

  // First point (0, 0); the pointer 1 px left of and 1 px below the end (0.2, 4).
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.pointerMove(plan, { clientX: 409, clientY: 101, pointerId: 1 });
  expect(axis(plan)).toEqual({ kind: "line", start: { x: 0, y: 0 }, end: { x: 0.2, y: 4 } });
  expect(guideLines(plan)).toEqual([]);
  expect(viewportContent(plan)?.preview).toContainEqual(
    expect.objectContaining({ kind: "snapMarker", snap: "endpoint", point: { x: 0.2, y: 4 } }),
  );

  fireEvent.click(plan, { clientX: 409, clientY: 101 });
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({
    start: [0, 0],
    end: [0.2, 4],
    connections: { start: [], end: [{ wallId: "wall-001", end: "start" }] },
  });
});
