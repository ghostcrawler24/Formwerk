import { fireEvent } from "@testing-library/react";
import {
  Group,
  Line,
  Material,
  Mesh,
  OrthographicCamera,
  Points,
  type Camera,
  type Object3D,
  type Scene,
} from "three";
import {
  WebGLRenderList,
  type RenderItem,
} from "three/src/renderers/webgl/WebGLRenderLists.js";
import { afterEach, expect, onTestFinished, test, vi } from "vitest";

import {
  mockSceneWall,
  mockStoreyScene,
  mockWallMesh,
  type MockWall,
} from "../src/backend/MockBackendClient";
import {
  ModelViewport,
  Viewport,
  viewportContent,
  type ViewportOptions,
  type ViewportScene,
} from "../src/viewport";
import type { ViewportCompareColours } from "../src/viewport/Comparison";
import type { ViewportMarks, ViewportModelMarks } from "../src/viewport/Marks";
import { viewportScene } from "../src/viewport/Viewport";
import { showingMocks } from "./meshSupport";
import { drawnFaces } from "./planAreas";
import { drawnPieces } from "./planLines";
import { clientPoint } from "./planSupport";

// Two walls of 4 m along x, 3 m apart: wall-001 on y = 0, wall-002 on y = 3.
const wall001: MockWall = { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } };
const wall002: MockWall = { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } };

/** The outlines of `walls` alone, without the walls whose ends and lines a click would hit. */
const outlinesOf = (...walls: MockWall[]): ViewportScene => ({
  outlines: mockStoreyScene("storey-ground", walls).outlines,
});

const opened: { viewport: Viewport; host: HTMLElement }[] = [];

afterEach(() => {
  for (const { viewport, host } of opened.splice(0)) {
    viewport.dispose();
    host.remove();
  }
  vi.useRealTimers();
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
  document.body.append(host);
  const viewport = new Viewport(host, { ...options, renderer: "none" });
  opened.push({ viewport, host });
  return { viewport, host };
}

test("a scene with two walls gives one object per ID, and a new scene replaces it", () => {
  const { viewport, host } = openViewport();

  viewport.setScene(outlinesOf(wall001, wall002));
  expect(viewportContent(host)?.objectIds).toEqual(["wall-001", "wall-002"]);

  viewport.setScene(outlinesOf(wall002));
  expect(viewportContent(host)?.objectIds).toEqual(["wall-002"]);
});

test("the highlighted IDs are in its data, as far as it shows them, also after a new scene", () => {
  const { viewport, host } = openViewport();
  viewport.setScene(outlinesOf(wall001, wall002));
  expect(viewportContent(host)?.highlightedIds).toEqual([]);

  viewport.setHighlighted(new Set(["wall-002"]));
  expect(viewportContent(host)?.highlightedIds).toEqual(["wall-002"]);

  // A new scene keeps the highlight; an ID it does not show is not shown highlighted.
  viewport.setHighlighted(new Set(["wall-001", "wall-003"]));
  viewport.setScene(outlinesOf(wall002, wall001));
  expect(viewportContent(host)?.highlightedIds).toEqual(["wall-001"]);

  viewport.setHighlighted(new Set());
  expect(viewportContent(host)?.highlightedIds).toEqual([]);
});

test("the preview of a move shows the line and the outlines of components at the offset, as far as it shows them, also after a new scene", () => {
  const { viewport, host } = openViewport();
  viewport.setScene(outlinesOf(wall001, wall002));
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

  viewport.setScene(outlinesOf(wall002));
  expect(viewportContent(host)?.preview).toEqual([
    line,
    { kind: "outlines", entityIds: ["wall-002"], offset },
  ]);

  viewport.setPreview([]);
  expect(viewportContent(host)?.preview).toEqual([]);
});

test("a kept point shows a ring centred on it, which follows the view, until none is kept (#573)", () => {
  vi.useFakeTimers();
  const host = document.createElement("div");
  const viewport = new Viewport(host, { renderer: "none" });
  viewport.setView({ centre: { x: 0, y: 0 }, pixelsPerMetre: 50 });
  const rings = () =>
    [...host.querySelectorAll<HTMLElement>(".viewport-kept-point")].map(({ style }) => [
      parseFloat(style.left),
      parseFloat(style.top),
    ]);

  viewport.setKeptPoints([{ x: 0, y: 0 }]);
  const [[left, top]] = rings();
  viewport.setKeptPoints([{ x: 2, y: 1 }]);
  expect(rings()).toEqual([[left + 100, top - 50]]);
  // A zoom moves the camera at the next frame (#505), and the ring with it.
  viewport.setView({ centre: { x: 1, y: 0 }, pixelsPerMetre: 100 });
  expect(rings()).toEqual([[left + 100, top - 50]]);
  vi.advanceTimersToNextFrame();
  expect(rings()).toEqual([[left + 100, top - 100]]);
  expect(viewportContent(host)?.preview).toEqual([]);

  viewport.setKeptPoints([]);
  expect(rings()).toEqual([]);
  viewport.dispose();
});

test("a closed outline in the preview, e.g. the plan of a wall with a new end, stays across a new scene", () => {
  const { viewport, host } = openViewport();
  viewport.setScene(outlinesOf(wall001));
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

  viewport.setScene(outlinesOf(wall002));
  expect(viewportContent(host)?.preview).toEqual([outline]);
});

test("a click on the screen position of a wall reports its ID, a click beside reports none", () => {
  const onPick = vi.fn();
  const onPointer = vi.fn();
  const { viewport, host } = openViewport({ onPick, onPointer });
  viewport.setScene(outlinesOf(wall001, wall002));

  // (2, 3) on wall-002, (2, 0) on wall-001, (2, 1.5) between them.
  fireEvent.click(host, clientPoint(host, { x: 2, y: 3 }));
  fireEvent.click(host, clientPoint(host, { x: 2, y: 0 }));
  fireEvent.click(host, clientPoint(host, { x: 2, y: 1.5 }));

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
  viewport.setScene(mockStoreyScene("storey-ground", [{ ...wall001, measures }]));
  const hotspotsAt = (x: number, y: number) => {
    fireEvent.click(host, clientPoint(host, { x, y }));
    return onPick.mock.lastCall?.[2];
  };

  const body = { kind: "body", entityId: "wall-001" };
  // (2, 0.4): on the body, 20 px beside the axis.
  expect(hotspotsAt(2, 0.4)).toEqual([body]);
  // (3.96, −0.02): 2 px from the end point, inside the body, 1 px beside the axis.
  expect(hotspotsAt(3.96, -0.02)).toEqual([
    { kind: "endpoint", entityId: "wall-001", end: "end" },
    referenceLineAt("wall-001", 3.96, 0),
    body,
  ]);
  // (−0.1, 0): 5 px beside the start point, outside the body.
  expect(hotspotsAt(-0.1, 0)).toEqual([{ kind: "endpoint", entityId: "wall-001", end: "start" }]);
  expect(onPick.mock.lastCall?.[0]).toBeNull();
  // 2 px inside the left long edge (looking from start to end): the body; 2 px outside it and
  // 3 px outside the right one, on the edges drawn: the body as well, also the ID of the click;
  // 4 px outside the right one: nothing.
  expect(hotspotsAt(2, 0.46)).toEqual([body]);
  expect(hotspotsAt(2, 0.54)).toEqual([body]);
  expect(onPick.mock.lastCall?.[0]).toBe("wall-001");
  expect(hotspotsAt(2, -0.56)).toEqual([body]);
  expect(hotspotsAt(2, -0.58)).toEqual([]);
  // Beyond the end of the axis, 2 px outside the long edge: nothing.
  expect(hotspotsAt(4.16, 0.54)).toEqual([]);
});

test("the reference line between the ends is a hotspot in a strip of ±3 px around the line shown, with the point on it; beside it is the body", () => {
  const onPick = vi.fn();
  const { viewport, host } = openViewport({ onPick });
  // wall-001 around its axis on y = 0, 0.24 m (12 px) thick; wall-002 with the reference side
  // `left`, so that its axis on y = 3 (at 150 px) is the left long edge and its body lies
  // below it, from 150 to 162 px.
  const left = { referenceOffset: 0 } as const;
  viewport.setScene(
    mockStoreyScene("storey-ground", [wall001, { ...wall002, measures: left }]),
  );
  const hotspotsAt = (x: number, y: number) => {
    fireEvent.click(host, clientPoint(host, { x, y }));
    return onPick.mock.lastCall?.[2];
  };
  const body001 = { kind: "body", entityId: "wall-001" };

  // On the line, and 2.5 px beside it: the point on the line, then the body.
  expect(hotspotsAt(2, 0)).toEqual([referenceLineAt("wall-001", 2, 0), body001]);
  expect(hotspotsAt(2.6, -0.05)).toEqual([referenceLineAt("wall-001", 2.6, 0), body001]);
  // 5 px beside it, still on the body: the body only.
  expect(hotspotsAt(2, -0.1)).toEqual([body001]);
  // Beyond the end on the line of the axis: neither the end point (7 px) nor the line.
  expect(hotspotsAt(4.14, 0)).toEqual([]);

  // On the left long edge of wall-002, its reference line, 2 px outside its body: the line
  // alone, no body.
  expect(hotspotsAt(1, 3.04)).toEqual([referenceLineAt("wall-002", 1, 3)]);
  expect(onPick.mock.lastCall?.[0]).toBeNull();
  // 5 px inside its body: the body; 2 px outside its right long edge (at 162 px) as well.
  expect(hotspotsAt(1, 2.9)).toEqual([{ kind: "body", entityId: "wall-002" }]);
  expect(hotspotsAt(1, 2.72)).toEqual([{ kind: "body", entityId: "wall-002" }]);
});

test("hotspots take where the reference line lies in the body from the scene: a line inside the body has the body on both sides", () => {
  const onPick = vi.fn();
  const { viewport, host } = openViewport({ onPick });
  // wall-001 along y = 0, 0.24 m thick, its reference line 0.09 m from its left face, e.g. on a
  // layer boundary or free: the left face lies at y = 0.09 (295.5 px), the right one at
  // y = −0.15 (307.5 px).
  const inside = { referenceOffset: 0.09 } as const;
  viewport.setScene(mockStoreyScene("storey-ground", [{ ...wall001, measures: inside }]));
  const hotspotsAt = (x: number, y: number) => {
    fireEvent.click(host, clientPoint(host, { x, y }));
    return onPick.mock.lastCall?.[2];
  };
  const body = { kind: "body", entityId: "wall-001" };

  // On the line: the point on it, then the body around it.
  expect(hotspotsAt(2, 0)).toEqual([referenceLineAt("wall-001", 2, 0), body]);
  // 2.5 px outside the right long face, which a wall around its axis would not reach.
  expect(hotspotsAt(2, -0.2)).toEqual([body]);
  // 2.5 px outside the left long face.
  expect(hotspotsAt(2, 0.14)).toEqual([body]);
  // 5 px outside the right long face: nothing.
  expect(hotspotsAt(2, -0.25)).toEqual([]);
});

test("a wall of two layers is one object with one outline per layer: a click on either layer or on the line between them reports its body once, and it highlights as a whole", () => {
  const onPick = vi.fn();
  const { viewport, host } = openViewport({ onPick });
  // wall-001 around its axis on y = 0, 1 m (50 px) thick, of two layers of 0.5 m: layer 0
  // left of the axis (y from 0 to 0.5, 275 to 300 px), layer 1 right of it (y from −0.5 to 0,
  // 300 to 325 px).
  const layer = (measures: MockWall["measures"]) => outlinesOf({ ...wall001, measures }).outlines;
  viewport.setScene({
    outlines: [
      ...layer({ thickness: 0.5, referenceOffset: 0.5 }),
      ...layer({ thickness: 0.5, referenceOffset: 0 }),
    ],
    walls: [mockSceneWall("wall-001", wall001.start, wall001.end, { thickness: 1 })],
  });
  const hotspotsAt = (x: number, y: number) => {
    fireEvent.click(host, clientPoint(host, { x, y }));
    return onPick.mock.lastCall?.[2];
  };
  const body = { kind: "body", entityId: "wall-001" };

  expect(viewportContent(host)?.objectIds).toEqual(["wall-001"]);
  // (2, 0.2) on layer 0, (2, −0.2) on layer 1, 2 px outside the right long edge of layer 1.
  expect(hotspotsAt(2, 0.2)).toEqual([body]);
  expect(onPick.mock.lastCall?.[0]).toBe("wall-001");
  expect(hotspotsAt(2, -0.2)).toEqual([body]);
  expect(hotspotsAt(2, -0.54)).toEqual([body]);
  // On the axis, where both layers meet: the reference line and the body, each once.
  expect(hotspotsAt(2, 0)).toEqual([referenceLineAt("wall-001", 2, 0), body]);
  // Near the end point, on layer 1.
  expect(hotspotsAt(3.96, -0.02)).toEqual([
    { kind: "endpoint", entityId: "wall-001", end: "end" },
    referenceLineAt("wall-001", 3.96, 0),
    body,
  ]);

  viewport.setHighlighted(new Set(["wall-001"]));
  expect(viewportContent(host)?.highlightedIds).toEqual(["wall-001"]);
});

test("a wall without outlines, e.g. one above the cut plane, has no hotspots", () => {
  const onPick = vi.fn();
  const { viewport, host } = openViewport({ onPick });
  viewport.setScene({
    outlines: [],
    walls: [mockSceneWall("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })],
  });

  // On its start point and on its axis.
  fireEvent.click(host, clientPoint(host, { x: 0, y: 0 }));
  fireEvent.click(host, clientPoint(host, { x: 2, y: 0 }));

  expect(onPick.mock.calls.map(([, , hotspots]) => hotspots)).toEqual([[], []]);
});

test("at an L corner a click beside the body of one wall reports its end point together with the body of the other", () => {
  const onPick = vi.fn();
  const { viewport, host } = openViewport({ onPick });
  // wall-001 from (0, 0) to (4, 0) around its axis, wall-002 from (4, 0) up to (4, 1) with
  // the reference side `right`, so that its body lies left of its axis, from x = 3.76 to 4.
  const right = { referenceOffset: 0.24 } as const;
  viewport.setScene(
    mockStoreyScene("storey-ground", [
      wall001,
      { entityId: "wall-002", start: { x: 4, y: 0 }, end: { x: 4, y: 1 }, measures: right },
    ]),
  );
  const hotspotsAt = (x: number, y: number) => {
    fireEvent.click(host, clientPoint(host, { x, y }));
    return onPick.mock.lastCall?.[2];
  };

  // (3.99, −0.02): on the body of wall-001 only, 1.1 px from the corner and 1 px beside its
  // axis.
  expect(hotspotsAt(3.99, -0.02)).toEqual([
    { kind: "endpoint", entityId: "wall-001", end: "end" },
    { kind: "endpoint", entityId: "wall-002", end: "start" },
    referenceLineAt("wall-001", 3.99, 0),
    { kind: "body", entityId: "wall-001" },
  ]);
  // (3.9, 0.14): on the body of wall-002 only, 1 px beside the left long edge of wall-001.
  expect(hotspotsAt(3.9, 0.14)).toEqual([{ kind: "body", entityId: "wall-002" }]);
});

test("the reference line and its end points of the highlighted walls are in its data, those of the others not", () => {
  const { viewport, host } = openViewport();
  viewport.setScene(
    mockStoreyScene("storey-ground", [wall001, { ...wall002, measures: { referenceOffset: 0 } }]),
  );
  expect(viewportContent(host)?.referenceLines).toEqual([]);

  viewport.setHighlighted(new Set(["wall-002"]));
  expect(viewportContent(host)?.referenceLines).toEqual([
    { entityId: "wall-002", ends: [{ x: 0, y: 3 }, { x: 4, y: 3 }] },
  ]);

  // A new scene shows the axis it brings; a wall without outlines shows none.
  viewport.setHighlighted(new Set(["wall-001", "wall-002"]));
  viewport.setScene({
    ...outlinesOf(wall001),
    walls: [
      mockSceneWall("wall-001", { x: 0, y: -0.12 }, { x: 4, y: -0.12 }, { referenceOffset: 0.24 }),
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
  const wall003 = { entityId: "wall-003", start: { x: -4, y: 2 }, end: { x: 2, y: 8 } };
  viewport.setScene(outlinesOf(wall001, wall002, wall003));

  // With Shift from (1, −1) over (2, 2) to (3, 4): across wall-001 and wall-002.
  const shift = { shiftKey: true };
  press(host, 1, -1, shift);
  moveHeld(host, 2, 2, shift);
  moveHeld(host, 3, 4, shift);
  release(host, 3, 4, shift);

  const corners = [near(1, -1), near(3, 4)];
  expect(onDrag.mock.calls.map(([drag]) => drag)).toEqual([
    {
      kind: "move",
      corners: [near(1, -1), near(2, 2)],
      shift: true,
      entityIds: [],
      containedEntityIds: [],
    },
    { kind: "move", corners, shift: true, entityIds: [], containedEntityIds: [] },
    {
      kind: "end",
      corners,
      shift: true,
      entityIds: ["wall-001", "wall-002"],
      containedEntityIds: [],
    },
  ]);
  expect(onPick).not.toHaveBeenCalled();
  expect(onPointer.mock.calls.map(([pointer]) => pointer.kind)).not.toContain("click");

  // From (2, 0) on wall-001 by 3 px to the right and 2 px down: a click.
  onDrag.mockClear();
  press(host, 2, 0);
  moveHeld(host, 2.06, -0.04);
  release(host, 2.06, -0.04);
  expect(onDrag).not.toHaveBeenCalled();
  expect(onPick).toHaveBeenCalledOnce();
  expect(onPick.mock.calls[0][0]).toBe("wall-001");
  expect(onPointer).toHaveBeenLastCalledWith(pointerOf("click", false));
});

test("pointer events say whether Shift was held", () => {
  const onPick = vi.fn();
  const onPointer = vi.fn();
  const { viewport, host } = openViewport({ onPick, onPointer });
  viewport.setScene(outlinesOf(wall001, wall002));

  fireEvent.pointerMove(host, { ...clientPoint(host, { x: 2, y: 3 }), pointerId: 1, shiftKey: true });
  expect(onPointer).toHaveBeenLastCalledWith(pointerOf("move", true));
  fireEvent.click(host, { ...clientPoint(host, { x: 2, y: 3 }), shiftKey: true });
  expect(onPointer).toHaveBeenLastCalledWith(pointerOf("click", true));
  const hotspots = [{ kind: "body", entityId: "wall-002" }];
  expect(onPick).toHaveBeenLastCalledWith("wall-002", pointerOf("click", true), hotspots, [
    "wall-002",
  ]);
  fireEvent.click(host, clientPoint(host, { x: 2, y: 3 }));
  expect(onPick).toHaveBeenLastCalledWith("wall-002", pointerOf("click", false), hotspots, [
    "wall-002",
  ]);
});

/*
 * Prefactor für M3.3 (#139): Strg am Zeiger, alle Bauteile unter dem Zeiger und die im
 * Rechteck vollständig enthaltenen, an einem Grundriss mit zwei überlagerten Wänden.
 */

/**
 * Two walls on y = 0 that overlap from x = 2 to 4: wall-001 from (0, 0) to (4, 0), the first in
 * the scene, and wall-002 from (2, 0) to (6, 0).
 */
function overlappingWalls(...more: MockWall[]) {
  const second = { entityId: "wall-002", start: { x: 2, y: 0 }, end: { x: 6, y: 0 } };
  return mockStoreyScene("storey-ground", [wall001, second, ...more]);
}

test("pointer events say whether Ctrl was held: moves, clicks and right clicks (#139)", () => {
  const onPick = vi.fn();
  const onContextPick = vi.fn();
  const onPointer = vi.fn();
  const { viewport, host } = openViewport({ onPick, onContextPick, onPointer });
  viewport.setScene(overlappingWalls());
  const ctrl = (held: boolean) => expect.objectContaining({ ctrl: held });

  // (3, 0.05), where the two walls overlap.
  fireEvent.pointerMove(host, { ...clientPoint(host, { x: 3, y: 0.05 }), pointerId: 1, ctrlKey: true });
  expect(onPointer).toHaveBeenLastCalledWith(ctrl(true));
  fireEvent.pointerMove(host, { ...clientPoint(host, { x: 3, y: 0.05 }), pointerId: 1 });
  expect(onPointer).toHaveBeenLastCalledWith(ctrl(false));

  fireEvent.click(host, { ...clientPoint(host, { x: 3, y: 0.05 }), ctrlKey: true });
  expect(onPointer).toHaveBeenLastCalledWith(ctrl(true));
  expect(onPick.mock.lastCall?.[1]).toEqual(ctrl(true));
  fireEvent.click(host, clientPoint(host, { x: 3, y: 0.05 }));
  expect(onPick.mock.lastCall?.[1]).toEqual(ctrl(false));

  fireEvent.contextMenu(host, { ...clientPoint(host, { x: 3, y: 0.05 }), ctrlKey: true });
  expect(onContextPick.mock.lastCall?.[1]).toEqual(ctrl(true));
  fireEvent.contextMenu(host, clientPoint(host, { x: 3, y: 0.05 }));
  expect(onContextPick.mock.lastCall?.[1]).toEqual(ctrl(false));
});

test("a hit names every component under the pointer, the one it hits first: the overlapping walls, the first in the scene first, then a wall a long edge of which lies within 3 px (#139)", () => {
  const onPick = vi.fn();
  const onContextPick = vi.fn();
  const { viewport, host } = openViewport({ onPick, onContextPick });
  // Beside the overlap, wall-003 from (0, 0.27) to (6, 0.27): its right long face lies at
  // y = 0.15.
  viewport.setScene(
    overlappingWalls({ entityId: "wall-003", start: { x: 0, y: 0.27 }, end: { x: 6, y: 0.27 } }),
  );

  // (3, 0.1): on the bodies of wall-001 and wall-002, 2.5 px below wall-003.
  fireEvent.click(host, clientPoint(host, { x: 3, y: 0.1 }));
  expect(onPick.mock.lastCall?.[0]).toBe("wall-001");
  expect(onPick.mock.lastCall?.[2]).toEqual([
    { kind: "body", entityId: "wall-001" },
    { kind: "body", entityId: "wall-002" },
  ]);
  expect(onPick.mock.lastCall?.[3]).toEqual(["wall-001", "wall-002", "wall-003"]);
  fireEvent.contextMenu(host, clientPoint(host, { x: 3, y: 0.1 }));
  expect(onContextPick.mock.lastCall?.[0]).toBe("wall-001");
  expect(onContextPick.mock.lastCall?.[3]).toEqual(["wall-001", "wall-002", "wall-003"]);

  // (5, 0.1): on wall-002 only, beside the end of wall-001; (5, 2) beside everything.
  fireEvent.click(host, clientPoint(host, { x: 5, y: 0.1 }));
  expect(onPick.mock.lastCall?.[3]).toEqual(["wall-002", "wall-003"]);
  fireEvent.click(host, clientPoint(host, { x: 5, y: 2 }));
  expect(onPick.mock.lastCall?.[0]).toBeNull();
  expect(onPick.mock.lastCall?.[3]).toEqual([]);

  // (3.98, 0.02): the end point of wall-001 within 6 px and the reference lines come before
  // the bodies in the hotspots; among the components the hit one still comes first.
  fireEvent.click(host, clientPoint(host, { x: 3.98, y: 0.02 }));
  expect(onPick.mock.lastCall?.[2]?.[0]).toEqual({
    kind: "endpoint",
    entityId: "wall-001",
    end: "end",
  });
  expect(onPick.mock.lastCall?.[0]).toBe("wall-001");
  expect(onPick.mock.lastCall?.[3]).toEqual(["wall-001", "wall-002"]);
});

test("moving the pointer names every component under it, as a hit does, each time they change, and none once it leaves the view (#159)", () => {
  const onHover = vi.fn();
  const { viewport, host } = openViewport({ onHover });
  viewport.setScene(overlappingWalls());

  // (3, 0.05), where the two walls overlap: the first in the scene first; a move within stays.
  fireEvent.pointerMove(host, { ...clientPoint(host, { x: 3, y: 0.05 }), pointerId: 1 });
  expect(onHover.mock.calls).toEqual([[["wall-001", "wall-002"]]]);
  fireEvent.pointerMove(host, { ...clientPoint(host, { x: 3.02, y: 0.05 }), pointerId: 1 });
  expect(onHover).toHaveBeenCalledTimes(1);

  // (5, 0.05) on wall-002 only, (5, 2) beside both, then out of the view.
  fireEvent.pointerMove(host, { ...clientPoint(host, { x: 5, y: 0.05 }), pointerId: 1 });
  expect(onHover).toHaveBeenLastCalledWith(["wall-002"]);
  fireEvent.pointerMove(host, { ...clientPoint(host, { x: 5, y: 2 }), pointerId: 1 });
  expect(onHover).toHaveBeenLastCalledWith([]);
  fireEvent.pointerMove(host, { ...clientPoint(host, { x: 3, y: 0.05 }), pointerId: 1 });
  fireEvent.pointerLeave(host, { pointerId: 1 });
  expect(onHover.mock.calls.slice(3)).toEqual([[["wall-001", "wall-002"]], [[]]]);
});

test("the end of a drag names the components its rectangle touches and those it contains completely (#139)", () => {
  const onDrag = vi.fn();
  const { viewport, host } = openViewport({ onDrag });
  viewport.setScene(overlappingWalls());

  // From (−1, −1) to (4.5, 1): all of wall-001 and the start of wall-002.
  press(host, -1, -1);
  moveHeld(host, 4.5, 1);
  release(host, 4.5, 1);
  expect(onDrag.mock.calls.map(([drag]) => drag)).toEqual([
    expect.objectContaining({ kind: "move", entityIds: [], containedEntityIds: [] }),
    expect.objectContaining({
      kind: "end",
      entityIds: ["wall-001", "wall-002"],
      containedEntityIds: ["wall-001"],
    }),
  ]);

  // From (−1, −1) to (7, 1): both walls; from (1, −1) to (5, 1): both touched, none complete.
  onDrag.mockClear();
  press(host, -1, -1);
  moveHeld(host, 7, 1);
  release(host, 7, 1);
  expect(onDrag.mock.lastCall?.[0].containedEntityIds).toEqual(["wall-001", "wall-002"]);
  press(host, 1, -1);
  moveHeld(host, 5, 1);
  release(host, 5, 1);
  expect(onDrag.mock.lastCall?.[0].entityIds).toEqual(["wall-001", "wall-002"]);
  expect(onDrag.mock.lastCall?.[0].containedEntityIds).toEqual([]);

  // Cancelled, it names none.
  press(host, -1, -1);
  moveHeld(host, 7, 1);
  fireEvent.pointerCancel(host, { ...clientPoint(host, { x: 7, y: 1 }), pointerId: 1 });
  expect(onDrag.mock.lastCall?.[0]).toEqual(
    expect.objectContaining({ kind: "cancel", entityIds: [], containedEntityIds: [] }),
  );
});

test("the pointer arrives in project coordinates with the scale of the view, also after moving the view with the middle button and zooming", () => {
  const onPick = vi.fn();
  const onPointer = vi.fn();
  const { viewport, host } = openViewport({ onPick, onPointer });
  viewport.setScene(outlinesOf(wall001, wall002));
  // Screen pixels on purpose: this test pans and zooms the view, so the same pixel shows another project point afterwards.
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

test("the second click of a double click and the double click take the point of the first, though the view moved down between them, e.g. as the infobox comes (#430)", () => {
  const onPick = vi.fn();
  const onDoublePick = vi.fn();
  const { viewport, host } = openViewport({ onPick, onDoublePick });
  viewport.setScene(outlinesOf(wall001, wall002));
  // (2, 0), on wall-001, at (500, 300) px; then the view moves 38 px down, and the same pixel
  // shows (2, 0.76), beside every wall.
  fireEvent.click(host, { clientX: 500, clientY: 300, detail: 1 });
  vi.spyOn(host, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 38, 800, 600));
  fireEvent.click(host, { clientX: 500, clientY: 300, detail: 2 });
  fireEvent.dblClick(host, { clientX: 500, clientY: 300, detail: 2 });

  expect(onPick.mock.calls.map((call) => call[0])).toEqual(["wall-001", "wall-001"]);
  expect(onDoublePick).toHaveBeenCalledExactlyOnceWith("wall-001");

  // A click of its own, not the second of two, takes its own point: beside every wall.
  fireEvent.click(host, { clientX: 500, clientY: 300, detail: 1 });
  expect(onPick.mock.lastCall?.[0]).toBeNull();
});

test("the scale goes to onScale when the viewport opens and after each zoom; moving the view keeps it and reports nothing (#87)", () => {
  const onScale = vi.fn();
  const { host } = openViewport({ onScale });
  expect(onScale).toHaveBeenCalledTimes(1);
  expect(onScale).toHaveBeenLastCalledWith(50);

  // Screen pixels on purpose: this test pans and zooms the view, so the same pixel shows another project point afterwards.
  // Ten notches closer: about 224 px per metre.
  fireEvent.wheel(host, { deltaY: -1000, clientX: 400, clientY: 300 });
  expect(onScale).toHaveBeenCalledTimes(2);
  expect(onScale).toHaveBeenLastCalledWith(expect.closeTo(224.08, 2));
  expect(viewportContent(host)?.pixelsPerMetre).toBeCloseTo(224.08, 2);

  // Ten notches further away again: 50 px per metre.
  fireEvent.wheel(host, { deltaY: 1000, clientX: 400, clientY: 300 });
  expect(onScale).toHaveBeenLastCalledWith(expect.closeTo(50, 6));

  // Moving the view keeps the scale: no new report.
  const reports = onScale.mock.calls.length;
  fireEvent.pointerDown(host, { button: 1, buttons: 4, clientX: 400, clientY: 300, pointerId: 1 });
  fireEvent.pointerMove(host, { buttons: 4, clientX: 300, clientY: 300, pointerId: 1 });
  fireEvent.pointerUp(host, { button: 1, clientX: 300, clientY: 300, pointerId: 1 });
  expect(onScale).toHaveBeenCalledTimes(reports);
});

test("a right click reports the component and the hotspots under the pointer as onContextPick, not as onPick or onPointer, and keeps the browser's menu shut", () => {
  const onPick = vi.fn();
  const onPointer = vi.fn();
  const onContextPick = vi.fn();
  const { viewport, host } = openViewport({ onPick, onPointer, onContextPick });
  viewport.setScene(outlinesOf(wall001, wall002));

  // (2, 3) on wall-002; (2, 1.5) between the walls.
  const onWall = fireEvent.contextMenu(host, { button: 2, ...clientPoint(host, { x: 2, y: 3 }) });
  const beside = fireEvent.contextMenu(host, { button: 2, ...clientPoint(host, { x: 2, y: 1.5 }) });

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

/*
 * Durchscheinen (#85): der Storey darunter blass unter der Szene, nicht treffbar.
 */

test("the pale underlay of the Storey below is in its data apart from the scene, and a click, a drag or a hotspot never finds it", () => {
  const onPick = vi.fn();
  const onDrag = vi.fn();
  const { viewport, host } = openViewport({ onPick, onDrag });
  // The floor plan below: wall-101 on y = 1.5, where the scene has nothing.
  const below = mockStoreyScene("storey-below", [
    { entityId: "wall-101", start: { x: 0, y: 1.5 }, end: { x: 4, y: 1.5 } },
  ]);
  viewport.setScene(
    mockStoreyScene("storey-here", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  );
  viewport.setUnderlay(below);

  expect(viewportContent(host)).toMatchObject({
    objectIds: ["wall-001"],
    underlayIds: ["wall-101"],
    highlightedIds: [],
  });

  // A click on (2, 1.5) and on its end point (0, 1.5) finds nothing.
  fireEvent.click(host, clientPoint(host, { x: 2, y: 1.5 }));
  fireEvent.click(host, clientPoint(host, { x: 0, y: 1.5 }));
  expect(onPick.mock.calls.map(([entityId, , hotspots]) => [entityId, hotspots])).toEqual([
    [null, []],
    [null, []],
  ]);

  // A drag from (1, 1) to (3, 2) over it touches nothing.
  press(host, 1, 1);
  moveHeld(host, 3, 2);
  release(host, 3, 2);
  expect(onDrag.mock.lastCall?.[0]).toMatchObject({ kind: "end", entityIds: [] });

  // Highlighting its ID highlights nothing.
  viewport.setHighlighted(new Set(["wall-101"]));
  expect(viewportContent(host)?.highlightedIds).toEqual([]);

  // A new scene keeps the underlay; none removes it.
  viewport.setScene(outlinesOf(wall002));
  expect(viewportContent(host)?.underlayIds).toEqual(["wall-101"]);
  viewport.setUnderlay(null);
  expect(viewportContent(host)?.underlayIds).toEqual([]);
});

/*
 * Navigation (#86): Leertaste + Ziehen mit der linken Maustaste verschiebt, Strg+Mausrad
 * (Pinch am Trackpad) zoomt.
 */

test("with Space held the pointer is the hand, and a drag with the primary button moves the view: no pick, no drag, no pointer", () => {
  const onPick = vi.fn();
  const onDoublePick = vi.fn();
  const onPointer = vi.fn();
  const onDrag = vi.fn();
  const { viewport, host } = openViewport({ onPick, onDoublePick, onPointer, onDrag });
  viewport.setScene(outlinesOf(wall001, wall002));
  const canvas = host.querySelector("canvas")!;
  expect(canvas.style.cursor).toBe("none");

  fireEvent.keyDown(window, { key: " " });
  expect(canvas.style.cursor).toBe("grab");

  // From (2, 3) on wall-002, 100 px to the left and 50 px down.
  press(host, 2, 3);
  expect(canvas.style.cursor).toBe("grabbing");
  moveHeld(host, 1, 2.5);
  moveHeld(host, 0, 2);
  release(host, 0, 2);
  expect(canvas.style.cursor).toBe("grab");
  // A double click with Space held opens nothing either.
  fireEvent.dblClick(host, { button: 0, ...clientPoint(host, { x: 0, y: 2 }) });
  fireEvent.keyUp(window, { key: " " });
  expect(canvas.style.cursor).toBe("none");

  expect(onPick).not.toHaveBeenCalled();
  expect(onDoublePick).not.toHaveBeenCalled();
  expect(onDrag).not.toHaveBeenCalled();
  expect(onPointer).not.toHaveBeenCalled();
  // wall-002 went along with the plan: (2, 3) now lies where (0, 2) lay before the move, at (400, 200).
  fireEvent.click(host, clientPoint(host, { x: 0, y: 2 }));
  expect(onPick.mock.lastCall?.[0]).toBe("wall-002");
  expectPointer(onPointer.mock.lastCall?.[0], "click", { x: 2, y: 3 });
});

test("Space typed into an input field or with a dialog open is no hand; released anywhere, the hand is gone", () => {
  const { host } = openViewport();
  const canvas = host.querySelector("canvas")!;
  const input = document.createElement("input");
  document.body.append(input);

  fireEvent.keyDown(input, { key: " " });
  expect(canvas.style.cursor).toBe("none");

  const dialog = document.createElement("dialog");
  dialog.open = true;
  document.body.append(dialog);
  fireEvent.keyDown(window, { key: " " });
  expect(canvas.style.cursor).toBe("none");
  dialog.remove();

  // Held over the plan, then the focus went into the field (e.g. the tracker opened).
  fireEvent.keyDown(window, { key: " " });
  expect(canvas.style.cursor).toBe("grab");
  fireEvent.keyUp(input, { key: " " });
  expect(canvas.style.cursor).toBe("none");
  input.remove();
});

test("Space held over the plan does nothing else, e.g. it presses no focused button; elsewhere it does", () => {
  const { host } = openViewport();
  const button = document.createElement("button");
  document.body.append(button);

  fireEvent.pointerMove(host, { ...clientPoint(host, { x: 0, y: 0 }), pointerId: 1 });
  expect(fireEvent.keyDown(button, { key: " " })).toBe(false);
  expect(fireEvent.keyUp(button, { key: " " })).toBe(false);

  fireEvent.pointerLeave(host, { pointerId: 1 });
  expect(fireEvent.keyDown(button, { key: " " })).toBe(true);
  expect(fireEvent.keyUp(button, { key: " " })).toBe(true);
  button.remove();
});

test("the wheel with Ctrl, as the browser reports a pinch on the trackpad, zooms about the pointer like the wheel", () => {
  const onPointer = vi.fn();
  const { viewport, host } = openViewport({ onPointer });
  viewport.setScene(outlinesOf(wall001, wall002));
  // Screen pixels on purpose: this test pans and zooms the view, so the same pixel shows another project point afterwards.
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
type Keys = { shiftKey?: boolean; ctrlKey?: boolean };

/** Presses the primary button at the point (`x`, `y`), as the browser reports it. */
function press(host: HTMLElement, x: number, y: number, keys: Keys = {}) {
  fireEvent.pointerDown(host, { button: 0, buttons: 1, ...clientPoint(host, { x, y }), pointerId: 1, ...keys });
}

/** Moves the pointer to the point (`x`, `y`) with the primary button down. */
function moveHeld(host: HTMLElement, x: number, y: number, keys: Keys = {}) {
  fireEvent.pointerMove(host, { buttons: 1, ...clientPoint(host, { x, y }), pointerId: 1, ...keys });
}

/**
 * Releases the primary button at the point (`x`, `y`): like the browser, the release and
 * then the click, also after the pointer moved.
 */
function release(host: HTMLElement, x: number, y: number, keys: Keys = {}) {
  const point = clientPoint(host, { x, y });
  fireEvent.pointerUp(host, { button: 0, buttons: 0, ...point, pointerId: 1, ...keys });
  fireEvent.click(host, { button: 0, ...point, ...keys });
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

/*
 * Das Konstruktionsraster (#124): Haupt- und Nebenlinien unter allem anderen, nur im
 * sichtbaren Bereich und erst ab einem Mindestabstand in Pixeln.
 */

type GridLine = readonly [{ x: number; y: number }, { x: number; y: number }];

/**
 * The lines of `lines` in the direction `angle` (degrees), each as its distance from the
 * project origin across that direction (to the left), rounded to the millimetre, sorted.
 */
function offsetsAlong(lines: readonly GridLine[], angle: number): number[] {
  const radians = (angle * Math.PI) / 180;
  const along = { x: Math.cos(radians), y: Math.sin(radians) };
  return lines
    .filter(([start, end]) => {
      const length = Math.hypot(end.x - start.x, end.y - start.y);
      const cross = ((end.x - start.x) * along.y - (end.y - start.y) * along.x) / length;
      return Math.abs(cross) < 1e-9;
    })
    .map(([start]) => Math.round((start.x * -along.y + start.y * along.x) * 1000) / 1000 + 0)
    .sort((a, b) => a - b);
}

/** The whole numbers from `from` to `to`. */
function steps(from: number, to: number): number[] {
  return Array.from({ length: to - from + 1 }, (_, index) => from + index);
}

/**
 * `offsets` strictly between `from` and `to`: a line on the edge of the view shows nothing,
 * so whether it is drawn is up to rounding.
 */
function inside(offsets: readonly number[], from: number, to: number): number[] {
  return offsets.filter((offset) => offset > from && offset < to);
}

test("the grid shows its major and minor lines across the visible area, and none before it is set", () => {
  const { viewport, host } = openViewport();
  viewport.setScene(outlinesOf(wall001));
  expect(viewportContent(host)?.grid).toBeNull();

  viewport.setGrid({ major: 1, minor: 0.1, angle: 0 });
  const grid = viewportContent(host)?.grid;
  // 800 × 600 px at 50 px per metre show x from −8 to 8 and y from −6 to 6.
  const vertical = offsetsAlong(grid?.major ?? [], 90);
  const horizontal = offsetsAlong(grid?.major ?? [], 0);
  expect(inside(vertical, -8, 8)).toEqual(steps(-7, 7));
  expect(inside(horizontal, -6, 6)).toEqual(steps(-5, 5));
  expect(vertical.length + horizontal.length).toBe(grid?.major.length);
  expect(vertical.every((offset) => offset >= -8 && offset <= 8)).toBe(true);
  expect(horizontal.every((offset) => offset >= -6 && offset <= 6)).toBe(true);
  for (const [start, end] of grid?.major ?? []) {
    // Each line spans the view.
    const length = Math.hypot(end.x - start.x, end.y - start.y);
    expect([12, 16]).toContain(Math.round(length * 1e6) / 1e6);
  }
  // The minor lines every 0.1 m (5 px), without those on a major line.
  const minorAcross = inside(offsetsAlong(grid?.minor ?? [], 0), -6, 6);
  expect(minorAcross).toHaveLength(119 - 11);
  expect(minorAcross).toContain(0.1);
  expect(minorAcross).toContain(-5.9);
  expect(minorAcross).not.toContain(1);
  expect(inside(offsetsAlong(grid?.minor ?? [], 90), -8, 8)).toHaveLength(159 - 15);

  viewport.setGrid(null);
  expect(viewportContent(host)?.grid).toBeNull();
});

test("a grid of 2 m turned by 30° draws its lines 2 m apart in the directions 30° and 120°", () => {
  const { viewport, host } = openViewport();
  viewport.setGrid({ major: 2, minor: 0.5, angle: 30 });
  const major = viewportContent(host)?.grid?.major ?? [];

  const along30 = offsetsAlong(major, 30);
  const along120 = offsetsAlong(major, 120);
  expect(along30.length + along120.length).toBe(major.length);
  expect(along30).toContain(0);
  expect(along120).toContain(0);
  for (const offsets of [along30, along120]) {
    expect(offsets.length).toBeGreaterThan(3);
    offsets.forEach((offset, index) => {
      if (index > 0) {
        expect(offset - offsets[index - 1]).toBeCloseTo(2, 6);
      }
    });
  }
});

test("the grid follows the view, and zoomed out the minor lines vanish first, then the major ones", () => {
  const { viewport, host } = openViewport();
  viewport.setGrid({ major: 1, minor: 0.1, angle: 0 });

  // The middle button drags the plan 100 px to the left: x from −6 to 10, which lie −x to
  // the left of the direction 90°.
  // Screen pixels on purpose: this test pans and zooms the view, so the same pixel shows another project point afterwards.
  fireEvent.pointerDown(host, { button: 1, buttons: 4, clientX: 500, clientY: 300, pointerId: 1 });
  fireEvent.pointerMove(host, { buttons: 4, clientX: 400, clientY: 300, pointerId: 1 });
  fireEvent.pointerUp(host, { button: 1, clientX: 400, clientY: 300, pointerId: 1 });
  const vertical = offsetsAlong(viewportContent(host)?.grid?.major ?? [], 90);
  expect(inside(vertical, -10, 6)).toEqual(steps(-9, 5));

  // About 37 px per metre: the minor lines, 3.7 px apart, are gone; the major lines stay.
  // The grid follows a zoom with the camera, at the next frame.
  vi.useFakeTimers();
  fireEvent.wheel(host, { deltaY: 200, clientX: 400, clientY: 300 });
  vi.advanceTimersToNextFrame();
  let content = viewportContent(host);
  expect(content?.pixelsPerMetre).toBeCloseTo(37, 0);
  expect(content?.grid?.minor).toEqual([]);
  expect(content?.grid?.major.length).toBeGreaterThan(0);

  // About 3.4 px per metre: no lines at all.
  fireEvent.wheel(host, { deltaY: 1600, clientX: 400, clientY: 300 });
  vi.advanceTimersToNextFrame();
  vi.useRealTimers();
  content = viewportContent(host);
  expect(content?.pixelsPerMetre).toBeCloseTo(3.4, 1);
  expect(content?.grid).toEqual({ major: [], minor: [] });
});

/*
 * Die Vorschau über dem Grundriss (#401): WebGL zeichnet erst alle opaken, dann alle
 * transparenten Objekte, `renderOrder` sortiert nur innerhalb dieser Listen. Die
 * Zeichenreihenfolge stammt hier aus der Render-Liste von three.js selbst.
 */

/** What WebGL draws for `scene`, in the order it draws it, as three.js sorts its render list. */
function drawOrder(scene: Scene): Object3D[] {
  const list = new WebGLRenderList(null as never) as unknown as {
    readonly opaque: readonly RenderItem[];
    readonly transmissive: readonly RenderItem[];
    readonly transparent: readonly RenderItem[];
    init(): void;
    push(...item: [Object3D, unknown, Material, number, number, null, Camera]): void;
    sort(): void;
  };
  const camera = new OrthographicCamera();
  list.init();
  // As `WebGLRenderer` projects the scene: a group sets the group order of what lies in it;
  // all of the plan lies in the plane z = 0.
  const project = (object: Object3D, groupOrder: number) => {
    if (!object.visible) {
      return;
    }
    const order = object instanceof Group ? object.renderOrder : groupOrder;
    if (object instanceof Mesh || object instanceof Line || object instanceof Points) {
      const material = object.material as Material;
      if (material.visible) {
        list.push(object, object.geometry, material, order, 0, null, camera);
      }
    }
    for (const child of object.children) {
      project(child, order);
    }
  };
  project(scene, 0);
  list.sort();
  return [...list.opaque, ...list.transmissive, ...list.transparent].map(({ object }) => object);
}

/** The name of the group named `names` that `object` lies in; `null`: none. */
function layerOf(object: Object3D, names: readonly string[]): string | null {
  for (let parent: Object3D | null = object; parent !== null; parent = parent.parent) {
    if (names.includes(parent.name)) {
      return parent.name;
    }
  }
  return null;
}

test("the preview and the reference lines are drawn after the fills and outlines of the floor plan, so a wall never covers them", () => {
  const { viewport, host } = openViewport();
  viewport.setScene(
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  );
  viewport.setHighlighted(new Set(["wall-001"]));
  // The window of 1 m across the wall, as the tool „Fenster“ shows it after its first click.
  viewport.setPreview([
    {
      kind: "polygon",
      points: [
        { x: 1, y: -0.12 },
        { x: 2, y: -0.12 },
        { x: 2, y: 0.12 },
        { x: 1, y: 0.12 },
      ],
    },
  ]);

  const layers = drawOrder(viewportScene(host)!).map((object) =>
    layerOf(object, ["planBuffers", "preview", "referenceLines"]),
  );
  const plan = layers.lastIndexOf("planBuffers");
  expect(plan).toBeGreaterThanOrEqual(0);
  for (const layer of ["preview", "referenceLines"]) {
    expect(layers.indexOf(layer), layer).toBeGreaterThan(plan);
  }
});

test("the highlight of a copy lying exactly on its original is drawn after every part of the original, whichever comes first in the scene", () => {
  const { viewport, host } = openViewport();
  const original = { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } };
  const copy = { ...original, entityId: "wall-004" };
  for (const walls of [
    [original, copy],
    [copy, original],
  ]) {
    viewport.setScene(mockStoreyScene("storey-ground", walls));
    viewport.setHighlighted(new Set(["wall-004"]));

    // The buffers draw both walls; the tint and the outline of the copy come after all of them.
    const drawn = drawOrder(viewportScene(host)!)
      .filter((object) => layerOf(object, ["planBuffers"]) !== null)
      .map(({ name }) => name);
    expect(drawn, walls[0].entityId).toEqual(["lines", "highlightedAreas", "highlightedLines"]);
    // Of one wall: two triangles and four edges, of both together twice as many.
    expect(drawnFaces(host, "highlightedAreas")).toHaveLength(2);
    expect(drawnPieces(host, "highlightedLines")).toHaveLength(4);
    expect(drawnPieces(host, "lines")).toHaveLength(8);
  }
});

test("every part of every kind of preview is drawn after the floor plan, its highlighted components included", () => {
  const { viewport, host } = openViewport();
  viewport.setScene(
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  );
  viewport.setHighlighted(new Set(["wall-001"]));
  // What the tools show: a wall, an arc wall, a rectangle and a window, the moved outlines of
  // the selection, a snap marker, a guide line, a dimension, the user origin and an area.
  viewport.setPreview([
    { kind: "line", start: { x: 0, y: 0 }, end: { x: 4, y: 3 } },
    { kind: "line", start: { x: 0, y: 3 }, end: { x: 4, y: 0 }, arcAngle: 30 },
    { kind: "rectangle", corners: [{ x: 0, y: 0 }, { x: 4, y: 3 }], dashed: true },
    {
      kind: "polygon",
      points: [
        { x: 1, y: -0.12 },
        { x: 2, y: -0.12 },
        { x: 2, y: 0.12 },
        { x: 1, y: 0.12 },
      ],
    },
    { kind: "outlines", entityIds: ["wall-001"], offset: { x: 0.5, y: 0.5 } },
    { kind: "snapMarker", snap: "endpoint", point: { x: 4, y: 0 }, text: "Endpunkt" },
    { kind: "guideLine", point: { x: 4, y: 0 }, direction: { x: 0, y: 1 }, text: "Senkrecht" },
    { kind: "dimension", start: { x: 0, y: 0 }, end: { x: 4, y: 0 }, text: "4.00" },
    { kind: "userOrigin", point: { x: 2, y: 1.5 } },
    {
      kind: "area",
      points: [
        { x: 0, y: 0 },
        { x: 4, y: 0 },
        { x: 4, y: 3 },
      ],
    },
  ]);

  const layers = drawOrder(viewportScene(host)!).map((object) =>
    layerOf(object, ["planBuffers", "preview"]),
  );
  const plan = layers.lastIndexOf("planBuffers");
  const preview = layers.flatMap((layer, index) => (layer === "preview" ? [index] : []));
  expect(preview.length).toBeGreaterThanOrEqual(10);
  expect(Math.min(...preview)).toBeGreaterThan(plan);
});

test("the preview, the reference lines and their handles are drawn after a comparison, marks and the preview of the AI too (#664)", () => {
  const { viewport, host } = openViewport();
  viewport.setScene(mockStoreyScene("storey-ground", [wall001]));
  viewport.setHighlighted(new Set(["wall-001"]));
  viewport.setPreview([
    { kind: "line", start: { x: 0, y: 2 }, end: { x: 4, y: 2 } },
    {
      kind: "area",
      points: [
        { x: 0, y: 1 },
        { x: 4, y: 1 },
        { x: 4, y: 3 },
      ],
    },
  ]);
  const { outlines } = outlinesOf(wall001);
  const beside = ["proposed", "marks", "comparison"];
  viewport.setProposed({ meshes: [], outlines, walls: [{ entityId: "wall-001", proposed: "created" }] });
  viewport.setMarks(marks(PALETTE));
  viewport.setComparison({
    colours: PALETTE,
    changedAsOverlay: true,
    marks: [{ entityId: "wall-001", change: "deleted" }],
    baseOutlines: outlines,
  });

  const order = drawOrder(viewportScene(host)!).map((object) =>
    layerOf(object, ["planBuffers", "referenceLines", "preview", ...beside]),
  );
  for (const name of beside) {
    expect(order.indexOf(name), name).toBeGreaterThan(order.lastIndexOf("planBuffers"));
  }
  const last = Math.max(...beside.map((name) => order.lastIndexOf(name)));
  for (const name of ["referenceLines", "preview"]) {
    expect(order.indexOf(name), name).toBeGreaterThan(last);
  }
});

/*
 * The materials of the marks of a merge and of the Compare Mode (#558): new colours and the end
 * of the view leave none behind, in the 3D view and in the floor plan.
 */

const PALETTE: ViewportCompareColours = {
  added: "#00aa00",
  changed: "#0000aa",
  deleted: "#aa0000",
  unchanged: "#888888",
};
const OTHER: ViewportCompareColours = { ...PALETTE, added: "#11bb11", deleted: "#bb1111" };

const GONE = mockWallMesh("wall-009", { x: 0, y: 2 }, { x: 4, y: 2 });

function marks(colours: ViewportCompareColours): ViewportMarks & ViewportModelMarks {
  return {
    colours,
    marks: [
      { entityId: "wall-001", change: "updated", confirmed: false },
      { entityId: "wall-009", change: "deleted", confirmed: false },
    ],
    meshes: [GONE],
    outlines: outlinesOf(wall001, {
      entityId: "wall-009",
      start: { x: 0, y: 2 },
      end: { x: 4, y: 2 },
    }).outlines,
  };
}

/**
 * How many materials of three.js are left since now: those made, whose IDs count up, less those
 * freed, each once.
 */
function leftMaterials(): () => number {
  const freed = new Set<Material>();
  const dispose = Material.prototype.dispose;
  const spy = vi.spyOn(Material.prototype, "dispose");
  spy.mockImplementation(function (this: Material) {
    freed.add(this);
    dispose.call(this);
  });
  onTestFinished(() => spy.mockRestore());
  // The IDs are missing from the types of three.js.
  const newId = () => (new Material() as Material & { readonly id: number }).id;
  const first = newId();
  // Each count makes a material itself, only for its ID.
  let counts = 0;
  return () => {
    counts += 1;
    return newId() - first - counts - freed.size;
  };
}

test("in the 3D view new colours of the marks and of a comparison free the materials before, and so does its end", () => {
  const left = leftMaterials();
  const viewport = showingMocks(
    (geometryOf) => new ModelViewport(document.createElement("div"), { renderer: "none", geometryOf }),
  );
  const without = left();

  viewport.setMarks(marks(PALETTE));
  const marked = left();
  expect(marked).toBeGreaterThan(without);
  viewport.setMarks(marks(OTHER));
  expect(left()).toBe(marked);
  viewport.setMarks(null);
  expect(left()).toBe(without);

  const compared = (colours: ViewportCompareColours) => ({
    colours,
    changedAsOverlay: true,
    marks: [{ entityId: "wall-009", change: "deleted" as const }],
    baseMeshes: [GONE],
  });
  viewport.setComparison(compared(PALETTE));
  const comparing = left();
  viewport.setComparison(compared(OTHER));
  expect(left()).toBe(comparing);
  viewport.setComparison(null);
  expect(left()).toBe(without);

  // Taken down while both are shown.
  viewport.setMarks(marks(PALETTE));
  viewport.setComparison(compared(PALETTE));
  viewport.dispose();
  expect(left()).toBe(0);
});

test("in the floor plan the marks make no material of their own, whatever their colours, and none is left", () => {
  const left = leftMaterials();
  const viewport = new Viewport(document.createElement("div"), { renderer: "none" });
  const without = left();

  viewport.setMarks(marks(PALETTE));
  expect(left()).toBe(without);
  viewport.setMarks(marks(OTHER));
  expect(left()).toBe(without);

  viewport.dispose();
  expect(left()).toBe(0);
});
