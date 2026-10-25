import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { clientPoint } from "./planSupport";
import { findToolButton, snapButton } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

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
  const plan = await screen.findByRole("img", {
    name: "Grundriss Erdgeschoss",
  });
  fireEvent.click(
    await findToolButton("Wand"),
  );
  return plan;
}

/** Draws a wall with clicks at the points `from` and `to` (metres) and waits until it is there. */
async function drawWall(
  plan: HTMLElement,
  from: [number, number],
  to: [number, number],
  count: number,
): Promise<void> {
  fireEvent.click(plan, clientPoint(plan, { x: from[0], y: from[1] }));
  fireEvent.click(plan, clientPoint(plan, { x: to[0], y: to[1] }));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toHaveLength(count));
}

/** The guide lines among the preview of `plan`. */
function guideLines(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "guideLine");
}

/** The snap markers among the preview of `plan`. */
function markers(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "snapMarker");
}

/** The axis of the wall being drawn in the preview of `plan`. */
function axis(plan: HTMLElement): PreviewShape | undefined {
  return viewportContent(plan)?.preview.find((shape) => shape.kind === "line");
}

test("without Shift, 3° beside vertical, the end follows the pointer, without a guide line", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);

  // First point (0, 0); the pointer at (0.2, 4), 2.9° right of vertical.
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 0.2, y: 4 }), pointerId: 1 });
  expect(axis(plan)).toEqual({
    kind: "line",
    start: { x: 0, y: 0 },
    end: { x: 0.2, y: 4 },
  });
  expect(guideLines(plan)).toEqual([]);
  expect(plan).not.toHaveTextContent("90°");

  fireEvent.click(plan, clientPoint(plan, { x: 0.2, y: 4 }));
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({
    start: [0, 0],
    end: [0.2, 4],
  });
});

test("with Shift, 2° beside 30°, the end lies exactly on 30°, with the guide line and „30°“", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);

  // First point (0, 0); the pointer 4 m under 28°: (3.53179, 1.87789). Projected onto 30°,
  // 3.99756 m, to the millimetre 3.998 m: the end (3.462370, 1.999).
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.pointerMove(plan, {
    ...clientPoint(plan, { x: 3.53179, y: 1.87789 }),
    pointerId: 1,
    shiftKey: true,
  });
  const end = { x: expect.closeTo(3.46237, 5), y: expect.closeTo(1.999, 9) };
  expect(axis(plan)).toEqual({ kind: "line", start: { x: 0, y: 0 }, end });
  expect(guideLines(plan)).toEqual([
    {
      kind: "guideLine",
      point: end,
      direction: { x: expect.closeTo(0.866025, 5), y: expect.closeTo(0.5, 9) },
      text: "30°",
    },
  ]);
  expect(plan).toHaveTextContent("30°");

  fireEvent.click(plan, {
    ...clientPoint(plan, { x: 3.53179, y: 1.87789 }),
    shiftKey: true,
  });
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({
    start: [0, 0],
    end: [expect.closeTo(3.46237, 5), expect.closeTo(1.999, 9)],
  });
  // Ready for the next wall, the guide line is gone.
  expect(guideLines(plan)).toEqual([]);
  expect(plan).not.toHaveTextContent("30°");

  // Escape drops a first point, and its guide line with it: from (2, 0) to (2.2, 4).
  fireEvent.click(plan, clientPoint(plan, { x: 2, y: 0 }));
  fireEvent.pointerMove(plan, {
    ...clientPoint(plan, { x: 2.2, y: 4 }),
    pointerId: 1,
    shiftKey: true,
  });
  expect(guideLines(plan)).toHaveLength(1);
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(guideLines(plan)).toEqual([]);
});

test("with Shift, the length stays and is rounded to millimetres, also onto 0°, 180° and 270°", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);

  // First point (0, 0); the pointer at (3.0012, −0.1), 1.9° below 0°.
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.pointerMove(plan, {
    ...clientPoint(plan, { x: 3.0012, y: -0.1 }),
    pointerId: 1,
    shiftKey: true,
  });
  expect(axis(plan)).toEqual({
    kind: "line",
    start: { x: 0, y: 0 },
    end: { x: 3.001, y: 0 },
  });
  expect(guideLines(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 3.001, y: 0 },
      direction: { x: 1, y: 0 },
      text: "0°",
    },
  ]);

  // At (−2, 0.1), 2.9° beside 180°; at (0.1, −2), 2.9° beside 270°.
  fireEvent.pointerMove(plan, {
    ...clientPoint(plan, { x: -2, y: 0.1 }),
    pointerId: 1,
    shiftKey: true,
  });
  expect(axis(plan)).toEqual({
    kind: "line",
    start: { x: 0, y: 0 },
    end: { x: -2, y: 0 },
  });
  expect(guideLines(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: -2, y: 0 },
      direction: { x: -1, y: 0 },
      text: "180°",
    },
  ]);
  fireEvent.pointerMove(plan, {
    ...clientPoint(plan, { x: 0.1, y: -2 }),
    pointerId: 1,
    shiftKey: true,
  });
  expect(axis(plan)).toEqual({
    kind: "line",
    start: { x: 0, y: 0 },
    end: { x: 0, y: -2 },
  });
  expect(guideLines(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 0, y: -2 },
      direction: { x: 0, y: -1 },
      text: "270°",
    },
  ]);

  fireEvent.click(plan, { ...clientPoint(plan, { x: 0.1, y: -2 }), shiftKey: true });
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({
    start: [0, 0],
    end: [0, -2],
  });
});

test("with Shift, 8° beside vertical, the end still snaps onto 90°: there is no tolerance", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);

  // First point (0, 0); the pointer at (0.56, 4), 8.0° right of vertical, 22° beside 60°.
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.pointerMove(plan, {
    ...clientPoint(plan, { x: 0.56, y: 4 }),
    pointerId: 1,
    shiftKey: true,
  });
  expect(axis(plan)).toEqual({
    kind: "line",
    start: { x: 0, y: 0 },
    end: { x: 0, y: 4 },
  });
  expect(guideLines(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 0, y: 4 },
      direction: { x: 0, y: 1 },
      text: "90°",
    },
  ]);

  fireEvent.click(plan, { ...clientPoint(plan, { x: 0.56, y: 4 }), shiftKey: true });
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({
    start: [0, 0],
    end: [0, 4],
  });
});

test("Alt lifts the snap to points: over a wall end the end is free, without a snap marker or a connection; Shift and Alt snap the direction without a point", async () => {
  const backend = emptyBackend();
  const plan = await openWallTool(backend);
  // wall-001 from (2, 2) to (4, 2).
  await drawWall(plan, [2, 2], [4, 2], 1);
  const createWall = vi.spyOn(backend, "createWall");

  // First point (0, 0); the pointer 3 px right of and 2 px above the end (2, 2) of wall-001,
  // at (2.06, 2.04), 44.7°. With Shift alone, the end (2, 2) lies on 45°: it snaps.
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.pointerMove(plan, {
    ...clientPoint(plan, { x: 2.06, y: 2.04 }),
    pointerId: 1,
    shiftKey: true,
  });
  expect(axis(plan)).toEqual({
    kind: "line",
    start: { x: 0, y: 0 },
    end: { x: 2, y: 2 },
  });
  expect(markers(plan)).toEqual([expect.objectContaining({ snap: "endpoint" })]);
  expect(guideLines(plan)).toEqual([expect.objectContaining({ text: "45°" })]);

  // With Shift and Alt: on 45° at 2.899 m, (2.04990, 2.04990), no snap marker.
  fireEvent.pointerMove(plan, {
    ...clientPoint(plan, { x: 2.06, y: 2.04 }),
    pointerId: 1,
    shiftKey: true,
    altKey: true,
  });
  const onDirection = {
    x: expect.closeTo(2.0499, 4),
    y: expect.closeTo(2.0499, 4),
  };
  expect(axis(plan)).toEqual({
    kind: "line",
    start: { x: 0, y: 0 },
    end: onDirection,
  });
  expect(markers(plan)).toEqual([]);
  expect(guideLines(plan)).toEqual([expect.objectContaining({ text: "45°" })]);

  // With Alt alone: the pointer to the millimetre, no snap marker, no guide line.
  fireEvent.pointerMove(plan, {
    ...clientPoint(plan, { x: 2.06, y: 2.04 }),
    pointerId: 1,
    altKey: true,
  });
  expect(axis(plan)).toEqual({
    kind: "line",
    start: { x: 0, y: 0 },
    end: { x: 2.06, y: 2.04 },
  });
  expect(markers(plan)).toEqual([]);
  expect(guideLines(plan)).toEqual([]);

  fireEvent.click(plan, { ...clientPoint(plan, { x: 2.06, y: 2.04 }), altKey: true });
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({
    start: [0, 0],
    end: [2.06, 2.04],
    connections: { start: [], end: [] },
  });
});

test("with the switch „Fang“ off, the end follows the pointer freely, and Shift still snaps the direction", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  fireEvent.click(snapButton("Fang"));

  // First point (0, 0); the pointer at (0.2, 4), 2.9° right of vertical.
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 0.2, y: 4 }), pointerId: 1 });
  expect(axis(plan)).toEqual({
    kind: "line",
    start: { x: 0, y: 0 },
    end: { x: 0.2, y: 4 },
  });
  expect(guideLines(plan)).toEqual([]);

  fireEvent.pointerMove(plan, {
    ...clientPoint(plan, { x: 0.2, y: 4 }),
    pointerId: 1,
    shiftKey: true,
  });
  expect(axis(plan)).toEqual({
    kind: "line",
    start: { x: 0, y: 0 },
    end: { x: 0, y: 4 },
  });
  expect(guideLines(plan)).toEqual([expect.objectContaining({ text: "90°" })]);

  fireEvent.click(plan, clientPoint(plan, { x: 0.2, y: 4 }));
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({
    start: [0, 0],
    end: [0.2, 4],
  });
});

test("with Shift, a wall end beside the direction does not snap: the pointer is projected onto it", async () => {
  const backend = emptyBackend();
  const plan = await openWallTool(backend);
  // wall-001 from (0.3, 4) to (2, 4).
  await drawWall(plan, [0.3, 4], [2, 4], 1);
  const createWall = vi.spyOn(backend, "createWall");

  // First point (0, 0); the pointer 1 px left of and 1 px below the end (0.3, 4). Without
  // Shift it snaps there.
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 0.28, y: 3.98 }), pointerId: 1 });
  expect(axis(plan)).toEqual({
    kind: "line",
    start: { x: 0, y: 0 },
    end: { x: 0.3, y: 4 },
  });
  expect(markers(plan)).toEqual([expect.objectContaining({ snap: "endpoint" })]);

  // With Shift on 90°, 0.3 m (15 px) beside the end: (0, 3.98), no snap marker.
  fireEvent.pointerMove(plan, {
    ...clientPoint(plan, { x: 0.28, y: 3.98 }),
    pointerId: 1,
    shiftKey: true,
  });
  expect(axis(plan)).toEqual({
    kind: "line",
    start: { x: 0, y: 0 },
    end: { x: 0, y: 3.98 },
  });
  expect(markers(plan)).toEqual([]);
  expect(guideLines(plan)).toEqual([expect.objectContaining({ text: "90°" })]);

  fireEvent.click(plan, { ...clientPoint(plan, { x: 0.28, y: 3.98 }), shiftKey: true });
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({
    start: [0, 0],
    end: [0, 3.98],
    connections: { start: [], end: [] },
  });
});

test("with Shift, a wall end 5 px beside the direction, within the snap radius, does not snap: it is not on the direction", async () => {
  const backend = emptyBackend();
  const plan = await openWallTool(backend);
  // wall-001 from (0.1, 4) to (2, 4).
  await drawWall(plan, [0.1, 4], [2, 4], 1);
  const createWall = vi.spyOn(backend, "createWall");

  // First point (0, 0); with Shift on 90° the pointer at (0.1, 3.9) is projected onto
  // (0, 3.9), the end (0.1, 4) lies 0.14 m (7 px) from there, within the radius of 10 px,
  // but 0.1 m (5 px) beside the direction.
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.pointerMove(plan, {
    ...clientPoint(plan, { x: 0.1, y: 3.9 }),
    pointerId: 1,
    shiftKey: true,
  });
  expect(markers(plan)).not.toContainEqual(expect.objectContaining({ snap: "endpoint" }));
  expect(axis(plan)).toEqual({
    kind: "line",
    start: { x: 0, y: 0 },
    end: { x: 0, y: 3.9 },
  });

  fireEvent.click(plan, { ...clientPoint(plan, { x: 0.1, y: 3.9 }), shiftKey: true });
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({
    start: [0, 0],
    end: [0, 3.9],
    connections: { start: [], end: [] },
  });
});

test("with Shift, where the direction crosses a reference line within the radius, the end lies on the crossing, connected to the body of that wall", async () => {
  const backend = emptyBackend();
  const plan = await openWallTool(backend);
  // wall-001 from (−2, 3) to (4, 6), its middle at (1, 4.5), through (0, 4): slanted, so the
  // foot of the perpendicular from (0, 0) („Lot“) lies far from the crossing.
  await drawWall(plan, [-2, 3], [4, 6], 1);
  const createWall = vi.spyOn(backend, "createWall");

  // First point (0, 0); the pointer at (0.2, 3.9), 9 px below the line: on 90° the crossing
  // (0, 4) lies 0.1 m from the pointer projected, (0, 3.9).
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.pointerMove(plan, {
    ...clientPoint(plan, { x: 0.2, y: 3.9 }),
    pointerId: 1,
    shiftKey: true,
  });
  expect(axis(plan)).toEqual({
    kind: "line",
    start: { x: 0, y: 0 },
    end: { x: 0, y: 4 },
  });
  expect(markers(plan)).toEqual([
    {
      kind: "snapMarker",
      snap: "referenceLine",
      point: { x: 0, y: 4 },
      text: "Auf Bezugslinie",
    },
  ]);
  expect(guideLines(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 0, y: 4 },
      direction: { x: 0, y: 1 },
      text: "90°",
    },
  ]);

  fireEvent.click(plan, { ...clientPoint(plan, { x: 0.2, y: 3.9 }), shiftKey: true });
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({
    start: [0, 0],
    end: [0, 4],
    connections: { start: [], end: [], endOnBody: ["wall-001"] },
  });
});

test("Shift without a first point snaps no direction", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);

  // The first point with Shift at (0.2, 4) stays where it is clicked.
  fireEvent.pointerMove(plan, {
    ...clientPoint(plan, { x: 0.2, y: 4 }),
    pointerId: 1,
    shiftKey: true,
  });
  expect(guideLines(plan)).toEqual([]);
  fireEvent.click(plan, { ...clientPoint(plan, { x: 0.2, y: 4 }), shiftKey: true });
  fireEvent.click(plan, clientPoint(plan, { x: 2, y: 4 }));
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({
    start: [0.2, 4],
    end: [2, 4],
  });
});
