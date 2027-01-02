import { afterEach, expect, test } from "vitest";

import { mockSceneWall, mockWallMesh } from "../src/backend/MockBackendClient";
import {
  Viewport,
  viewportContent,
  type ViewportOptions,
  type ViewportScene,
} from "../src/viewport";
import { showingMocks } from "./meshSupport";

/*
 * The colours of components at Seam C, in the data of the viewport: a scene with
 * `appearances` (the Pen Set „Umbau“, #327, the Umbau-Filter, #587, and the Override-Regeln,
 * #590) draws the contour, the lines and the foreground of the hatch of each component it names
 * in that colour instead of in its pens, and fills its areas.
 */

const opened: { viewport: Viewport; host: HTMLElement }[] = [];

afterEach(() => {
  for (const { viewport, host } of opened.splice(0)) {
    viewport.dispose();
    host.remove();
  }
});

function openViewport(options: Omit<ViewportOptions, "renderer" | "geometryOf"> = {}): {
  viewport: Viewport;
  host: HTMLElement;
} {
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = showingMocks(
    (geometryOf) => new Viewport(host, { ...options, renderer: "none", geometryOf }),
  );
  opened.push({ viewport, host });
  return { viewport, host };
}

/** The rectangle along x from 0 to 4 between `bottom` and `top`. */
function strip(bottom: number, top: number): [number, number][] {
  return [
    [0, bottom],
    [4, bottom],
    [4, top],
    [0, top],
  ];
}

/** Three walls, each cut with lines on a white background and outlined in pen 3 (0.25 mm). */
const scene: ViewportScene = {
  meshes: [0, 1, 2].map((index) =>
    mockWallMesh(`wall-00${index + 1}`, { x: 0, y: index }, { x: 4, y: index }),
  ),
  walls: [0, 1, 2].map((index) =>
    mockSceneWall(`wall-00${index + 1}`, { x: 0, y: index }, { x: 4, y: index }),
  ),
  cutPolygons: [0, 1, 2].map((index) => ({
    entityId: `wall-00${index + 1}`,
    layers: [0],
    points: strip(index - 0.1, index + 0.1),
    hatchPatternId: "hatch-lines",
    foregroundPen: 1,
    backgroundPen: 9,
  })),
  outlines: [0, 1, 2].map((index) => ({
    entityId: `wall-00${index + 1}`,
    points: strip(index - 0.1, index + 0.1),
    pen: 3,
    kind: "cut" as const,
  })),
  hatchPatterns: [
    {
      id: "hatch-lines",
      kind: "lines",
      lines: [{ angle: 0, spacing: 0.1, offset: 0 }],
      scale: "model",
      opacity: 100,
    },
  ],
  pens: [
    { number: 1, color: "#000000", width: 0.13 },
    { number: 3, color: "#336699", width: 0.25 },
    { number: 9, color: "#ffffff", width: 0.1 },
  ],
};

const APPEARANCES = [
  { entityId: "wall-001", color: "#ff0000" },
  { entityId: "wall-002", color: "#ffcc00" },
  { entityId: "wall-003", color: "#000000" },
];

test("a scene without appearances draws every component in its pens", () => {
  const { viewport, host } = openViewport();

  viewport.setScene(scene);

  const plan = viewportContent(host)!.plan!;
  expect(plan.lines.map((line) => line.color)).toEqual(["#336699", "#336699", "#336699"]);
  expect(plan.areas.map((area) => area.foreground)).toEqual(["#000000", "#000000", "#000000"]);
});

test("with appearances the contour, the lines and the foreground of the hatch take the colour of the component; widths and backgrounds stay those of the pens", () => {
  const { viewport, host } = openViewport();

  viewport.setScene({ ...scene, appearances: APPEARANCES });

  const plan = viewportContent(host)!.plan!;
  expect(plan.lines).toEqual([
    { entityId: "wall-001", kind: "cut", color: "#ff0000", width: 0.025 },
    { entityId: "wall-002", kind: "cut", color: "#ffcc00", width: 0.025 },
    { entityId: "wall-003", kind: "cut", color: "#000000", width: 0.025 },
  ]);
  expect(plan.areas.map(({ entityId, foreground, background, width }) => [
    entityId,
    foreground,
    background,
    width,
  ])).toEqual([
    ["wall-001", "#ff0000", "#ffffff", 1 / 50],
    ["wall-002", "#ffcc00", "#ffffff", 1 / 50],
    ["wall-003", "#000000", "#ffffff", 1 / 50],
  ]);
});

test("a component without appearance keeps its pens, and a scene drawn again without appearances returns to them", () => {
  const { viewport, host } = openViewport();

  viewport.setScene({ ...scene, appearances: APPEARANCES.slice(1) });

  expect(viewportContent(host)!.plan!.lines.map((line) => line.color)).toEqual([
    "#336699",
    "#ffcc00",
    "#000000",
  ]);

  viewport.setScene(scene);

  expect(viewportContent(host)!.plan!.lines.map((line) => line.color)).toEqual([
    "#336699",
    "#336699",
    "#336699",
  ]);
});

test("a fill takes the place of the hatch and its background, also where the pattern is missing", () => {
  const { viewport, host } = openViewport();
  const filled = [
    { entityId: "wall-001", color: "#ff0000", fill: "#222222" },
    { entityId: "wall-002", fill: "#dddddd" },
  ];

  viewport.setScene({ ...scene, appearances: filled });

  const areasOf = () =>
    viewportContent(host)!.plan!.areas.map(({ entityId, foreground, background, segments, width }) => [
      entityId,
      foreground,
      background,
      segments > 0,
      width === null,
    ]);
  expect(areasOf()).toEqual([
    ["wall-001", "#222222", null, false, true],
    ["wall-002", "#dddddd", null, false, true],
    ["wall-003", "#000000", "#ffffff", true, false],
  ]);
  // Only the areas: the lines keep the colour of the component or of its pens.
  expect(viewportContent(host)!.plan!.lines.map((line) => line.color)).toEqual([
    "#ff0000",
    "#336699",
    "#336699",
  ]);

  // Modellansichtsoptionen without hatches (#588) send no pattern; the fill stays.
  viewport.setScene({ ...scene, hatchPatterns: [], appearances: filled });

  expect(areasOf().map(([entityId, foreground]) => [entityId, foreground])).toEqual([
    ["wall-001", "#222222"],
    ["wall-002", "#dddddd"],
  ]);
});
