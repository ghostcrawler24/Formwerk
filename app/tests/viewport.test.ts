import { fireEvent } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { mockSceneWall, mockWallMesh } from "../src/backend/MockBackendClient";
import { Viewport, viewportContent, type ViewportOptions } from "../src/viewport";

// Two walls of 4 m along x, 3 m apart: wall-001 on y = 0, wall-002 on y = 3.
const wall001 = mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 });
const wall002 = mockWallMesh("wall-002", { x: 0, y: 3 }, { x: 4, y: 3 });

const opened: { viewport: Viewport; host: HTMLElement }[] = [];

afterEach(() => {
  for (const { viewport, host } of opened.splice(0)) {
    viewport.dispose();
    host.remove();
  }
});

/**
 * A viewport of 800 × 600 px with the renderer switched off: jsdom has neither WebGL nor
 * a layout, so the test gives the element its size. Before anyone moves it, the viewport
 * shows the project origin in its middle at 50 px per metre, x to the right and y up; so
 * the point (x, y) lies at (400 + 50·x, 300 − 50·y) px.
 */
function openViewport(options: Omit<ViewportOptions, "renderer"> = {}): {
  viewport: Viewport;
  host: HTMLElement;
} {
  const host = document.createElement("div");
  Object.defineProperty(host, "clientWidth", { value: 800 });
  Object.defineProperty(host, "clientHeight", { value: 600 });
  document.body.append(host);
  const viewport = new Viewport(host, { ...options, renderer: "none" });
  opened.push({ viewport, host });
  return { viewport, host };
}

test("a scene with two walls gives one object per ID, and a new scene replaces it", () => {
  const { viewport, host } = openViewport();

  viewport.setScene({ meshes: [wall001, wall002] });
  expect(viewportContent(host)?.objectIds).toEqual(["wall-001", "wall-002"]);

  viewport.setScene({ meshes: [wall002] });
  expect(viewportContent(host)?.objectIds).toEqual(["wall-002"]);
});

test("the highlighted IDs are in its data, as far as it shows them, also after a new scene", () => {
  const { viewport, host } = openViewport();
  viewport.setScene({ meshes: [wall001, wall002] });
  expect(viewportContent(host)?.highlightedIds).toEqual([]);

  viewport.setHighlighted(new Set(["wall-002"]));
  expect(viewportContent(host)?.highlightedIds).toEqual(["wall-002"]);

  // A new scene keeps the highlight; an ID it does not show is not shown highlighted.
  viewport.setHighlighted(new Set(["wall-001", "wall-003"]));
  viewport.setScene({ meshes: [wall002, wall001] });
  expect(viewportContent(host)?.highlightedIds).toEqual(["wall-001"]);

  viewport.setHighlighted(new Set());
  expect(viewportContent(host)?.highlightedIds).toEqual([]);
});

test("the preview of a move shows the line and the outlines of components at the offset, as far as it shows them, also after a new scene", () => {
  const { viewport, host } = openViewport();
  viewport.setScene({ meshes: [wall001, wall002] });
  const line = { kind: "line", start: { x: 1, y: 0 }, end: { x: 2.5, y: -0.25 } } as const;
  const offset = { x: 1.5, y: -0.25 };

  viewport.setPreview([
    line,
    { kind: "outlines", entityIds: ["wall-002", "wall-009", "wall-001"], offset },
  ]);
  expect(viewportContent(host)?.preview).toEqual([
    line,
    { kind: "outlines", entityIds: ["wall-001", "wall-002"], offset },
  ]);

  viewport.setScene({ meshes: [wall002] });
  expect(viewportContent(host)?.preview).toEqual([
    line,
    { kind: "outlines", entityIds: ["wall-002"], offset },
  ]);

  viewport.setPreview([]);
  expect(viewportContent(host)?.preview).toEqual([]);
});

test("a closed outline in the preview, e.g. the plan of a wall with a new end, stays across a new scene", () => {
  const { viewport, host } = openViewport();
  viewport.setScene({ meshes: [wall001] });
  // An outline from y = −0.12 to y = 0.5 along wall-001.
  const outline = {
    kind: "polygon",
    points: [
      { x: 0, y: -0.12 },
      { x: 4, y: -0.12 },
      { x: 4, y: 0.5 },
      { x: 0, y: 0.5 },
    ],
  } as const;

  viewport.setPreview([outline]);
  expect(viewportContent(host)?.preview).toEqual([outline]);

  viewport.setScene({ meshes: [wall002] });
  expect(viewportContent(host)?.preview).toEqual([outline]);
});

test("a click on the screen position of a wall reports its ID, a click beside reports none", () => {
  const onPick = vi.fn();
  const onPointer = vi.fn();
  const { viewport, host } = openViewport({ onPick, onPointer });
  viewport.setScene({ meshes: [wall001, wall002] });

  // (2, 3) on wall-002, (2, 0) on wall-001, (2, 1.5) between them.
  fireEvent.click(host, { clientX: 500, clientY: 150 });
  fireEvent.click(host, { clientX: 500, clientY: 300 });
  fireEvent.click(host, { clientX: 500, clientY: 225 });

  expect(onPick.mock.calls.map(([entityId]) => entityId)).toEqual(["wall-002", "wall-001", null]);
  expect(onPointer).toHaveBeenCalledTimes(3);
  expectPointer(onPointer.mock.calls[0][0], "click", { x: 2, y: 3 });
  expectPointer(onPointer.mock.calls[2][0], "click", { x: 2, y: 1.5 });
});

/** The hotspot of the reference line of `entityId` at the point (x, y) of its axis. */
function referenceLineAt(entityId: string, x: number, y: number) {
  return {
    kind: "referenceLine",
    entityId,
    point: { x: expect.closeTo(x, 9), y: expect.closeTo(y, 9) },
  };
}

test("a click reports the hotspots under the pointer: end points of the axis within 6 px before the body; a long edge, up to 3 px outside, is the body", () => {
  const onPick = vi.fn();
  const { viewport, host } = openViewport({ onPick });
  // 1 m thick, so that the body is 50 px wide: its long edges lie on y = ±0.5, at 275 and
  // 325 px, the end points of the axis at (400, 300) and (600, 300).
  const measures = { thickness: 1 } as const;
  viewport.setScene({
    meshes: [mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 }, measures)],
    walls: [mockSceneWall("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 }, measures)],
  });
  const hotspotsAt = (clientX: number, clientY: number) => {
    fireEvent.click(host, { clientX, clientY });
    return onPick.mock.lastCall?.[2];
  };

  const body = { kind: "body", entityId: "wall-001" };
  // (2, 0.4): on the body, 20 px beside the axis.
  expect(hotspotsAt(500, 280)).toEqual([body]);
  // (3.96, −0.02): 2 px from the end point, inside the body, 1 px beside the axis.
  expect(hotspotsAt(598, 301)).toEqual([
    { kind: "endpoint", entityId: "wall-001", end: "end" },
    referenceLineAt("wall-001", 3.96, 0),
    body,
  ]);
  // (−0.1, 0): 5 px beside the start point, outside the body.
  expect(hotspotsAt(395, 300)).toEqual([{ kind: "endpoint", entityId: "wall-001", end: "start" }]);
  expect(onPick.mock.lastCall?.[0]).toBeNull();
  // 2 px inside the left long edge (looking from start to end): the body; 2 px outside it and
  // 3 px outside the right one, on the edges drawn: the body as well, also the ID of the click;
  // 4 px outside the right one: nothing.
  expect(hotspotsAt(500, 277)).toEqual([body]);
  expect(hotspotsAt(500, 273)).toEqual([body]);
  expect(onPick.mock.lastCall?.[0]).toBe("wall-001");
  expect(hotspotsAt(500, 328)).toEqual([body]);
  expect(hotspotsAt(500, 329)).toEqual([]);
  // Beyond the end of the axis, 2 px outside the long edge: nothing.
  expect(hotspotsAt(608, 273)).toEqual([]);
});

test("the reference line between the ends is a hotspot in a strip of ±3 px around the line shown, with the point on it; beside it is the body", () => {
  const onPick = vi.fn();
  const { viewport, host } = openViewport({ onPick });
  // wall-001 around its axis on y = 0, 0.24 m (12 px) thick; wall-002 with the reference side
  // `left`, so that its axis on y = 3 (at 150 px) is the left long edge and its body lies
  // below it, from 150 to 162 px.
  const left = { referenceSide: "left" } as const;
  viewport.setScene({
    meshes: [wall001, mockWallMesh("wall-002", { x: 0, y: 3 }, { x: 4, y: 3 }, left)],
    walls: [
      mockSceneWall("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 }),
      mockSceneWall("wall-002", { x: 0, y: 3 }, { x: 4, y: 3 }, left),
    ],
  });
  const hotspotsAt = (clientX: number, clientY: number) => {
    fireEvent.click(host, { clientX, clientY });
    return onPick.mock.lastCall?.[2];
  };
  const body001 = { kind: "body", entityId: "wall-001" };

  // On the line, and 2.5 px beside it: the point on the line, then the body.
  expect(hotspotsAt(500, 300)).toEqual([referenceLineAt("wall-001", 2, 0), body001]);
  expect(hotspotsAt(530, 302.5)).toEqual([referenceLineAt("wall-001", 2.6, 0), body001]);
  // 5 px beside it, still on the body: the body only.
  expect(hotspotsAt(500, 305)).toEqual([body001]);
  // Beyond the end on the line of the axis: neither the end point (7 px) nor the line.
  expect(hotspotsAt(607, 300)).toEqual([]);

  // On the left long edge of wall-002, its reference line, 2 px outside its body: the line
  // alone, no body.
  expect(hotspotsAt(450, 148)).toEqual([referenceLineAt("wall-002", 1, 3)]);
  expect(onPick.mock.lastCall?.[0]).toBeNull();
  // 5 px inside its body: the body; 2 px outside its right long edge (at 162 px) as well.
  expect(hotspotsAt(450, 155)).toEqual([{ kind: "body", entityId: "wall-002" }]);
  expect(hotspotsAt(450, 164)).toEqual([{ kind: "body", entityId: "wall-002" }]);
});

test("a wall without a display mesh, e.g. one the engine rejects, has no hotspots", () => {
  const onPick = vi.fn();
  const { viewport, host } = openViewport({ onPick });
  viewport.setScene({
    meshes: [],
    walls: [mockSceneWall("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })],
  });

  // On its start point and on its axis.
  fireEvent.click(host, { clientX: 400, clientY: 300 });
  fireEvent.click(host, { clientX: 500, clientY: 300 });

  expect(onPick.mock.calls.map(([, , hotspots]) => hotspots)).toEqual([[], []]);
});

test("at an L corner a click beside the body of one wall reports its end point together with the body of the other", () => {
  const onPick = vi.fn();
  const { viewport, host } = openViewport({ onPick });
  // wall-001 from (0, 0) to (4, 0) around its axis, wall-002 from (4, 0) up to (4, 1) with
  // the reference side `right`, so that its body lies left of its axis, from x = 3.76 to 4.
  const right = { referenceSide: "right" } as const;
  viewport.setScene({
    meshes: [
      mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 }),
      mockWallMesh("wall-002", { x: 4, y: 0 }, { x: 4, y: 1 }, right),
    ],
    walls: [
      mockSceneWall("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 }),
      mockSceneWall("wall-002", { x: 4, y: 0 }, { x: 4, y: 1 }, right),
    ],
  });
  const hotspotsAt = (clientX: number, clientY: number) => {
    fireEvent.click(host, { clientX, clientY });
    return onPick.mock.lastCall?.[2];
  };

  // (3.99, −0.02): on the body of wall-001 only, 1.1 px from the corner and 1 px beside its
  // axis.
  expect(hotspotsAt(599.5, 301)).toEqual([
    { kind: "endpoint", entityId: "wall-001", end: "end" },
    { kind: "endpoint", entityId: "wall-002", end: "start" },
    referenceLineAt("wall-001", 3.99, 0),
    { kind: "body", entityId: "wall-001" },
  ]);
  // (3.9, 0.14): on the body of wall-002 only, 1 px beside the left long edge of wall-001.
  expect(hotspotsAt(595, 293)).toEqual([{ kind: "body", entityId: "wall-002" }]);
});

test("the reference line and its end points of the highlighted walls are in its data, those of the others not", () => {
  const { viewport, host } = openViewport();
  viewport.setScene({
    meshes: [wall001, wall002],
    walls: [
      mockSceneWall("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 }),
      mockSceneWall("wall-002", { x: 0, y: 3 }, { x: 4, y: 3 }, { referenceSide: "left" }),
    ],
  });
  expect(viewportContent(host)?.referenceLines).toEqual([]);

  viewport.setHighlighted(new Set(["wall-002"]));
  expect(viewportContent(host)?.referenceLines).toEqual([
    { entityId: "wall-002", ends: [{ x: 0, y: 3 }, { x: 4, y: 3 }] },
  ]);

  // A new scene shows the axis it brings; a wall without a display mesh shows none.
  viewport.setHighlighted(new Set(["wall-001", "wall-002"]));
  viewport.setScene({
    meshes: [wall001],
    walls: [
      mockSceneWall("wall-001", { x: 0, y: -0.12 }, { x: 4, y: -0.12 }, { referenceSide: "right" }),
      mockSceneWall("wall-002", { x: 0, y: 3 }, { x: 4, y: 3 }),
    ],
  });
  expect(viewportContent(host)?.referenceLines).toEqual([
    { entityId: "wall-001", ends: [{ x: 0, y: -0.12 }, { x: 4, y: -0.12 }] },
  ]);

  viewport.setHighlighted(new Set());
  expect(viewportContent(host)?.referenceLines).toEqual([]);
});

test("a drag over two of three walls reports its corners and, when released, exactly these two IDs, and no click; a move under 4 px is a click", () => {
  const onPick = vi.fn();
  const onPointer = vi.fn();
  const onDrag = vi.fn();
  const { viewport, host } = openViewport({ onPick, onPointer, onDrag });
  // wall-003 runs diagonally from (−4, 2) to (2, 8): its bounding box reaches into the
  // rectangle below, the wall itself stays far from it.
  const wall003 = mockWallMesh("wall-003", { x: -4, y: 2 }, { x: 2, y: 8 });
  viewport.setScene({ meshes: [wall001, wall002, wall003] });

  // With Shift from (1, −1) over (2, 2) to (3, 4): across wall-001 and wall-002.
  const shift = { shiftKey: true };
  press(host, 450, 350, shift);
  moveHeld(host, 500, 200, shift);
  moveHeld(host, 550, 100, shift);
  release(host, 550, 100, shift);

  const corners = [near(1, -1), near(3, 4)];
  expect(onDrag.mock.calls.map(([drag]) => drag)).toEqual([
    { kind: "move", corners: [near(1, -1), near(2, 2)], shift: true, entityIds: [] },
    { kind: "move", corners, shift: true, entityIds: [] },
    { kind: "end", corners, shift: true, entityIds: ["wall-001", "wall-002"] },
  ]);
  expect(onPick).not.toHaveBeenCalled();
  expect(onPointer.mock.calls.map(([pointer]) => pointer.kind)).not.toContain("click");

  // From (2, 0) on wall-001 by 3 px to the right and 2 px down: a click.
  onDrag.mockClear();
  press(host, 500, 300);
  moveHeld(host, 503, 302);
  release(host, 503, 302);
  expect(onDrag).not.toHaveBeenCalled();
  expect(onPick).toHaveBeenCalledOnce();
  expect(onPick.mock.calls[0][0]).toBe("wall-001");
  expect(onPointer).toHaveBeenLastCalledWith(pointerOf("click", false));
});

test("pointer events say whether Shift was held", () => {
  const onPick = vi.fn();
  const onPointer = vi.fn();
  const { viewport, host } = openViewport({ onPick, onPointer });
  viewport.setScene({ meshes: [wall001, wall002] });

  fireEvent.pointerMove(host, { clientX: 500, clientY: 150, pointerId: 1, shiftKey: true });
  expect(onPointer).toHaveBeenLastCalledWith(pointerOf("move", true));
  fireEvent.click(host, { clientX: 500, clientY: 150, shiftKey: true });
  expect(onPointer).toHaveBeenLastCalledWith(pointerOf("click", true));
  const hotspots = [{ kind: "body", entityId: "wall-002" }];
  expect(onPick).toHaveBeenLastCalledWith("wall-002", pointerOf("click", true), hotspots);
  fireEvent.click(host, { clientX: 500, clientY: 150 });
  expect(onPick).toHaveBeenLastCalledWith("wall-002", pointerOf("click", false), hotspots);
});

test("the pointer arrives in project coordinates with the scale of the view, also after moving the view with the middle button and zooming", () => {
  const onPick = vi.fn();
  const onPointer = vi.fn();
  const { viewport, host } = openViewport({ onPick, onPointer });
  viewport.setScene({ meshes: [wall001, wall002] });
  const pointerAt = (clientX: number, clientY: number) => {
    onPointer.mockClear();
    fireEvent.pointerMove(host, { clientX, clientY, pointerId: 1 });
    expect(onPointer).toHaveBeenCalledTimes(1);
    return onPointer.mock.calls[0][0];
  };

  expectPointer(pointerAt(500, 150), "move", { x: 2, y: 3 });
  expectPointer(pointerAt(0, 600), "move", { x: -8, y: -6 });
  expect(pointerAt(0, 600).pixelsPerMetre).toBe(50);

  // The middle button drags the plan 100 px to the left and 50 px down; meanwhile the
  // pointer is not reported.
  onPointer.mockClear();
  fireEvent.pointerDown(host, { button: 1, buttons: 4, clientX: 500, clientY: 150, pointerId: 1 });
  fireEvent.pointerMove(host, { buttons: 4, clientX: 450, clientY: 175, pointerId: 1 });
  fireEvent.pointerMove(host, { buttons: 4, clientX: 400, clientY: 200, pointerId: 1 });
  fireEvent.pointerUp(host, { button: 1, clientX: 400, clientY: 200, pointerId: 1 });
  expect(onPointer).not.toHaveBeenCalled();
  expectPointer(pointerAt(500, 150), "move", { x: 4, y: 4 });
  // wall-002 went along with the plan: (2, 3) now lies at (400, 200).
  fireEvent.click(host, { clientX: 400, clientY: 200 });
  expect(onPick.mock.lastCall?.[0]).toBe("wall-002");

  // The wheel zooms about the pointer: the point under it stays, others come closer.
  fireEvent.wheel(host, { deltaY: -100, clientX: 400, clientY: 200 });
  expectPointer(pointerAt(400, 200), "move", { x: 2, y: 3 });
  const zoomedIn = pointerAt(500, 200);
  expect(zoomedIn.point.x).toBeGreaterThan(2);
  expect(zoomedIn.point.x).toBeLessThan(4);
  // 100 px further right lie 100 px / scale further along x.
  expect(zoomedIn.pixelsPerMetre).toBeGreaterThan(50);
  expect(zoomedIn.point.x).toBeCloseTo(2 + 100 / zoomedIn.pixelsPerMetre, 9);
  // Turned back as far, the scale is 50 px per metre again.
  fireEvent.wheel(host, { deltaY: 100, clientX: 400, clientY: 200 });
  expectPointer(pointerAt(500, 200), "move", { x: 4, y: 3 });
});

test("a right click reports the component and the hotspots under the pointer as onContextPick, not as onPick or onPointer, and keeps the browser's menu shut", () => {
  const onPick = vi.fn();
  const onPointer = vi.fn();
  const onContextPick = vi.fn();
  const { viewport, host } = openViewport({ onPick, onPointer, onContextPick });
  viewport.setScene({ meshes: [wall001, wall002] });

  // (2, 3) on wall-002; (2, 1.5) between the walls.
  const onWall = fireEvent.contextMenu(host, { button: 2, clientX: 500, clientY: 150 });
  const beside = fireEvent.contextMenu(host, { button: 2, clientX: 500, clientY: 225 });

  // fireEvent gives false when the default, the browser's menu, was prevented.
  expect([onWall, beside]).toEqual([false, false]);
  expect(onPick).not.toHaveBeenCalled();
  expect(onPointer).not.toHaveBeenCalled();
  expect(onContextPick.mock.calls.map(([entityId]) => entityId)).toEqual(["wall-002", null]);
  const [, pointer, hotspots] = onContextPick.mock.calls[0];
  expectPointer(pointer, "click", { x: 2, y: 3 });
  expect(hotspots).toEqual([{ kind: "body", entityId: "wall-002" }]);
  expect(onContextPick.mock.calls[1][2]).toEqual([]);
});

test("the pale underlay of the storey below is in its data apart from the scene, and a click or a drag never finds it", () => {
  const onPick = vi.fn();
  const onDrag = vi.fn();
  const { viewport, host } = openViewport({ onPick, onDrag });
  // wall-101 lies below on y = 1.5, where the scene has nothing.
  const below = mockWallMesh("wall-101", { x: 0, y: 1.5 }, { x: 4, y: 1.5 });
  viewport.setScene({
    meshes: [wall001],
    walls: [mockSceneWall("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })],
  });
  viewport.setUnderlay([below]);

  expect(viewportContent(host)?.objectIds).toEqual(["wall-001"]);
  expect(viewportContent(host)?.underlayIds).toEqual(["wall-101"]);

  // A click on (2, 1.5) and on its end point (0, 1.5) finds nothing.
  fireEvent.click(host, { clientX: 500, clientY: 225 });
  fireEvent.click(host, { clientX: 400, clientY: 225 });
  expect(onPick.mock.calls.map(([entityId, , hotspots]) => [entityId, hotspots])).toEqual([
    [null, []],
    [null, []],
  ]);

  // A drag from (1, 1) to (3, 2) over it touches nothing.
  press(host, 450, 250);
  moveHeld(host, 550, 200);
  release(host, 550, 200);
  expect(onDrag.mock.lastCall?.[0]).toMatchObject({ kind: "end", entityIds: [] });

  // A new scene keeps the underlay; a new underlay replaces it.
  viewport.setScene({ meshes: [wall002] });
  expect(viewportContent(host)?.underlayIds).toEqual(["wall-101"]);
  viewport.setUnderlay([]);
  expect(viewportContent(host)?.underlayIds).toEqual([]);
});

test("the grid behind the scene has the smallest spacing of 10ⁿ m that gives at least 8 px on the screen, and follows the zoom", () => {
  const onScale = vi.fn();
  const { host } = openViewport({ onScale });
  // At 50 px per metre 0.1 m are only 5 px: the grid has 1 m.
  expect(viewportContent(host)?.gridSpacing).toBe(1);
  expect(onScale).toHaveBeenLastCalledWith(50);

  // Ten notches closer: about 224 px per metre, 0.1 m are about 22 px, 0.01 m only 2 px.
  fireEvent.wheel(host, { deltaY: -1000, clientX: 400, clientY: 300 });
  expect(viewportContent(host)?.gridSpacing).toBe(0.1);
  expect(onScale).toHaveBeenLastCalledWith(expect.closeTo(224.08, 2));

  // Back and ten notches further away: about 11 px per metre, still 1 m.
  fireEvent.wheel(host, { deltaY: 2000, clientX: 400, clientY: 300 });
  expect(viewportContent(host)?.gridSpacing).toBe(1);
  // Another ten: about 2.5 px per metre, 10 m.
  fireEvent.wheel(host, { deltaY: 1000, clientX: 400, clientY: 300 });
  expect(viewportContent(host)?.gridSpacing).toBe(10);
  expect(onScale).toHaveBeenLastCalledWith(expect.closeTo(2.49, 2));

  // Moving the view keeps the scale: no new report.
  const reports = onScale.mock.calls.length;
  fireEvent.pointerDown(host, { button: 1, buttons: 4, clientX: 400, clientY: 300, pointerId: 1 });
  fireEvent.pointerMove(host, { buttons: 4, clientX: 300, clientY: 300, pointerId: 1 });
  fireEvent.pointerUp(host, { button: 1, clientX: 300, clientY: 300, pointerId: 1 });
  expect(onScale).toHaveBeenCalledTimes(reports);
});

test("with Space held the pointer is the hand, and a drag with the primary button moves the view: no pick, no drag, no pointer", () => {
  const onPick = vi.fn();
  const onPointer = vi.fn();
  const onDrag = vi.fn();
  const { viewport, host } = openViewport({ onPick, onPointer, onDrag });
  viewport.setScene({ meshes: [wall001, wall002] });
  const canvas = host.querySelector("canvas")!;
  expect(canvas.style.cursor).toBe("");

  fireEvent.keyDown(window, { key: " " });
  expect(canvas.style.cursor).toBe("grab");

  // From (2, 3) on wall-002, 100 px to the left and 50 px down.
  press(host, 500, 150);
  expect(canvas.style.cursor).toBe("grabbing");
  moveHeld(host, 450, 175);
  moveHeld(host, 400, 200);
  release(host, 400, 200);
  expect(canvas.style.cursor).toBe("grab");
  fireEvent.keyUp(window, { key: " " });
  expect(canvas.style.cursor).toBe("");

  expect(onPick).not.toHaveBeenCalled();
  expect(onDrag).not.toHaveBeenCalled();
  expect(onPointer).not.toHaveBeenCalled();
  // wall-002 went along with the plan: (2, 3) now lies at (400, 200).
  fireEvent.click(host, { clientX: 400, clientY: 200 });
  expect(onPick.mock.lastCall?.[0]).toBe("wall-002");
  expectPointer(onPointer.mock.lastCall?.[0], "click", { x: 2, y: 3 });
});

test("Space typed into an input field is no hand", () => {
  const { host } = openViewport();
  const input = document.createElement("input");
  document.body.append(input);

  fireEvent.keyDown(input, { key: " " });
  expect(host.querySelector("canvas")!.style.cursor).toBe("");
  input.remove();
});

test("the wheel with Ctrl, as the browser reports a pinch on the trackpad, zooms about the pointer like the wheel", () => {
  const onPointer = vi.fn();
  const { viewport, host } = openViewport({ onPointer });
  viewport.setScene({ meshes: [wall001, wall002] });
  const pointerAt = (clientX: number, clientY: number) => {
    onPointer.mockClear();
    fireEvent.pointerMove(host, { clientX, clientY, pointerId: 1 });
    return onPointer.mock.calls[0][0];
  };

  const notCancelled = fireEvent.wheel(host, {
    deltaY: -100,
    ctrlKey: true,
    clientX: 500,
    clientY: 150,
  });
  // The browser does not zoom the page.
  expect(notCancelled).toBe(false);
  expectPointer(pointerAt(500, 150), "move", { x: 2, y: 3 });
  const zoomedIn = pointerAt(600, 150);
  expect(zoomedIn.pixelsPerMetre).toBeGreaterThan(50);
  expect(zoomedIn.point.x).toBeCloseTo(2 + 100 / zoomedIn.pixelsPerMetre, 9);
});

/** The keys held during a pointer event. */
type Keys = { shiftKey?: boolean };

/** Presses the primary button at (`clientX`, `clientY`), as the browser reports it. */
function press(host: HTMLElement, clientX: number, clientY: number, keys: Keys = {}) {
  fireEvent.pointerDown(host, { button: 0, buttons: 1, clientX, clientY, pointerId: 1, ...keys });
}

/** Moves the pointer to (`clientX`, `clientY`) with the primary button down. */
function moveHeld(host: HTMLElement, clientX: number, clientY: number, keys: Keys = {}) {
  fireEvent.pointerMove(host, { buttons: 1, clientX, clientY, pointerId: 1, ...keys });
}

/**
 * Releases the primary button at (`clientX`, `clientY`): like the browser, the release and
 * then the click, also after the pointer moved.
 */
function release(host: HTMLElement, clientX: number, clientY: number, keys: Keys = {}) {
  fireEvent.pointerUp(host, { button: 0, buttons: 0, clientX, clientY, pointerId: 1, ...keys });
  fireEvent.click(host, { button: 0, clientX, clientY, ...keys });
}

/** The project point (x, y), up to rounding. */
function near(x: number, y: number) {
  return { x: expect.closeTo(x, 9), y: expect.closeTo(y, 9) };
}

/** A pointer of the kind `kind`, with Shift held or not, wherever it is. */
function pointerOf(kind: "move" | "click", shift: boolean) {
  return expect.objectContaining({ kind, shift });
}

function expectPointer(
  pointer: { kind: string; point: { x: number; y: number } },
  kind: string,
  point: { x: number; y: number },
): void {
  expect(pointer.kind).toBe(kind);
  expect(pointer.point.x).toBeCloseTo(point.x, 9);
  expect(pointer.point.y).toBeCloseTo(point.y, 9);
}
