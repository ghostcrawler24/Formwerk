import { expect, test } from "vitest";

import { mockSceneWall, mockWallMesh } from "../src/backend/MockBackendClient";
import { hitInRectangle, hitTest, type HitBody, type HitShapes } from "../src/viewport/HitTest";
import type { ProjectPoint } from "../src/viewport";

/*
 * The hit test as a pure function of shapes, point and scale: no viewport, no jsdom, no
 * WebGL. At 50 px per metre 1 px is 0.02 m.
 */

const SCALE = 50;

/** The display mesh of a wall as a body the hit test knows. */
function meshBody(mesh: ReturnType<typeof mockWallMesh>): HitBody {
  const { entityId, positions, indices } = mesh;
  return { kind: "mesh", entityId, positions, indices };
}

/** wall-001 from (0, 0) to (4, 0), `thickness` thick around its axis, mesh and plan. */
function oneWall(thickness = 0.24): HitShapes {
  const start = { x: 0, y: 0 };
  const end = { x: 4, y: 0 };
  return {
    walls: [mockSceneWall("wall-001", start, end, { thickness })],
    bodies: [meshBody(mockWallMesh("wall-001", start, end, { thickness }))],
  };
}

const body001 = { kind: "body", entityId: "wall-001" } as const;

test("a point on the body of a wall hits it; a point far beside it hits nothing", () => {
  expect(hitTest(oneWall(1), { x: 2, y: 0.4 }, SCALE)).toEqual({
    entityId: "wall-001",
    hotspots: [body001],
    entityIds: ["wall-001"],
  });
  expect(hitTest(oneWall(1), { x: 2, y: 2 }, SCALE)).toEqual({
    entityId: null,
    hotspots: [],
    entityIds: [],
  });
});

test("a corner: an end point of the axis within 6 px comes before the reference line and the body, the nearest first", () => {
  // (3.96, −0.02): 2.2 px from the end point, 1 px beside the axis, on the body.
  expect(hitTest(oneWall(), { x: 3.96, y: -0.02 }, SCALE).hotspots).toEqual([
    { kind: "endpoint", entityId: "wall-001", end: "end" },
    referenceLineAt("wall-001", 3.96, 0),
    body001,
  ]);
  // (−0.1, 0): 5 px before the start point, outside the body: the end point alone, no
  // component hit, but the wall is there.
  expect(hitTest(oneWall(), { x: -0.1, y: 0 }, SCALE)).toEqual({
    entityId: null,
    hotspots: [{ kind: "endpoint", entityId: "wall-001", end: "start" }],
    entityIds: ["wall-001"],
  });
  // (−0.14, 0): 7 px before it: nothing.
  expect(hitTest(oneWall(), { x: -0.14, y: 0 }, SCALE).hotspots).toEqual([]);
});

test("an edge: up to 3 px outside a long edge, between the ends, is the body", () => {
  // 1 m thick: the long edges on y = ±0.5.
  expect(hitTest(oneWall(1), { x: 2, y: 0.54 }, SCALE)).toEqual({
    entityId: "wall-001",
    hotspots: [body001],
    entityIds: ["wall-001"],
  });
  expect(hitTest(oneWall(1), { x: 2, y: -0.55 }, SCALE).hotspots).toEqual([body001]);
  // 4 px outside, or beyond the end of the axis: nothing.
  expect(hitTest(oneWall(1), { x: 2, y: -0.58 }, SCALE).hotspots).toEqual([]);
  expect(hitTest(oneWall(1), { x: 4.16, y: 0.54 }, SCALE).hotspots).toEqual([]);
});

test("a reference line: a strip of ±3 px around it between its ends, with the point on it; the long edge that is the line has no strip of its own", () => {
  expect(hitTest(oneWall(), { x: 2.6, y: -0.05 }, SCALE).hotspots).toEqual([
    referenceLineAt("wall-001", 2.6, 0),
    body001,
  ]);
  // 5 px beside it, on the body: the body only.
  expect(hitTest(oneWall(), { x: 2, y: -0.1 }, SCALE).hotspots).toEqual([body001]);

  // A wall with its axis as the left long edge, its body below it.
  const start = { x: 0, y: 3 };
  const end = { x: 4, y: 3 };
  const left = { referenceOffset: 0 } as const;
  const shapes: HitShapes = {
    walls: [mockSceneWall("wall-002", start, end, left)],
    bodies: [meshBody(mockWallMesh("wall-002", start, end, left))],
  };
  // 2 px outside its body, on its reference line: the line alone, no body.
  expect(hitTest(shapes, { x: 1, y: 3.04 }, SCALE)).toEqual({
    entityId: null,
    hotspots: [referenceLineAt("wall-002", 1, 3)],
    entityIds: ["wall-002"],
  });
});

test("overlapping walls: every body under the point, the topmost first, then a wall with a long edge within 3 px", () => {
  // wall-001 from (0, 0) to (4, 0), 2.8 m high, wall-002 from (2, 0) to (6, 0), 3.2 m high on
  // top of it, first in the scene; wall-003 beside them, its right long face on y = 0.15.
  const lower = { height: 2.8 } as const;
  const upper = { height: 3.2 } as const;
  const shapes: HitShapes = {
    walls: [
      mockSceneWall("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 }, lower),
      mockSceneWall("wall-002", { x: 2, y: 0 }, { x: 6, y: 0 }, upper),
      mockSceneWall("wall-003", { x: 0, y: 0.27 }, { x: 6, y: 0.27 }),
    ],
    bodies: [
      meshBody(mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 }, lower)),
      meshBody(mockWallMesh("wall-002", { x: 2, y: 0 }, { x: 6, y: 0 }, upper)),
      meshBody(mockWallMesh("wall-003", { x: 0, y: 0.27 }, { x: 6, y: 0.27 })),
    ],
  };

  expect(hitTest(shapes, { x: 3, y: 0.1 }, SCALE)).toEqual({
    entityId: "wall-002",
    hotspots: [
      { kind: "body", entityId: "wall-002" },
      { kind: "body", entityId: "wall-001" },
    ],
    entityIds: ["wall-002", "wall-001", "wall-003"],
  });
  // On wall-002 only.
  expect(hitTest(shapes, { x: 5, y: 0.1 }, SCALE).entityIds).toEqual(["wall-002", "wall-003"]);
});

test("bodies at the same height, as the polygons of the floor plan's cut: the first in the scene first", () => {
  // Two squares overlapping from x = 1 to 2, wall-002 first in the scene.
  const square = (entityId: string, x: number): HitBody => ({
    kind: "polygon",
    entityId,
    points: [
      [x, 0],
      [x + 2, 0],
      [x + 2, 2],
      [x, 2],
    ],
  });
  const shapes: HitShapes = { walls: [], bodies: [square("wall-002", 1), square("wall-001", 0)] };

  expect(hitTest(shapes, { x: 1.5, y: 1 }, SCALE).entityIds).toEqual(["wall-002", "wall-001"]);
  expect(hitTest(shapes, { x: 0.5, y: 1 }, SCALE).entityIds).toEqual(["wall-001"]);
  // On the edge of a polygon is on it; beside it not.
  expect(hitTest(shapes, { x: 3, y: 1 }, SCALE).entityIds).toEqual(["wall-002"]);
  expect(hitTest(shapes, { x: 3.01, y: 1 }, SCALE).entityIds).toEqual([]);
});

test("a copy lying exactly on its original, at the same height, comes first: the last in the scene lies on top", () => {
  // wall-001 and its copy wall-004 on the same axis, wall-004 later in the scene.
  const start = { x: 0, y: 0 };
  const end = { x: 4, y: 0 };
  const shapes: HitShapes = {
    walls: [mockSceneWall("wall-001", start, end), mockSceneWall("wall-004", start, end)],
    bodies: [
      meshBody(mockWallMesh("wall-001", start, end)),
      meshBody(mockWallMesh("wall-004", start, end)),
    ],
  };

  expect(hitTest(shapes, { x: 2, y: 0.05 }, SCALE).entityId).toBe("wall-004");
  expect(hitTest(shapes, { x: 2, y: 0.05 }, SCALE).entityIds).toEqual(["wall-004", "wall-001"]);
});

test("a polygon that is not convex, e.g. a slab: the notch is outside", () => {
  // An L from (0, 0) over (4, 0), (4, 2), (2, 2), (2, 4) to (0, 4): without the square from
  // (2, 2) to (4, 4).
  const slab: HitBody = {
    kind: "polygon",
    entityId: "slab-001",
    points: [
      [0, 0],
      [4, 0],
      [4, 2],
      [2, 2],
      [2, 4],
      [0, 4],
    ],
  };
  const shapes: HitShapes = { walls: [], bodies: [slab] };

  expect(hitTest(shapes, { x: 3, y: 1 }, SCALE).entityId).toBe("slab-001");
  expect(hitTest(shapes, { x: 1, y: 3 }, SCALE).entityId).toBe("slab-001");
  expect(hitTest(shapes, { x: 3, y: 3 }, SCALE).entityId).toBeNull();
});

test("the snap radius depends on the scale: the same point is beside an end point at 50 px per metre and on it at 100", () => {
  // (−0.1, 0): 0.1 m before the start point, 5 px at 50 px per metre, 10 px at 100, 2.5 px at 25.
  const at = (pixelsPerMetre: number) =>
    hitTest(oneWall(), { x: -0.1, y: 0 }, pixelsPerMetre).hotspots;
  expect(at(50)).toEqual([{ kind: "endpoint", entityId: "wall-001", end: "start" }]);
  expect(at(100)).toEqual([]);
  expect(at(25)).toEqual([{ kind: "endpoint", entityId: "wall-001", end: "start" }]);

  // 0.05 m outside a long edge of a wall 1 m thick: 2.5 px at 50 px per metre, 5 px at 100.
  expect(hitTest(oneWall(1), { x: 2, y: 0.55 }, 50).entityId).toBe("wall-001");
  expect(hitTest(oneWall(1), { x: 2, y: 0.55 }, 100).entityId).toBeNull();
  // 0.05 m beside the reference line: 2.5 px at 50 px per metre, 5 px at 100.
  expect(hitTest(oneWall(), { x: 2, y: 0.05 }, 50).hotspots[0]?.kind).toBe("referenceLine");
  expect(hitTest(oneWall(), { x: 2, y: 0.05 }, 100).hotspots).toEqual([body001]);
});

test("a rectangle names the bodies it touches and those it contains completely, in the order of the scene", () => {
  // wall-001 from (0, 0) to (4, 0), wall-002 from (2, 0) to (6, 0), wall-003 diagonally from
  // (−4, 2) to (2, 8): its bounding box reaches into the rectangles below, the wall itself not.
  const bodies = [
    meshBody(mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })),
    meshBody(mockWallMesh("wall-002", { x: 2, y: 0 }, { x: 6, y: 0 })),
    meshBody(mockWallMesh("wall-003", { x: -4, y: 2 }, { x: 2, y: 8 })),
  ];
  const p = (x: number, y: number) => ({ x, y });

  expect(hitInRectangle(bodies, [p(-1, -1), p(4.5, 1)])).toEqual({
    entityIds: ["wall-001", "wall-002"],
    containedEntityIds: ["wall-001"],
  });
  // Drawn from the other corner, around both walls: both contained.
  expect(hitInRectangle(bodies, [p(7, 1), p(-1, -1)])).toEqual({
    entityIds: ["wall-001", "wall-002"],
    containedEntityIds: ["wall-001", "wall-002"],
  });
  // Inside both walls, touching their edges from within: both touched, none complete.
  expect(hitInRectangle(bodies, [p(2.5, -0.05), p(3, 0.05)])).toEqual({
    entityIds: ["wall-001", "wall-002"],
    containedEntityIds: [],
  });
  // In the bounding box of wall-003 only.
  expect(hitInRectangle(bodies, [p(0, 2), p(1, 4)])).toEqual({
    entityIds: [],
    containedEntityIds: [],
  });
});

test("a rectangle and a polygon: inside it, across one of its edges, or on it", () => {
  const slab: HitBody = {
    kind: "polygon",
    entityId: "slab-001",
    points: [
      [0, 0],
      [4, 0],
      [4, 2],
      [2, 2],
      [2, 4],
      [0, 4],
    ],
  };
  const p = (x: number, y: number) => ({ x, y });
  const touched = (a: ProjectPoint, b: ProjectPoint) => hitInRectangle([slab], [a, b]).entityIds;

  // Within the slab, across its edge, meeting its corner, in its notch.
  expect(touched(p(1, 1), p(1.5, 1.5))).toEqual(["slab-001"]);
  expect(touched(p(3, 1), p(5, 1.5))).toEqual(["slab-001"]);
  expect(touched(p(4, 2), p(5, 3))).toEqual(["slab-001"]);
  expect(touched(p(2.5, 2.5), p(3.5, 3.5))).toEqual([]);
  expect(hitInRectangle([slab], [p(-1, -1), p(4, 4)]).containedEntityIds).toEqual(["slab-001"]);
  expect(hitInRectangle([slab], [p(-1, -1), p(3.9, 4)]).containedEntityIds).toEqual([]);
});

/** The hotspot of the reference line of `entityId` at the point (x, y) of its axis. */
function referenceLineAt(entityId: string, x: number, y: number) {
  return {
    kind: "referenceLine",
    entityId,
    point: { x: expect.closeTo(x, 9), y: expect.closeTo(y, 9) },
  };
}
