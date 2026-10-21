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

/**
 * The mock with the project Musterhaus and the walls `walls` on the Erdgeschoss; without
 * walls its plan shows the origin in the middle at 50 px per metre, the point (x, y) at
 * (400 + 50·x, 300 − 50·y) px.
 */
function backendWith(walls: Parameters<typeof mockStoreyScene>[1] = []): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  if (walls.length > 0) {
    project.scenes = [mockStoreyScene("storey-ground", walls)];
  }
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

/** Opens Musterhaus from the start screen and switches the wall tool on; returns the plan. */
async function openWallTool(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", {
    name: "Grundriss Erdgeschoss",
  });
  fireEvent.click(
    await within(screen.getByRole("banner")).findByRole("button", {
      name: "Wand",
    }),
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

/**
 * wall-001 under 30°, from (−6, −4) to (−2.536, −2): its direction is
 * (3.464, 2) / 3.999912 = (0.866019, 0.500011), its perpendicular (−0.500011, 0.866019).
 * It lies 0.0007° beyond 30° of the angle list, so 3° beyond the wall it is nearer than 30°.
 */
async function wallUnder30(plan: HTMLElement): Promise<void> {
  await drawWall(plan, [100, 500], [273.2, 400], 1);
}

test("with Shift, 3° beside a wall under 30°, the end snaps parallel to it, with the guide line along the wall and „parallel zu wall-001“", async () => {
  const backend = backendWith();
  const plan = await openWallTool(backend);
  await wallUnder30(plan);
  const createWall = vi.spyOn(backend, "createWall");

  // First point (0, 0); the pointer at 4 m under 33°: (3.35468, 2.17853). Projected onto the
  // direction of the wall, 3.99451 m, to the millimetre 3.995 m: the end (3.459746, 1.997544).
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.pointerMove(plan, {
    clientX: 567.734,
    clientY: 191.0735,
    pointerId: 1,
    shiftKey: true,
  });
  const end = {
    x: expect.closeTo(3.459746, 5),
    y: expect.closeTo(1.997544, 5),
  };
  expect(axis(plan)).toEqual({ kind: "line", start: { x: 0, y: 0 }, end });
  expect(guideLines(plan)).toEqual([
    {
      kind: "guideLine",
      point: end,
      direction: {
        x: expect.closeTo(0.866019, 5),
        y: expect.closeTo(0.500011, 5),
      },
      text: "parallel zu wall-001",
    },
  ]);
  expect(plan).toHaveTextContent("parallel zu wall-001");

  fireEvent.click(plan, { clientX: 567.734, clientY: 191.0735, shiftKey: true });
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({
    start: [0, 0],
    end: [expect.closeTo(3.459746, 5), expect.closeTo(1.997544, 5)],
  });
});

test("with Shift, 3° beside 120°, the end snaps at right angles to the wall under 30°, „rechtwinklig zu wall-001“", async () => {
  const plan = await openWallTool(backendWith());
  await wallUnder30(plan);

  // First point (0, 0); the pointer at 4 m under 123°: (−2.17853, 3.35468), projected 3.995 m.
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.pointerMove(plan, {
    clientX: 291.0735,
    clientY: 132.266,
    pointerId: 1,
    shiftKey: true,
  });
  const end = {
    x: expect.closeTo(-1.997544, 5),
    y: expect.closeTo(3.459746, 5),
  };
  expect(axis(plan)).toEqual({ kind: "line", start: { x: 0, y: 0 }, end });
  expect(guideLines(plan)).toEqual([
    {
      kind: "guideLine",
      point: end,
      direction: {
        x: expect.closeTo(-0.500011, 5),
        y: expect.closeTo(0.866019, 5),
      },
      text: "rechtwinklig zu wall-001",
    },
  ]);

  // Against the direction of the wall, 3° beside 210°, it is parallel too: at 4 m under 213°.
  fireEvent.pointerMove(plan, {
    clientX: 232.266,
    clientY: 408.9265,
    pointerId: 1,
    shiftKey: true,
  });
  expect(guideLines(plan)).toEqual([
    expect.objectContaining({
      direction: {
        x: expect.closeTo(-0.866019, 5),
        y: expect.closeTo(-0.500011, 5),
      },
      text: "parallel zu wall-001",
    }),
  ]);
});

test("without Shift, the end follows the pointer freely 3° beside a wall under 30°", async () => {
  const plan = await openWallTool(backendWith());
  await wallUnder30(plan);

  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.pointerMove(plan, {
    clientX: 567.734,
    clientY: 191.0735,
    pointerId: 1,
  });
  expect(axis(plan)).toEqual({
    kind: "line",
    start: { x: 0, y: 0 },
    end: { x: 3.355, y: 2.179 },
  });
  expect(guideLines(plan)).toEqual([]);
});

test("with Shift, of a direction of the angle list and of a wall, the nearer wins", async () => {
  const plan = await openWallTool(backendWith());
  // wall-001 under 6°, from (−6, −4) to (−2.022, −3.582): its direction (3.978, 0.418).
  await drawWall(plan, [100, 500], [298.9, 479.1], 1);

  // First point (0, 0); at 4 m under 4.5°, 1.5° beside the wall and 4.5° beside 0°: the wall.
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.pointerMove(plan, {
    clientX: 599.3835,
    clientY: 284.3075,
    pointerId: 1,
    shiftKey: true,
  });
  expect(guideLines(plan)).toEqual([expect.objectContaining({ text: "parallel zu wall-001" })]);

  // At 4 m under 1.5°, 1.5° beside 0° and 4.5° beside the wall: the axis.
  fireEvent.pointerMove(plan, {
    clientX: 599.9315,
    clientY: 294.7645,
    pointerId: 1,
    shiftKey: true,
  });
  expect(axis(plan)).toEqual({
    kind: "line",
    start: { x: 0, y: 0 },
    end: { x: 3.999, y: 0 },
  });
  expect(guideLines(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 3.999, y: 0 },
      direction: { x: 1, y: 0 },
      text: "0°",
    },
  ]);
});

test("with Shift, a wall along a direction of the angle list ties, and the angle list wins", async () => {
  const plan = await openWallTool(backendWith());
  // wall-001 from (−6, −4) to (−2, −4), along 0°.
  await drawWall(plan, [100, 500], [300, 500], 1);

  // First point (0, 0); 2.9° beside 0° and beside 90°.
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.pointerMove(plan, { clientX: 600, clientY: 290, pointerId: 1, shiftKey: true });
  expect(guideLines(plan)).toEqual([expect.objectContaining({ text: "0°" })]);
  fireEvent.pointerMove(plan, { clientX: 410, clientY: 100, pointerId: 1, shiftKey: true });
  expect(guideLines(plan)).toEqual([expect.objectContaining({ text: "90°" })]);
});

test("with Shift, an arc wall gives no direction, only the angle list does", async () => {
  // A half circle from (0, 0) to (3.464, 2), its chord under 30°.
  const plan = await openWallTool(
    backendWith([
      {
        entityId: "wall-001",
        start: { x: 0, y: 0 },
        end: { x: 3.464, y: 2 },
        measures: { arcAngle: 180 },
      },
    ]),
  );
  const scale = viewportContent(plan)?.pixelsPerMetre ?? 0;

  // The first point in the lower right corner, far from the wall; the pointer 1 m from there
  // under 213°, 3° beside the chord against its direction.
  fireEvent.click(plan, { clientX: 760, clientY: 580 });
  fireEvent.pointerMove(plan, {
    clientX: 760 + scale * Math.cos((213 * Math.PI) / 180),
    clientY: 580 - scale * Math.sin((213 * Math.PI) / 180),
    pointerId: 1,
    shiftKey: true,
  });
  expect(axis(plan)).toBeDefined();
  expect(guideLines(plan)).toEqual([expect.objectContaining({ text: "210°" })]);
  expect(plan).not.toHaveTextContent("parallel zu");
});
