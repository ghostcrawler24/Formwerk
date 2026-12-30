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
 * The floor plan with the Pen Set „Umbau“ (#327) at Seam C, in the data of the viewport: a
 * scene with `renovationColors` draws the contour, the lines and the foreground of the hatch
 * of each component in the colour of its Renovation Status instead of in its pens.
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

const RENOVATION_COLORS = [
  { status: "new", color: "#ff0000", entityIds: ["wall-001"] },
  { status: "demolish", color: "#ffcc00", entityIds: ["wall-002"] },
  { status: "existing", color: "#000000", entityIds: ["wall-003"] },
];

test("a scene without renovationColors draws every component in its pens", () => {
  const { viewport, host } = openViewport();

  viewport.setScene(scene);

  const plan = viewportContent(host)!.plan!;
  expect(plan.lines.map((line) => line.color)).toEqual(["#336699", "#336699", "#336699"]);
  expect(plan.areas.map((area) => area.foreground)).toEqual(["#000000", "#000000", "#000000"]);
});

test("with renovationColors the contour, the lines and the foreground of the hatch take the colour of the status, new red, demolish yellow, existing black; widths and backgrounds stay those of the pens", () => {
  const { viewport, host } = openViewport();

  viewport.setScene({ ...scene, renovationColors: RENOVATION_COLORS });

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

test("a component that no status names is new, and a scene drawn again without renovationColors returns to its pens", () => {
  const { viewport, host } = openViewport();

  viewport.setScene({
    ...scene,
    renovationColors: [
      { status: "new", color: "#ff0000", entityIds: [] },
      { status: "demolish", color: "#ffcc00", entityIds: ["wall-002"] },
      { status: "existing", color: "#000000", entityIds: ["wall-003"] },
    ],
  });

  expect(viewportContent(host)!.plan!.lines.map((line) => line.color)).toEqual([
    "#ff0000",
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
