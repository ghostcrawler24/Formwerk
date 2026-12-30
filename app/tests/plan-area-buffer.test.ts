import { fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { Viewport, viewportContent, viewportDrawCount, type ViewportScene } from "../src/viewport";
import {
  GLOBAL_HATCH_ORIENTATION,
  hatchSegments,
  type HatchOrientation,
} from "../src/viewport/PlanGeometry";
import { hatchOpacity } from "../src/viewport/plan2d/AreaMaterials";
import { areaMesh, drawnHatchLines, drawnTriangles, type DrawnTriangle } from "./planAreas";
import { lineMesh, planOrigin } from "./planLines";

/*
 * Alle Vollflächen und Schraffuren eines Geschosses in einem Puffer, die Linien der Schraffuren im
 * Shader (#661, Seam C). Was der Shader rechnet, führt Vitest nicht aus: Seine Formel steht in
 * TypeScript daneben und wird hier mit den Zahlen aus dem Puffer gegen die Linien gehalten, die der
 * Grundriss vorher schnitt.
 */

type Point = [number, number];
type Pattern = NonNullable<ViewportScene["hatchPatterns"]>[number];

const opened: { viewport: Viewport; host: HTMLElement }[] = [];

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  closeAll();
  vi.useRealTimers();
});

function closeAll() {
  for (const { viewport, host } of opened.splice(0)) {
    viewport.dispose();
    host.remove();
  }
}

/** A viewport of 800 × 600 px at 50 px per metre with `shown`. */
function openPlan(shown: ViewportScene) {
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = new Viewport(host, { renderer: "none", geometryOf: () => undefined });
  opened.push({ viewport, host });
  viewport.setScene(shown);
  return { viewport, host, count: viewportDrawCount(host)! };
}

/** A component with one cut area, its outline and a line along it. */
interface TestArea {
  readonly id: string;
  readonly points: Point[];
  readonly hatch?: string;
  readonly pen?: number;
  readonly orientation?: HatchOrientation;
}

/** The rectangle of 4 m × 0.4 m whose lower left corner is (x, y), or `width` wide. */
const strip = (y: number, x = 0, width = 4): Point[] => [
  [x, y],
  [x + width, y],
  [x + width, y + 0.4],
  [x, y + 0.4],
];

const PATTERNS: readonly Pattern[] = [
  { id: "solid", kind: "solid", lines: [], scale: "paper", opacity: 60 },
  {
    id: "paper",
    kind: "lines",
    lines: [
      { angle: 0, spacing: 2, offset: 0 },
      { angle: 90, spacing: 4, offset: 1 },
    ],
    scale: "paper",
    opacity: 100,
  },
  {
    id: "model",
    kind: "lines",
    lines: [{ angle: 0, spacing: 0.1, offset: 0 }],
    scale: "model",
    opacity: 80,
  },
];

function sceneOf(areas: readonly TestArea[], patterns = PATTERNS): ViewportScene {
  return {
    meshes: [],
    cutPolygons: areas.map(({ id, points, hatch = "paper", pen = 1, orientation }) => ({
      entityId: id,
      layers: [0],
      points,
      hatchPatternId: hatch,
      foregroundPen: pen,
      backgroundPen: null,
      ...(orientation === undefined ? {} : { hatchOrientation: orientation }),
    })),
    outlines: areas.map(({ id, points }) => ({ entityId: id, points, pen: 1, kind: "cut" })),
    lines: areas.map(({ id, points }) => ({
      entityId: id,
      points: points.slice(0, 2),
      pen: 1,
      kind: "contour",
      layer: null,
    })),
    hatchPatterns: patterns,
    pens: [
      { number: 1, color: "#101010", width: 0.5 },
      { number: 2, color: "#336699", width: 0.13 },
    ],
    planKeys: areas.map((area) => ({ entityId: area.id, planKey: JSON.stringify(area) })),
  };
}

/** The lowest y of each triangle drawn, to a hundredth. */
const bottoms = (host: Element) =>
  drawnTriangles(host).map(
    ({ corners }) => Math.round(Math.min(...corners.map(([, y]) => y)) * 100) / 100,
  );

test("all solid fills and hatches of a storey are one draw call", () => {
  const { count } = openPlan(
    sceneOf(
      Array.from({ length: 20 }, (_, y) => ({
        id: `c-${y}`,
        points: strip(y),
        hatch: ["solid", "paper", "model"][y % 3],
      })),
    ),
  );

  expect(count.read().roles.fill).toMatchObject({ parts: 1, calls: 1 });
});

test("another paper scale, zooming and thin lines neither build nor write a hatch", () => {
  const { viewport, host, count } = openPlan(
    sceneOf([
      { id: "a", points: strip(0) },
      { id: "b", points: strip(1), hatch: "model" },
    ]),
  );
  const uniform = (name: string) => areaMesh(host).material.uniforms[name].value;
  const spacings = () =>
    drawnTriangles(host).map(({ families }) =>
      families!.map(({ across: [x, y] }) => Math.round(1e6 / Math.hypot(x, y)) / 1e6),
    );
  const { position } = areaMesh(host).geometry.attributes;
  const before = Array.from(position.array);
  // Two triangles each; 2 and 4 mm at 1:100, 0.1 m in the model.
  expect(spacings()).toEqual([[0.2, 0.4], [0.2, 0.4], [0.1], [0.1]]);
  count.reset();

  viewport.setPaperScale(50);
  expect(spacings()).toEqual([[0.1, 0.2], [0.1, 0.2], [0.1], [0.1]]);
  expect(uniform("paper")).toBe(0.05);

  fireEvent.wheel(host, { deltaY: -100, clientX: 400, clientY: 300 });
  vi.advanceTimersToNextFrame();
  const { pixelsPerMetre } = viewportContent(host)!;
  expect(pixelsPerMetre).toBeGreaterThan(50);
  expect(uniform("pixel")).toBe(1 / pixelsPerMetre);

  viewport.setLineWeight("thin");
  expect(uniform("thin")).toBe(true);

  expect(count.read().sources.storey).toMatchObject({ built: 0, written: 0, painted: 0 });
  expect(Array.from(position.array)).toEqual(before);
});

test("a changed component writes its range alone, and stays in its place in the order", () => {
  const areas: TestArea[] = [0, 1, 2].map((y) => ({ id: `c-${y}`, points: strip(y) }));
  const { viewport, host, count } = openPlan(sceneOf(areas));
  const { position } = areaMesh(host).geometry.attributes;
  position.clearUpdateRanges();
  count.reset();

  viewport.setScene(sceneOf([areas[0], { id: "c-1", points: strip(1, 1) }, areas[2]]));
  expect(count.read().roles.fill).toMatchObject({ built: 0, written: 1, painted: 0 });
  // Four corners of three numbers each, after the four of the first component.
  expect(position.updateRanges).toEqual([{ start: 12, count: 12 }]);

  // One corner more does not fit its range any more.
  const grown: TestArea = { id: "c-1", points: [...strip(1), [-1, 1.2]] };
  viewport.setScene(sceneOf([areas[0], grown, areas[2]]));
  expect(count.read().roles.fill).toMatchObject({ built: 0, written: 2 });
  expect(bottoms(host)).toEqual([0, 0, 1, 1, 1, 2, 2].map((y) => expect.closeTo(y, 1)));

  viewport.setScene(sceneOf([areas[2], areas[0]]));
  expect(bottoms(host)).toEqual([2, 2, 0, 0]);
  expect(count.read().roles.fill).toMatchObject({ built: 0, written: 2 });
});

test("another colour writes the look of the areas it changes, not where they lie", () => {
  const { viewport, host, count } = openPlan(
    sceneOf([
      { id: "a", points: strip(0) },
      { id: "b", points: strip(1), hatch: "solid" },
    ]),
  );
  const colours = { unchanged: "#888888", deleted: "#aa0000", added: "#00aa00", changed: "#0000aa" };
  const looks = () => drawnTriangles(host).map(({ color, opacity }) => [color, opacity]);
  expect(looks()).toEqual([
    ["#101010", 1],
    ["#101010", 1],
    ["#101010", 0.6],
    ["#101010", 0.6],
  ]);
  count.reset();

  viewport.setComparison({
    colours,
    changedAsOverlay: true,
    marks: [{ entityId: "a", change: "added" }],
    baseMeshes: [],
    baseOutlines: [],
  });

  expect(looks()).toEqual([
    ["#00aa00", 1],
    ["#00aa00", 1],
    ["#888888", 0.6],
    ["#888888", 0.6],
  ]);
  expect(count.read().roles.fill).toMatchObject({ built: 0, written: 0, painted: 2 });
});

test("a concave area and one with a bridge to its hole are covered once, without a gap", () => {
  const concave: Point[] = [[0, 0], [4, 0], [4, 3], [2, 1], [0, 3]];
  // The hole from (2, 2) to (4, 4) hangs on the outline by two edges that lie on each other.
  const bridged: Point[] = [
    [0, 0], [6, 0], [6, 6], [0, 6], [0, 0],
    [2, 2], [2, 4], [4, 4], [4, 2], [2, 2],
  ];
  const { host } = openPlan(sceneOf([{ id: "a", points: concave }]));
  const covered = (of: Element, [x, y]: Point) =>
    drawnTriangles(of).filter(({ corners }) => isInside(corners, x, y)).length;
  const areaOf = (of: Element) =>
    drawnTriangles(of).reduce((sum, { corners: [a, b, c] }) => {
      const doubled = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
      return sum + Math.abs(doubled) / 2;
    }, 0);
  expect(areaOf(host)).toBeCloseTo(8, 6);
  expect([covered(host, [2, 2]), covered(host, [0.3, 2]), covered(host, [2, 0.5])]).toEqual([0, 1, 1]);

  const second = openPlan(sceneOf([{ id: "b", points: bridged, hatch: "solid" }])).host;
  expect(areaOf(second)).toBeCloseTo(32, 6);
  expect([covered(second, [3, 3.1]), covered(second, [1, 3]), covered(second, [5, 0.7])]).toEqual([0, 1, 1]);
});

function isInside(corners: DrawnTriangle["corners"], x: number, y: number): boolean {
  const sides = corners.map(([fromX, fromY], index) => {
    const [toX, toY] = corners[(index + 1) % 3];
    return (toX - fromX) * (y - fromY) - (toY - fromY) * (x - fromX);
  });
  return sides.every((side) => side > 0) || sides.every((side) => side < 0);
}

test("fills, hatches and lines count from one common origin, also when it moves", () => {
  const far = (x: number, y: number): TestArea[] => [{ id: "a", points: strip(y, x) }];
  // Coordinates as of a national grid, where f32 knows only every 25 cm.
  const [x, y] = [2_600_123.4, 1_200_654.3];
  const { viewport, host } = openPlan(sceneOf(far(x, y)));

  const expectLines = (left: number, bottom: number) => {
    const { position } = areaMesh(host).geometry.attributes;
    const [originX, originY] = planOrigin(host);
    expect(position.array[0] + originX).toBeCloseTo(left, 5);
    expect(position.array[1] + originY).toBeCloseTo(bottom, 5);
    expect(lineMesh(host).geometry.attributes.position.array[0]).toBe(position.array[0]);
    // Globally the lines at 0° lie on whole multiples of 0.2 m from the project origin, those at
    // 90° on 0.1 m to the left of each multiple of 0.4 m, whatever the storey counts from.
    for (const [[fromX, fromY], [toX, toY]] of drawnHatchLines(host, strip(bottom, left))) {
      const horizontal = Math.abs(toY - fromY) < 1e-3;
      const lines = horizontal ? fromY / 0.2 : (fromX + 0.1) / 0.4;
      expect(Math.abs(lines - Math.round(lines))).toBeLessThan(1e-3);
      expect(horizontal || Math.abs(toX - fromX) < 1e-3).toBe(true);
    }
    expect(drawnHatchLines(host, strip(bottom, left)).length).toBeGreaterThanOrEqual(11);
  };
  expectLines(x, y);

  viewport.setScene(sceneOf(far(1000.03, 5.07)));
  expectLines(1000.03, 5.07);
});

test("a pattern keeps its row while other patterns come and go", () => {
  const areas: TestArea[] = [{ id: "a", points: strip(0), hatch: "model" }];
  const { viewport, host, count } = openPlan(sceneOf(areas));
  const [{ families }] = drawnTriangles(host);
  count.reset();

  viewport.setScene(
    sceneOf(
      [{ id: "b", points: strip(1), hatch: "paper" }, areas[0]],
      [{ ...PATTERNS[2] }, PATTERNS[1], PATTERNS[0]],
    ),
  );

  expect(drawnTriangles(host).at(-1)!.families).toEqual(families);
  expect(count.read().roles.fill).toMatchObject({ built: 0, written: 1, painted: 0 });
});

/** A fixed sequence of numbers from 0 to below 1. */
function randomFrom(seed: number): () => number {
  let state = seed;
  return () => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 8) / 2 ** 24;
  };
}

/** How many of `lines`, drawn `width` wide, cover the point (x, y). */
const layersOver = (lines: ReturnType<typeof hatchSegments>, x: number, y: number, width: number) =>
  lines.filter(([[fromX, fromY], [toX, toY]]) => {
    const across = (toX - fromX) * (y - fromY) - (toY - fromY) * (x - fromX);
    return Math.abs(across) / Math.hypot(toX - fromX, toY - fromY) <= width / 2;
  }).length;

test.each([
  ["near the project origin", 0],
  ["far from it", 2_600_000],
])("the shader draws the hatch lines that were cut before, %s", (_, distance) => {
  const random = randomFrom(5);
  const between = (least: number, most: number) => least + random() * (most - least);
  let compared = 0;
  for (let round = 0; round < 60; round += 1) {
    const start: Point = [distance + between(-30, 30), distance / 2 + between(-30, 30)];
    // Large enough that the lines beside a point inside end far from it.
    const points: Point[] = [[-3, -3], [5, -4], [4, 3], [-4, 4]].map(([x, y]) => [
      start[0] + x,
      start[1] + y,
    ]);
    const turned = random() * 2 * Math.PI;
    const skewed = turned + between(0.5, 2.5);
    const orientation: HatchOrientation | undefined = [
      undefined,
      GLOBAL_HATCH_ORIENTATION,
      {
        origin: start,
        xAxis: [Math.cos(turned), Math.sin(turned)] as const,
        yAxis: [-Math.sin(turned), Math.cos(turned)] as const,
      },
      {
        origin: [start[0] + 1, start[1] - 2] as const,
        xAxis: [Math.cos(turned) * 1.5, Math.sin(turned) * 1.5] as const,
        yAxis: [Math.cos(skewed), Math.sin(skewed)] as const,
      },
    ][round % 4];
    const paper = random() < 0.5;
    const pattern: Pattern = {
      id: "random",
      kind: "lines",
      lines: Array.from({ length: 1 + Math.floor(random() * 3) }, () => ({
        angle: between(-180, 360),
        // From far denser than the lines are wide to a few in the area.
        spacing: 10 ** between(-2.5, -0.3) * (paper ? 10 : 1),
        offset: between(-1, 1) * (paper ? 10 : 1),
      })),
      scale: paper ? "paper" : "model",
      opacity: 40,
    };
    const { host } = openPlan(sceneOf([{ id: "a", points, hatch: "random", orientation }], [pattern]));
    const [triangle] = drawnTriangles(host);
    const { corners, hatch, axes, families } = triangle;
    const width = between(0.005, 0.1);
    // Lengths on paper at 1:100.
    const unit = paper ? 0.1 : 1;
    const cut = pattern.lines.map(({ angle, spacing, offset }) =>
      hatchSegments(points, angle, spacing * unit, offset * unit, orientation),
    );

    for (let probe = 0; probe < 40; probe += 1) {
      const [x, y]: Point = [start[0] + between(-1, 1), start[1] + between(-1, 1)];
      const layers = (by: number) =>
        cut.reduce((sum, lines) => sum + layersOver(lines, x, y, width + by), 0);
      // At the very edge of a line either is right.
      if (layers(-4e-4) !== layers(4e-4)) {
        continue;
      }
      const [dx, dy] = [x - corners[0][0], y - corners[0][1]];
      const at: Point = [
        hatch[0][0] + axes[0] * dx + axes[2] * dy,
        hatch[0][1] + axes[1] * dx + axes[3] * dy,
      ];
      const opacity = hatchOpacity(at, axes, families!, { width, pixel: 0, opacity: 0.4 });
      expect(opacity, `round ${round}`).toBeCloseTo(1 - 0.6 ** layers(0), 6);
      compared += 1;
    }
    closeAll();
  }
  expect(compared).toBeGreaterThan(1200);
});

test("a pixel shows the share its four samples see, however dense the lines are", () => {
  // Lines along x on whole multiples of the spacing.
  const at = (y: number, spacing: number, width: number, opacity = 1) =>
    hatchOpacity([0, y], [1, 0, 0, 1], [{ across: [0, 1 / spacing], shift: 0 }], {
      width,
      pixel: 1,
      opacity,
    });
  // Samples 3/8 and 1/8 px below and above the middle of the pixel.
  expect(at(0, 10, 1)).toBe(1);
  expect(at(0.5, 10, 1)).toBe(0.5);
  expect(at(0.75, 10, 1)).toBe(0.25);
  expect(at(5, 10, 1)).toBe(0);
  // A line of 1 px every half pixel covers everything twice, and is not drawn paler (#182).
  expect(at(0.1, 0.5, 1)).toBe(1);
  expect(at(0.1, 0.5, 1, 0.5)).toBe(0.75);
  // Two families cover twice where they cross.
  const across = [{ across: [0, 0.1] as Point, shift: 0 }, { across: [0.1, 0] as Point, shift: 0 }];
  expect(hatchOpacity([0, 0], [1, 0, 0, 1], across, { width: 1, pixel: 1, opacity: 0.5 })).toBe(0.75);
  // A pattern without lines draws nothing.
  expect(hatchOpacity([0, 0], [1, 0, 0, 1], [], { width: 1, pixel: 1, opacity: 1 })).toBe(0);
});

test("a hatch on axes that lie on one line draws nothing, a solid fill there does", () => {
  const flat: HatchOrientation = { origin: [0, 0], xAxis: [1, 1], yAxis: [2, 2] };
  const { host } = openPlan(
    sceneOf([
      { id: "a", points: strip(0), orientation: flat },
      { id: "b", points: strip(1), hatch: "solid", orientation: flat },
    ]),
  );
  expect(bottoms(host)).toEqual([1, 1]);
});
