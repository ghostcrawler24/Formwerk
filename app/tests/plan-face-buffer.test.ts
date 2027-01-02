import { fireEvent } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { MockBackendClient } from "../src/backend/MockBackendClient";
import {
  Viewport,
  viewportContent,
  viewportDrawCount,
  type ViewportOptions,
  type ViewportPlanTriangles,
  type ViewportScene,
} from "../src/viewport";
import { polylineSegments } from "../src/viewport/PlanGeometry";
import { trianglesOf } from "../src/viewport/Triangulation";
import { viewportScene } from "../src/viewport/Viewport";
import { areaOfTriangles, backendTriangles, drawnFaces, drawnTriangles } from "./planAreas";
import { drawnPieces, planMesh, planMeshes } from "./planLines";
import { clientPoint } from "./planSupport";

// Cuts as always, and tells whether it was asked to.
vi.mock("../src/viewport/Triangulation", { spy: true });

/*
 * Hintergründe und Pick-Flächen eines Geschosses in Puffern, die Auswahl als Overlay (#663, Seam C):
 * Eine Änderung schreibt in jeder Rolle nur die Bereiche der betroffenen Bauteile, die Auswahl nur
 * ihren eigenen Index. Die Dreiecke kommen aus dem Backend.
 */

type Point = [number, number];

const opened: { viewport: Viewport; host: HTMLElement }[] = [];

afterEach(() => {
  for (const { viewport, host } of opened.splice(0)) {
    viewport.dispose();
    host.remove();
  }
  vi.restoreAllMocks();
});

/** A viewport of 800 × 600 px at 50 px per metre with `shown`. */
function openPlan(shown: ViewportScene, options: Partial<ViewportOptions> = {}) {
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = new Viewport(host, {
    renderer: "none",
    ...options,
  });
  opened.push({ viewport, host });
  viewport.setScene(shown);
  return { viewport, host, count: viewportDrawCount(host)! };
}

/** A component with one cut area on a background, its outline and a line along it. */
interface TestFace {
  readonly id: string;
  readonly points: Point[];
  readonly hatch?: string;
  /** The pen of its background, `null`: none. */
  readonly background?: number | null;
}

/** The rectangle of `width` × 0.4 m whose lower left corner is (x, y). */
const strip = (y: number, x = 0, width = 4): Point[] => [
  [x, y],
  [x + width, y],
  [x + width, y + 0.4],
  [x, y + 0.4],
];

function sceneOf(faces: readonly TestFace[]): ViewportScene {
  return {
    cutPolygons: faces.map(({ id, points, hatch = "solid", background = 3 }) => ({
      entityId: id,
      layers: [0],
      points,
      hatchPatternId: hatch,
      foregroundPen: 1,
      backgroundPen: background,
    })),
    outlines: faces.map(({ id, points }) => ({ entityId: id, points, pen: 1, kind: "cut" })),
    lines: faces.map(({ id, points }) => ({
      entityId: id,
      points: points.slice(0, 2),
      pen: 1,
      kind: "contour",
      layer: null,
    })),
    hatchPatterns: [{ id: "solid", kind: "solid", lines: [], scale: "paper", opacity: 60 }],
    pens: [
      { number: 1, color: "#101010", width: 0.5 },
      { number: 3, color: "#ffeedd", width: 0.1 },
      { number: 4, color: "#aabbcc", width: 0.1 },
    ],
    planKeys: faces.map((face) => ({ entityId: face.id, planKey: JSON.stringify(face) })),
  };
}

/** The lowest y of each triangle, to a hundredth. */
const bottomsOf = (
  triangles: readonly { readonly corners: readonly (readonly [number, number])[] }[],
) =>
  triangles.map(({ corners }) => Math.round(Math.min(...corners.map(([, y]) => y)) * 100) / 100);

test("the backgrounds are drawn under the fills in the order of the scene, in their pens", () => {
  const { host } = openPlan(
    sceneOf([
      { id: "b", points: strip(1), background: 4 },
      { id: "none", points: strip(2), background: null },
      { id: "a", points: strip(0) },
    ]),
  );

  const drawn = drawnFaces(host, "backgrounds");
  expect(bottomsOf(drawn)).toEqual([1, 1, 0, 0]);
  expect(drawn.map(({ color, opacity }) => [color, opacity])).toEqual([
    ["#aabbcc", 1],
    ["#aabbcc", 1],
    ["#ffeedd", 1],
    ["#ffeedd", 1],
  ]);
  const orderOf = (name: string) => planMesh(host, name).renderOrder;
  expect(orderOf("backgrounds")).toBeLessThan(orderOf("areas"));
  expect(orderOf("areas")).toBeLessThan(orderOf("lines"));
  expect(orderOf("lines")).toBeLessThan(orderOf("highlightedAreas"));
  expect(orderOf("highlightedAreas")).toBeLessThan(orderOf("highlightedLines"));
});

test("a changed, a new and a deleted component write only their own ranges, in every role", () => {
  const faces: TestFace[] = [0, 1, 2].map((y) => ({ id: `c-${y}`, points: strip(y) }));
  const { viewport, host, count } = openPlan(sceneOf(faces));
  viewport.setHighlighted(new Set(["c-0", "c-1", "c-2", "c-3"]));
  /** How many ranges were written since the last time in each buffer; built nothing. */
  const written = () => {
    const { background, fill, pick, line } = count.read().roles;
    const tallies = [background!, fill!, pick!, line!];
    expect(tallies.map(({ built }) => built)).toEqual([0, 0, 0, 0]);
    count.reset();
    return tallies.map((tally) => tally.written);
  };
  const order = () => {
    const [backgrounds, fills, picks] = [
      drawnFaces(host, "backgrounds"),
      drawnTriangles(host),
      drawnFaces(host, "highlightedAreas"),
    ].map(bottomsOf);
    expect(fills).toEqual(backgrounds);
    expect(picks).toEqual(backgrounds);
    return backgrounds.filter((_, index) => index % 2 === 0);
  };
  count.reset();

  const moved: TestFace = { id: "c-1", points: strip(1.5, 1) };
  viewport.setScene(sceneOf([faces[0], moved, faces[2]]));
  expect(written()).toEqual([1, 1, 1, 1]);
  expect(order()).toEqual([0, 1.5, 2]);

  const added: TestFace = { id: "c-3", points: strip(3) };
  viewport.setScene(sceneOf([added, faces[0], moved, faces[2]]));
  expect(written()).toEqual([1, 1, 1, 1]);
  expect(order()).toEqual([3, 0, 1.5, 2]);

  viewport.setScene(sceneOf([added, moved, faces[2]]));
  expect(written()).toEqual([0, 0, 0, 0]);
  expect(order()).toEqual([3, 1.5, 2]);

  // Another order alone is in the index.
  viewport.setScene(sceneOf([faces[2], moved, added]));
  expect(written()).toEqual([0, 0, 0, 0]);
  expect(order()).toEqual([2, 1.5, 3]);
});

test("a highlight has an index of its own: the buffers of the drawing and its index stay as they are", () => {
  const faces: TestFace[] = [0, 1, 2].map((y) => ({ id: `c-${y}`, points: strip(y) }));
  const { viewport, host, count } = openPlan(sceneOf(faces));
  const overlay = (name: string) => name.startsWith("highlighted");
  /** How often each buffer was to be loaded, and the index of each mesh of the drawing. */
  const loads = () =>
    planMeshes(host).map(({ name, geometry, visible }) => ({
      name,
      attributes: Object.values(geometry.attributes).map(({ version }) => version),
      ...(overlay(name) ? {} : { visible, index: geometry.index.version, ...geometry.drawRange }),
    }));
  const tinted = () => bottomsOf(drawnFaces(host, "highlightedAreas"));
  const before = loads();
  count.reset();
  const visible = planMeshes(host).filter((mesh) => mesh.visible);
  expect(visible.map(({ name }) => name)).toEqual(["backgrounds", "areas", "lines"]);

  viewport.setHighlighted(new Set(["c-2", "c-0"]));

  expect(tinted()).toEqual([0, 0, 2, 2]);
  expect(drawnFaces(host, "highlightedAreas")[0].opacity).toBe(0.4);
  expect(drawnPieces(host, "highlightedLines").map(({ from }) => from[1])).toEqual([0, 2]);
  expect(loads()).toEqual(before);

  viewport.setHighlighted(new Set(["c-1"]));
  expect(tinted()).toEqual([1, 1]);
  viewport.setHighlighted(new Set());
  expect(tinted()).toEqual([]);

  expect(loads()).toEqual(before);
  expect(count.read().sources.storey).toMatchObject({ built: 0, written: 0, painted: 0 });
});

type Pieces = readonly {
  readonly entityId: string;
  readonly points: readonly (readonly [number, number])[];
}[];

/** `scene` with the triangles of the backend for each component with a cut area or an outline. */
function withBackend(scene: ViewportScene) {
  const plans = new Map<string, ViewportPlanTriangles>();
  const planKeys = (scene.planKeys ?? []).map((key) => {
    const pointsIn = (pieces: Pieces = []) =>
      pieces.filter(({ entityId }) => entityId === key.entityId).map(({ points }) => points);
    const geometryKey = `geometry of ${key.planKey}`;
    plans.set(geometryKey, backendTriangles(pointsIn(scene.cutPolygons), pointsIn(scene.outlines)));
    return { ...key, geometryKey };
  });
  return { shown: { ...scene, planKeys }, planGeometryOf: (key: string) => plans.get(key) };
}

test("the triangles come from the backend, exact far from the project origin too, and none is cut here", () => {
  // Coordinates as of a national grid, where f32 knows only every 25 cm.
  const [x, y] = [2_600_123.4, 1_200_654.3];
  const cut = vi.mocked(trianglesOf).mockClear();
  const { shown, planGeometryOf } = withBackend(
    sceneOf([
      { id: "a", points: strip(y, x) },
      { id: "b", points: strip(y + 30.07, x + 40.03) },
    ]),
  );
  const { viewport, host } = openPlan(shown, { planGeometryOf });
  viewport.setHighlighted(new Set(["a", "b"]));

  expect(cut).not.toHaveBeenCalled();
  for (const drawn of [
    drawnFaces(host, "backgrounds"),
    drawnTriangles(host),
    drawnFaces(host, "highlightedAreas"),
  ]) {
    expect(drawn).toHaveLength(4);
    // Each rectangle along the diagonal of the backend, from its second corner to its fourth.
    [strip(y, x), strip(y + 30.07, x + 40.03)].forEach((points, face) => {
      for (const { corners } of drawn.slice(2 * face, 2 * face + 2)) {
        for (const at of [points[1], points[3]]) {
          const distances = corners.map(([left, bottom]) =>
            Math.hypot(left - at[0], bottom - at[1]),
          );
          expect(Math.min(...distances)).toBeLessThan(1e-5);
        }
      }
    });
  }
});

test("a cut area whose Hatch Pattern the scene lacks is not drawn, and those after it keep their triangles", () => {
  const { cutPolygons, ...scene } = sceneOf([{ id: "a", points: strip(0) }]);
  const [first] = cutPolygons!;
  const { shown, planGeometryOf } = withBackend({
    ...scene,
    cutPolygons: [
      { ...first, hatchPatternId: "unknown", points: strip(5) },
      { ...first, points: strip(6) },
    ],
  });
  const { host } = openPlan(shown, { planGeometryOf });

  expect(bottomsOf(drawnFaces(host, "backgrounds"))).toEqual([6, 6]);
  expect(bottomsOf(drawnTriangles(host))).toEqual([6, 6]);
});

test("triangles missing under a key are an error, not cut by the viewport, which knows no cut-outs", () => {
  const { shown } = withBackend(sceneOf([{ id: "a", points: strip(0) }]));
  const [{ geometryKey }] = shown.planKeys;
  const missing = `Zum Plan-Geometrie-Schlüssel „${geometryKey}“ fehlen Dreiecke.`;

  expect(() => openPlan(shown, { planGeometryOf: () => undefined })).toThrow(missing);
  // Those of the outline alone are not enough for the cut area.
  const outlineOnly = backendTriangles([], [strip(0)]);
  expect(() => openPlan(shown, { planGeometryOf: () => outlineOnly })).toThrow(missing);
});

test("the outlines the preview moves are exact far from the project origin, and follow the scene", () => {
  const [x, y] = [2_600_123.4, 1_200_654.3];
  const { viewport, host, count } = openPlan(
    sceneOf([
      { id: "a", points: strip(y, x) },
      { id: "b", points: strip(y + 2, x) },
    ]),
  );
  count.reset();
  const offset = { x: 1.25, y: -0.5 };
  viewport.setPreview([{ kind: "outlines", entityIds: ["b", "a"], offset }]);

  /** The first corner of each outline moved, in project coordinates. */
  const corners = () => {
    const scene = viewportScene(host)!;
    scene.updateMatrixWorld();
    const found: Point[] = [];
    scene.getObjectByName("preview")!.traverse((object) => {
      const { geometry } = object as unknown as {
        geometry?: { attributes: { position: { array: ArrayLike<number> } } };
      };
      if (geometry !== undefined) {
        const { elements } = object.matrixWorld;
        const { array } = geometry.attributes.position;
        found.push([array[0] + elements[12], array[1] + elements[13]]);
      }
    });
    return found;
  };
  const expected = (left: number, bottom: number) => [
    expect.closeTo(left + 1.25, 5),
    expect.closeTo(bottom - 0.5, 5),
  ];
  expect(corners()).toEqual([expected(x, y), expected(x, y + 2)]);
  // Moving on builds nothing: the outlines stay, only where they are drawn changes.
  expect(count.read().sources.preview.built).toBe(2);
  viewport.setPreview([{ kind: "outlines", entityIds: ["b", "a"], offset }]);
  expect(count.read().sources).toMatchObject({ preview: { built: 2 }, storey: { built: 0 } });

  viewport.setScene(sceneOf([{ id: "b", points: strip(y + 3.3, x) }]));
  expect(corners()).toEqual([expected(x, y + 3.3)]);
});

test("showing all and one component goes by the outlines, wherever they lie", () => {
  const { viewport, host } = openPlan(
    sceneOf([
      { id: "a", points: strip(0) },
      { id: "b", points: strip(9.6, 30, 10) },
    ]),
  );

  viewport.showAll();
  // From (0, 0) to (40, 10) in 800 × 600 px, filled to four fifths.
  expect(viewportContent(host)).toMatchObject({
    centre: { x: 20, y: expect.closeTo(5, 9) },
    pixelsPerMetre: 16,
  });

  viewport.reveal(["b", "unknown"]);
  expect(viewportContent(host)).toMatchObject({
    centre: { x: 35, y: expect.closeTo(9.8, 9) },
    pixelsPerMetre: 16,
  });
});

const FOLDER = "C:/Projekte/Musterhaus";

test("a stair is drawn with its lines, numbers and dot in the order of the scene, tinted and hit inside its outlines", async () => {
  const backend = new MockBackendClient({ folders: { [FOLDER]: { files: [] } } });
  await backend.createProject(FOLDER);
  await backend.changeStoreys([
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 2.8 },
    { id: null, name: "Obergeschoss", elevation: 2.8, height: 2.8 },
  ]);
  await backend.createStair({
    baseStorey: "storey-ground",
    topStorey: "storey-001",
    walkingLine: [
      [1, 2],
      [5.2, 2],
    ],
    parameters: [],
  });
  const state = await backend.projectState();
  if (state.status !== "ok") {
    throw new Error(state.error.message);
  }
  const [scene] = state.data.scenes;
  const { plans } = await backend.meshes(scene.planKeys!.map(({ geometryKey }) => geometryKey!));
  const cut = vi.mocked(trianglesOf).mockClear();
  const onPick = vi.fn();
  const { viewport, host } = openPlan(scene, { planGeometryOf: (key) => plans.get(key), onPick });
  viewport.setHighlighted(new Set(["stair-001"]));

  const numbers = scene.lines.filter(({ kind }) => kind === "symbol");
  expect(numbers.length).toBeGreaterThan(16);
  const pieces = scene.lines.flatMap(({ points }) => polylineSegments(points));
  const rounded = (values: readonly number[]) => values.map((value) => Math.round(value * 1e4) + 0);
  const ends = drawnPieces(host).map(({ from, to }) => rounded([...from, ...to]));
  expect(ends).toEqual(
    pieces.map((ends) => rounded(ends.flat())).filter(([x0, y0, x1, y1]) => x0 !== x1 || y0 !== y1),
  );
  expect(drawnPieces(host, "highlightedLines")).toHaveLength(ends.length);

  // The dot at the Antritt is its only cut area.
  expect(scene.cutPolygons).toHaveLength(1);
  expect(drawnTriangles(host)).toHaveLength(scene.cutPolygons[0].points.length - 2);
  // 16 risers and so 15 steps on 4.2 m, 1 m wide.
  expect(areaOfTriangles(drawnFaces(host, "highlightedAreas"))).toBeCloseTo(4.2, 4);
  expect(cut).not.toHaveBeenCalled();

  fireEvent.click(host, clientPoint(host, { x: 3, y: 2.3 }));
  fireEvent.click(host, clientPoint(host, { x: 3, y: 3.3 }));
  expect(onPick.mock.calls.map(([entityId]) => entityId as unknown)).toEqual(["stair-001", null]);
});
