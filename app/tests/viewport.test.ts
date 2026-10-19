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

test("the preview of an offset edge shows the outline of the wall with the edge moved", () => {
  const { viewport, host } = openViewport();
  viewport.setScene({ meshes: [wall001] });
  // wall-001 with its left long edge moved from y = 0.12 to y = 0.5.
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

test("a click reports the hotspots under the pointer: end points of the axis and long edges within 6 px before the body", () => {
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
  expect(hotspotsAt(500, 300)).toEqual([body]);
  // (3.96, −0.02): 2 px from the end point, inside the body.
  expect(hotspotsAt(598, 301)).toEqual([
    { kind: "endpoint", entityId: "wall-001", end: "end" },
    body,
  ]);
  // (−0.1, 0): 5 px beside the start point, outside the body.
  expect(hotspotsAt(395, 300)).toEqual([{ kind: "endpoint", entityId: "wall-001", end: "start" }]);
  expect(onPick.mock.lastCall?.[0]).toBeNull();
  // 2 px inside the left long edge (looking from start to end), and 4 px outside the right.
  expect(hotspotsAt(500, 277)).toEqual([{ kind: "edge", entityId: "wall-001", side: "left" }, body]);
  expect(hotspotsAt(500, 329)).toEqual([{ kind: "edge", entityId: "wall-001", side: "right" }]);
  // 8 px outside: nothing.
  expect(hotspotsAt(500, 333)).toEqual([]);
});

test("inside a thin wall a long edge reaches at most a quarter of the thickness, so a click in the middle hits only the body", () => {
  const onPick = vi.fn();
  const { viewport, host } = openViewport({ onPick });
  // 0.24 m thick, as the wall tool draws it: at 50 px per metre the body is 12 px wide, from
  // y = 0.12 to y = −0.12 (294 to 306 px); a quarter of it is 3 px.
  viewport.setScene({
    meshes: [mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })],
    walls: [mockSceneWall("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })],
  });
  const hotspotsAt = (clientX: number, clientY: number) => {
    fireEvent.click(host, { clientX, clientY });
    return onPick.mock.lastCall?.[2];
  };

  const body = { kind: "body", entityId: "wall-001" };
  const left = { kind: "edge", entityId: "wall-001", side: "left" };
  const right = { kind: "edge", entityId: "wall-001", side: "right" };
  // On the axis, 6 px from both long edges, and 4 px inside each: the body only.
  expect(hotspotsAt(500, 300)).toEqual([body]);
  expect(hotspotsAt(500, 298)).toEqual([body]);
  expect(hotspotsAt(500, 302)).toEqual([body]);
  // 1 px inside either long edge: the edge first.
  expect(hotspotsAt(500, 295)).toEqual([left, body]);
  expect(hotspotsAt(500, 305)).toEqual([right, body]);
  // Outside the body the full 6 px still count: 5 px beside the left long edge.
  expect(hotspotsAt(500, 289)).toEqual([left]);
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

test("the long edges of a wall follow its reference side", () => {
  const onPick = vi.fn();
  const { viewport, host } = openViewport({ onPick });
  // With the reference side `left` the axis is the left long edge; the body lies to its
  // right, from y = 0 to y = −1 (300 to 350 px).
  const measures = { thickness: 1, referenceSide: "left" } as const;
  viewport.setScene({
    meshes: [mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 }, measures)],
    walls: [mockSceneWall("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 }, measures)],
  });
  const hotspotsAt = (clientX: number, clientY: number) => {
    fireEvent.click(host, { clientX, clientY });
    return onPick.mock.lastCall?.[2];
  };

  const body = { kind: "body", entityId: "wall-001" };
  expect(hotspotsAt(500, 302)).toEqual([{ kind: "edge", entityId: "wall-001", side: "left" }, body]);
  expect(hotspotsAt(500, 325)).toEqual([body]);
  expect(hotspotsAt(500, 348)).toEqual([
    { kind: "edge", entityId: "wall-001", side: "right" },
    body,
  ]);
});

test("at an L corner a click beside the body of one wall reports its end point or long edge together with the body of the other", () => {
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

  // (3.99, −0.02): on the body of wall-001 only, 1.1 px from the corner.
  expect(hotspotsAt(599.5, 301)).toEqual([
    { kind: "endpoint", entityId: "wall-001", end: "end" },
    { kind: "endpoint", entityId: "wall-002", end: "start" },
    { kind: "edge", entityId: "wall-002", side: "right" },
    { kind: "body", entityId: "wall-001" },
  ]);
  // (3.9, 0.14): on the body of wall-002 only, 1 px beside the left long edge of wall-001.
  expect(hotspotsAt(595, 293)).toEqual([
    { kind: "edge", entityId: "wall-001", side: "left" },
    { kind: "body", entityId: "wall-002" },
  ]);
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
