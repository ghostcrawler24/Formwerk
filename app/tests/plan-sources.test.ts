import { afterEach, beforeEach, expect, test, vi } from "vitest";

import {
  Viewport,
  viewportContent,
  viewportDrawCount,
  type ViewportComparison,
  type ViewportMarks,
  type ViewportPlanTriangles,
  type ViewportScene,
} from "../src/viewport";
import { trianglesOf } from "../src/viewport/Triangulation";
import { areaOfTriangles, backendTriangles, drawnFaces } from "./planAreas";
import { drawnSources, drawnPieces, planMesh, planMeshes, planOrigin, type PlanSourceName } from "./planLines";

vi.mock("../src/viewport/Triangulation", { spy: true });

/*
 * Vergleich, Merge, Unterlage, überlagerte Branches und KI-Vorschau im Grundriss (#664, Seam C):
 * Jede Quelle zeichnet die Umrisse ihrer Bauteile aus einem eigenen Puffer der Linien und, wo sie
 * füllt, aus einem der Flächen mit den Dreiecken des Backends. Alle zählen vom selben Ursprung aus
 * wie das Geschoss, das davon unberührt bleibt.
 */

type Point = [number, number];

const COLOURS = { unchanged: "#888888", deleted: "#aa0000", added: "#00aa00", changed: "#0000aa" };

/** Swiss coordinates: f32 alone is 0.25 m wrong there. */
const FAR: Point = [2_600_123.4, 1_200_654.3];

const opened: { viewport: Viewport; host: HTMLElement }[] = [];
/** The triangles the backend gave, by Plan-Geometrie-Schlüssel. */
const triangles = new Map<string, ViewportPlanTriangles>();

beforeEach(() => {
  vi.mocked(trianglesOf).mockClear();
});

afterEach(() => {
  for (const { viewport, host } of opened.splice(0)) {
    viewport.dispose();
    host.remove();
  }
  triangles.clear();
});

/** A viewport of 800 × 600 px at 50 px per metre, and what it counts. */
function openPlan() {
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = new Viewport(host, {
    renderer: "none",
    planGeometryOf: (geometryKey) => triangles.get(geometryKey),
  });
  opened.push({ viewport, host });
  return { viewport, host, count: viewportDrawCount(host)! };
}

/** A rectangle of 4 m by 0.4 m with its lower left corner at (x, y). */
const rectangle = ([x, y]: Point): Point[] => [
  [x, y],
  [x + 4, y],
  [x + 4, y + 0.4],
  [x, y + 0.4],
];

/** The floor plan of walls that lie at `places` by their IDs, with the triangles of the backend. */
function planOf(places: Readonly<Record<string, Point>>) {
  const walls = Object.entries(places).map(([entityId, at]) => ({
    entityId,
    points: rectangle(at),
    geometryKey: `${entityId} ${at.join()}`,
  }));
  for (const { points, geometryKey } of walls) {
    triangles.set(geometryKey, backendTriangles([], [points]));
  }
  return {
    outlines: walls.map(({ entityId, points }) => ({
      entityId,
      points,
      pen: 1,
      kind: "cut" as const,
    })),
    planKeys: walls.map(({ entityId, geometryKey }) => ({
      entityId,
      geometryKey,
      planKey: `plan ${geometryKey}`,
    })),
  } satisfies ViewportScene;
}

/** `count` walls, twenty in a row. */
const manyWalls = (count: number) =>
  planOf(
    Object.fromEntries(
      Array.from({ length: count }, (_, index) => [
        `wall-${index}`,
        [(index % 20) * 5, Math.floor(index / 20)] satisfies Point,
      ]),
    ),
  );

/** The colour, opacity and dashes of all pieces `source` draws, each look once. */
const lineLooks = (host: Element, source: PlanSourceName) => [
  ...new Set(
    drawnPieces(host, "lines", source).map(({ color, opacity, penWidth, pattern }) =>
      [
        color,
        opacity.toFixed(2),
        penWidth,
        pattern?.map((length) => length.toFixed(2)).join(" ") ?? "solid",
      ].join(", "),
    ),
  ),
];

const fillLooks = (host: Element, source: PlanSourceName) => [
  ...new Set(
    drawnFaces(host, "fills", source).map(({ color, opacity }) => `${color}, ${opacity.toFixed(2)}`),
  ),
];

/** The least x and y of all lines `source` draws. */
const cornerOf = (host: Element, source: PlanSourceName): Point => {
  const points = drawnPieces(host, "lines", source).flatMap(({ from, to }) => [from, to]);
  return [Math.min(...points.map(([x]) => x)), Math.min(...points.map(([, y]) => y))];
};

const comparisonOf = (
  base: ReturnType<typeof planOf>,
  marks: ViewportComparison["marks"],
  changedAsOverlay = true,
): ViewportComparison => ({
  colours: COLOURS,
  changedAsOverlay,
  marks,
  baseOutlines: base.outlines,
  basePlanKeys: base.planKeys,
});

const marksOf = (
  { outlines, planKeys }: ReturnType<typeof planOf>,
  marks: ViewportMarks["marks"],
): ViewportMarks => ({ colours: COLOURS, marks, outlines, planKeys });

test("the underlay and the overlaid branches take one draw call each, however many components they have", () => {
  const callsOf = (size: number) => {
    const { viewport, count } = openPlan();
    const plan = manyWalls(size);
    viewport.setScene(plan);
    viewport.setUnderlay(plan);
    viewport.setOverlays([
      { id: "variant", colour: "#ff0000", ...plan },
      { id: "sketch", colour: "#00ff00", ...plan },
    ]);
    const { storey, underlay, overlays } = count.read().sources;
    return [storey.calls, underlay.calls, overlays.calls];
  };

  expect(callsOf(4)).toEqual([1, 1, 1]);
  expect(callsOf(400)).toEqual([1, 1, 1]);
});

test("a comparison, marks and the preview of the AI take as many draw calls for 400 components as for 4", () => {
  const callsOf = (size: number) => {
    const { viewport, count } = openPlan();
    const plan = manyWalls(size);
    const ids = plan.outlines.map(({ entityId }) => entityId);
    viewport.setScene(plan);
    viewport.setComparison(
      comparisonOf(plan, ids.map((entityId) => ({ entityId, change: "deleted" }))),
    );
    viewport.setMarks(
      marksOf(plan, ids.map((entityId) => ({ entityId, change: "created", confirmed: false }))),
    );
    viewport.setProposed({
      ...plan,
      meshes: ids.map((entityId) => ({ entityId, meshKey: entityId, proposed: "created" })),
    });
    const { comparison, marks, proposed } = count.read().sources;
    return [comparison.calls, marks.calls, proposed.calls];
  };

  expect(callsOf(4)).toEqual([2, 2, 1]);
  expect(callsOf(400)).toEqual([2, 2, 1]);
});

test("switching the comparison on and off builds and writes nothing of the storey", () => {
  const { viewport, count } = openPlan();
  viewport.setScene(manyWalls(20));
  count.reset();

  const comparison = comparisonOf(planOf({ gone: [0, 5], "wall-1": [1, 1] }), [
    { entityId: "gone", change: "deleted" },
    { entityId: "wall-1", change: "changed" },
  ]);
  viewport.setComparison(comparison);
  viewport.setComparison(null);
  viewport.setComparison(comparison);

  const { storey, comparison: base } = count.read().sources;
  expect(storey).toMatchObject({ built: 0, written: 0 });
  // Once, not again when it is switched on again: a buffer of lines and one of fills.
  expect(base).toMatchObject({ built: 2, written: 3, painted: 0 });
});

test("what was deleted is filled with the triangles of the backend, the old state of what was changed has lines alone, exact far from the origin", () => {
  const { viewport, host } = openPlan();
  const [x, y] = FAR;
  const base = planOf({ gone: [x, y], moved: [x, y + 2] });
  viewport.setScene(planOf({ moved: [x, y + 3] }));
  vi.mocked(trianglesOf).mockClear();

  viewport.setComparison(
    comparisonOf(base, [
      { entityId: "gone", change: "deleted" },
      { entityId: "moved", change: "changed" },
    ]),
  );

  expect(trianglesOf).not.toHaveBeenCalled();
  expect(viewportContent(host)?.comparison).toMatchObject({
    fromBase: ["gone", "moved"],
    baseColour: "#aa0000",
  });
  expect(fillLooks(host, "comparison")).toEqual(["#aa0000, 0.25"]);
  expect(lineLooks(host, "comparison")).toEqual(["#aa0000, 1.00, 0, solid"]);
  const fill = drawnFaces(host, "fills", "comparison");
  expect(areaOfTriangles(fill)).toBeCloseTo(1.6, 4);
  const corners = fill.flatMap(({ corners }) => corners);
  expect(Math.min(...corners.map(([left]) => left))).toBeCloseTo(x, 4);
  expect(Math.max(...corners.map(([, top]) => top))).toBeCloseTo(y + 0.4, 4);
  expect(drawnPieces(host, "lines", "comparison")).toHaveLength(8);
  expect(planOrigin(host, "comparison")).toEqual(planOrigin(host));

  // Not overlaid, a changed one is drawn in its new state alone (#394).
  viewport.setComparison(
    comparisonOf(base, [{ entityId: "moved", change: "changed" }], false),
  );
  expect(viewportContent(host)?.comparison?.fromBase).toEqual([]);
  expect(drawnPieces(host, "lines", "comparison")).toEqual([]);
});

test("the second outline of a deleted component, e.g. of a stair, is filled with its own triangles", () => {
  const { viewport, host } = openPlan();
  viewport.setScene(planOf({ wall: [0, 0] }));
  const rings = [rectangle([0, 2]), rectangle([10, 2])];
  triangles.set("stair", backendTriangles([], rings));

  viewport.setComparison({
    colours: COLOURS,
    changedAsOverlay: true,
    marks: [{ entityId: "stair", change: "deleted" }],
    baseOutlines: rings.map((points) => ({ entityId: "stair", points })),
    basePlanKeys: [{ entityId: "stair", planKey: "stair", geometryKey: "stair" }],
  });

  const lefts = drawnFaces(host, "fills", "comparison").map(({ corners }) =>
    Math.min(...corners.map(([x]) => x)),
  );
  expect(lefts).toEqual([0, 0, 10, 10]);
  expect(viewportContent(host)?.comparison?.fromBase).toEqual(["stair"]);
});

test("the marks of a merge: created and updated ones filled with the triangles of the backend, a deleted one dashed, confirmed ones as unchanged", () => {
  const { viewport, host } = openPlan();
  const [x, y] = FAR;
  const plan = planOf({ new: [x, y], other: [x, y + 1], gone: [x, y + 2], sure: [x, y + 3] });
  viewport.setScene(plan);
  vi.mocked(trianglesOf).mockClear();

  viewport.setMarks(
    marksOf(plan, [
      { entityId: "new", change: "created", confirmed: false },
      { entityId: "other", change: "updated", confirmed: false },
      { entityId: "gone", change: "deleted", confirmed: false },
      { entityId: "sure", change: "deleted", confirmed: true },
      { entityId: "elsewhere", change: "created", confirmed: false },
    ]),
  );

  expect(trianglesOf).not.toHaveBeenCalled();
  expect(fillLooks(host, "marks")).toEqual(["#00aa00, 0.35", "#0000aa, 0.35"]);
  expect(areaOfTriangles(drawnFaces(host, "fills", "marks"))).toBeCloseTo(3.2, 4);
  // 0.15 m of dash and 0.1 m of gap, in metres of the model.
  expect(lineLooks(host, "marks")).toEqual([
    "#00aa00, 1.00, 0, solid",
    "#0000aa, 1.00, 0, solid",
    "#aa0000, 1.00, 0, 0.00 0.25 0.00 0.15",
    "#888888, 1.00, 0, 0.00 0.25 0.00 0.15",
  ]);
  expect(
    viewportContent(host)?.marks.map(({ entityId, colour, dashed }) => [entityId, colour, dashed]),
  ).toEqual([
    ["new", "#00aa00", false],
    ["other", "#0000aa", false],
    ["gone", "#aa0000", true],
    ["sure", "#888888", true],
    ["elsewhere", null, false],
  ]);
});

test("the preview of the AI draws lines alone, those of what it deletes dashed and pale", () => {
  const { viewport, host } = openPlan();
  viewport.setScene(planOf({ wall: [0, 0] }));
  const plan = planOf({ new: [0, 1], gone: [0, 2], untouched: [0, 3] });

  viewport.setProposed({
    ...plan,
    meshes: [],
    walls: [
      { entityId: "new", proposed: "created" },
      { entityId: "gone", proposed: "deleted" },
      { entityId: "untouched" },
    ],
  });

  expect(lineLooks(host, "proposed")).toEqual([
    "#0a84ff, 1.00, 0, solid",
    "#86868b, 0.70, 0, 0.00 0.25 0.00 0.15",
  ]);
  expect(drawnFaces(host, "fills", "proposed")).toEqual([]);
});

test("the underlay is pale and an overlaid branch in its colour, each under the scene and exact far from the origin", () => {
  const { viewport, host } = openPlan();
  host.style.setProperty("--branch-1", "#cc5500");
  const [x, y] = FAR;
  viewport.setScene(planOf({ wall: [x, y] }));

  viewport.setUnderlay(planOf({ below: [x + 0.3, y + 1.7] }));
  viewport.setOverlays([
    { id: "variant", colour: "var(--branch-1)", ...planOf({ wall: [x + 1.1, y] }) },
    { id: "sketch", colour: "#00ff00", ...planOf({ wall: [x + 2.2, y] }) },
  ]);

  expect(lineLooks(host, "underlay")).toEqual(["#86868b, 0.50, 0, solid"]);
  expect(lineLooks(host, "overlays")).toEqual([
    "#cc5500, 0.85, 0, solid",
    "#00ff00, 0.85, 0, solid",
  ]);
  const orders = (["underlay", "overlays", "planBuffers"] as const).map(
    (source) => planMesh(host, "lines", source).renderOrder,
  );
  expect(orders).toEqual([-0.5, -0.4, 0.75]);
  const [left, bottom] = cornerOf(host, "underlay");
  expect(left).toBeCloseTo(x + 0.3, 4);
  expect(bottom).toBeCloseTo(y + 1.7, 4);
  expect(cornerOf(host, "overlays")[0]).toBeCloseTo(x + 1.1, 4);
  expect(viewportContent(host)?.overlays).toEqual([
    { id: "variant", colour: "var(--branch-1)", entityIds: ["wall"] },
    { id: "sketch", colour: "#00ff00", entityIds: ["wall"] },
  ]);
});

test("the preview of the AI, marks and a comparison lie over the scene and its highlight, each with its lines over its fills", () => {
  const { viewport, host } = openPlan();
  const plan = planOf({ wall: [0, 0] });
  viewport.setComparison(comparisonOf(plan, [{ entityId: "wall", change: "deleted" }]));
  viewport.setMarks(marksOf(plan, [{ entityId: "wall", change: "created", confirmed: false }]));
  viewport.setProposed({ ...plan, meshes: [], walls: [{ entityId: "wall", proposed: "created" }] });
  viewport.setUnderlay(plan);
  viewport.setOverlays([{ id: "variant", colour: "#ff0000", ...plan }]);
  viewport.setScene(plan);
  viewport.setHighlighted(new Set(["wall"]));

  const order = drawnSources(host);

  const ofScene = order.filter((name) => name.startsWith("planBuffers"));
  expect(ofScene).toEqual(
    expect.arrayContaining(["planBuffers lines", "planBuffers highlightedLines"]),
  );
  expect(order).toEqual([
    "underlay lines",
    "overlays lines",
    ...ofScene,
    "proposed lines",
    "marks fills",
    "marks lines",
    "comparison fills",
    "comparison lines",
  ]);
});

test("the underlay and an overlaid branch write only the components that are new", () => {
  const { viewport, count } = openPlan();
  const before = planOf({ one: [0, 0], two: [0, 1], three: [0, 2] });
  const after = planOf({ three: [0, 2], one: [1, 0] });
  viewport.setScene(before);
  viewport.setUnderlay(before);
  viewport.setOverlays([{ id: "variant", colour: "#ff0000", ...before }]);
  count.reset();

  viewport.setUnderlay(after);
  viewport.setOverlays([
    { id: "sketch", colour: "#00ff00", ...before },
    { id: "variant", colour: "#ff0000", ...after },
  ]);

  const { storey, underlay, overlays } = count.read().sources;
  expect(storey).toMatchObject({ built: 0, written: 0, painted: 0 });
  expect(underlay).toMatchObject({ built: 0, written: 1, painted: 0 });
  expect(overlays).toMatchObject({ built: 0, written: 4, painted: 0 });
});

test("where the scene moves far away, everything else moves to the new origin with it", () => {
  const { viewport, host } = openPlan();
  const [x, y] = FAR;
  const other = planOf({ other: [x + 0.7, y] });
  viewport.setScene(planOf({ wall: [0, 0] }));
  viewport.setUnderlay(other);
  viewport.setOverlays([{ id: "variant", colour: "#ff0000", ...other }]);
  viewport.setMarks(marksOf(other, [{ entityId: "other", change: "updated", confirmed: false }]));

  viewport.setScene(planOf({ wall: [x, y] }));

  for (const source of ["underlay", "overlays", "marks"] as const) {
    expect(planOrigin(host, source)).toEqual(planOrigin(host));
    expect(cornerOf(host, source)[0]).toBeCloseTo(x + 0.7, 4);
  }
  expect(areaOfTriangles(drawnFaces(host, "fills", "marks"))).toBeCloseTo(1.6, 4);
});

test("on an empty Storey what lies under it is exact far from the origin too", () => {
  const { viewport, host } = openPlan();
  viewport.setScene({ outlines: [] });

  viewport.setUnderlay(planOf({ below: FAR }));

  const [left, bottom] = cornerOf(host, "underlay");
  expect(left).toBeCloseTo(FAR[0], 4);
  expect(bottom).toBeCloseTo(FAR[1], 4);
});

/** Shows `plan` in everything beside the scene, or nothing with `null`. */
function showBeside(viewport: Viewport, plan: ReturnType<typeof planOf> | null) {
  const ids = plan?.outlines.map(({ entityId }) => entityId) ?? [];
  viewport.setUnderlay(plan);
  viewport.setOverlays(plan === null ? [] : [{ id: "variant", colour: "#ff0000", ...plan }]);
  viewport.setMarks(
    plan &&
      marksOf(plan, ids.map((entityId) => ({ entityId, change: "created", confirmed: false }))),
  );
  viewport.setComparison(
    plan && comparisonOf(plan, ids.map((entityId) => ({ entityId, change: "deleted" }))),
  );
  viewport.setProposed(
    plan && {
      ...plan,
      meshes: [],
      walls: ids.map((entityId) => ({ entityId, proposed: "created" })),
    },
  );
}

const BESIDE = ["underlay", "overlays", "marks", "comparison", "proposed"] as const;

test("switched off, each of them draws nothing; on again as it was, it builds and writes nothing", () => {
  const { viewport, host, count } = openPlan();
  const plan = planOf({ one: [0, 0], two: [0, 1] });
  viewport.setScene(plan);
  showBeside(viewport, plan);
  const drawn = BESIDE.map((source) => count.read().sources[source].calls);
  expect(drawn).toEqual([1, 1, 2, 2, 1]);
  count.reset();

  showBeside(viewport, null);

  const { sources } = count.read();
  expect(BESIDE.map((source) => sources[source].calls)).toEqual([0, 0, 0, 0, 0]);
  expect(viewportContent(host)).toMatchObject({
    underlayIds: [],
    overlays: [],
    marks: [],
    comparison: null,
    proposed: [],
  });

  showBeside(viewport, plan);

  const again = count.read().sources;
  for (const [index, source] of BESIDE.entries()) {
    expect(again[source], source).toMatchObject({
      calls: drawn[index],
      built: 0,
      written: 0,
      painted: 0,
    });
  }
  expect(viewportContent(host)?.comparison?.fromBase).toEqual(["one", "two"]);
});

test("switched on again with something else, each of them writes only what differs", () => {
  const { viewport, host, count } = openPlan();
  const plan = planOf({ one: [0, 0], two: [0, 1] });
  viewport.setScene(plan);
  showBeside(viewport, plan);
  showBeside(viewport, null);
  count.reset();

  showBeside(viewport, planOf({ two: [0, 1], three: [0, 2] }));

  const { sources } = count.read();
  // The one that is new, in the buffer of the lines and in that of the fills.
  expect(BESIDE.map((source) => sources[source].written)).toEqual([1, 1, 2, 2, 1]);
  expect(BESIDE.map((source) => sources[source].built)).toEqual([0, 0, 0, 0, 0]);
  expect(viewportContent(host)?.comparison?.fromBase).toEqual(["two", "three"]);
  expect(cornerOf(host, "comparison")).toEqual([0, 1]);
});

test("switched on again after the scene moved far away, each of them lies where it belongs", () => {
  const { viewport, host } = openPlan();
  const [x, y] = FAR;
  const other = planOf({ other: [x + 0.7, y] });
  viewport.setScene(planOf({ wall: [0, 0] }));
  showBeside(viewport, other);
  showBeside(viewport, null);

  viewport.setScene(planOf({ wall: [x, y] }));
  showBeside(viewport, other);

  for (const source of BESIDE) {
    expect(cornerOf(host, source)[0], source).toBeCloseTo(x + 0.7, 4);
  }
});

test("closed, the view frees all of them, those switched off too", () => {
  const { viewport, host } = openPlan();
  const plan = planOf({ one: [0, 0] });
  viewport.setScene(plan);
  showBeside(viewport, plan);
  const freed = vi.fn();
  const meshes = BESIDE.flatMap((source) => planMeshes(host, source).filter(({ visible }) => visible));
  expect(meshes).toHaveLength(7);
  for (const { geometry } of meshes) {
    geometry.addEventListener("dispose", freed);
  }

  showBeside(viewport, null);
  expect(freed).not.toHaveBeenCalled();
  viewport.dispose();

  expect(freed).toHaveBeenCalledTimes(7);
});
