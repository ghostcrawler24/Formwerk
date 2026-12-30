import { fireEvent } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { mockSceneWall, mockWallMesh } from "../src/backend/MockBackendClient";
import { Viewport, viewportContent, type ViewportScene } from "../src/viewport";
import { showingMocks } from "./meshSupport";

const opened: { viewport: Viewport; host: HTMLElement }[] = [];

afterEach(() => {
  for (const { viewport, host } of opened.splice(0)) {
    viewport.dispose();
    host.remove();
  }
});

/**
 * A viewport of 800 × 600 px without renderer, as in plan-cut.test.ts: the point (x, y)
 * lies at (400 + 50·x, 300 − 50·y) px before anyone zooms.
 */
function openViewport(): { viewport: Viewport; host: HTMLElement } {
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = showingMocks(
    (geometryOf) => new Viewport(host, { renderer: "none", geometryOf }),
  );
  opened.push({ viewport, host });
  return { viewport, host };
}

/**
 * wall-001 along x from 0 to 4, 0.24 m thick, without fills: its contour on the left face
 * in „Gestrichelt“ (3 mm dash, 1.5 mm gap on paper), on the right face in a Line Type bound
 * to the model (0.5 m dash, 0.25 m gap, 0.05 m dot, 0.25 m gap), its ends solid, one without
 * a Line Type and one with a Line Type the scene does not have.
 */
const scene: ViewportScene = {
  meshes: [mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })],
  walls: [mockSceneWall("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })],
  cutPolygons: [],
  outlines: [
    {
      entityId: "wall-001",
      points: [
        [0, -0.12],
        [4, -0.12],
        [4, 0.12],
        [0, 0.12],
      ],
      pen: 3,
      kind: "cut",
    },
  ],
  lines: [
    {
      entityId: "wall-001",
      points: [
        [0, 0.12],
        [4, 0.12],
      ],
      pen: 3,
      kind: "contour",
      layer: null,
      lineType: "line-type-002",
    },
    {
      entityId: "wall-001",
      points: [
        [0, -0.12],
        [4, -0.12],
      ],
      pen: 3,
      kind: "contour",
      layer: null,
      lineType: "line-type-axis",
    },
    {
      entityId: "wall-001",
      points: [
        [0, -0.12],
        [0, 0.12],
      ],
      pen: 3,
      kind: "end",
      layer: 0,
      lineType: null,
    },
    {
      entityId: "wall-001",
      points: [
        [4, -0.12],
        [4, 0.12],
      ],
      pen: 3,
      kind: "end",
      layer: 0,
      lineType: "line-type-404",
    },
  ],
  lineTypes: [
    { id: "line-type-002", kind: "dashed", dashes: [{ dash: 3, gap: 1.5 }], scale: "paper" },
    {
      id: "line-type-axis",
      kind: "dashed",
      dashes: [
        { dash: 0.5, gap: 0.25 },
        { dash: 0.05, gap: 0.25 },
      ],
      scale: "model",
    },
  ],
  hatchPatterns: [],
  pens: [{ number: 3, color: "#000000", width: 0.25 }],
};

test("a dashed line draws its dashes, bound to paper at 1:100 and to the model in metres, the same at every zoom", () => {
  const { viewport, host } = openViewport();

  viewport.setScene(scene);

  const dashes = () =>
    viewportContent(host)?.plan?.lines.map(({ kind, dashes, pieces }) => ({
      kind,
      dashes,
      pieces,
    }));
  const expected = [
    // 3 mm and 1.5 mm on paper are 0.3 m and 0.15 m in the model at 1:100: along 4 m eight
    // dashes and gaps, then a ninth dash.
    { kind: "contour", dashes: [{ dash: 0.3, gap: 0.15 }], pieces: 9 },
    // Three times dash and dot (3.15 m), then a dash and a dot within the last 0.85 m.
    {
      kind: "contour",
      dashes: [
        { dash: 0.5, gap: 0.25 },
        { dash: 0.05, gap: 0.25 },
      ],
      pieces: 8,
    },
    // Solid: without a Line Type, and with one the scene lacks.
    { kind: "end", dashes: undefined, pieces: undefined },
    { kind: "end", dashes: undefined, pieces: undefined },
  ];
  expect(dashes()).toEqual(expected);

  // Not the floor plan: a zoom in the middle of this bare viewport, so a pixel, not a point in metres.
  // Also once the plan is drawn anew after the zoom.
  vi.useFakeTimers();
  fireEvent.wheel(host, { deltaY: -300, clientX: 400, clientY: 300 });
  vi.advanceTimersByTime(150);
  vi.useRealTimers();

  expect(dashes()).toEqual(expected);
});

test("a line with a solid Line Type, and every line of a scene without Line Types, draws solid", () => {
  const { viewport, host } = openViewport();

  viewport.setScene({
    ...scene,
    lineTypes: [{ id: "line-type-002", kind: "solid", dashes: [], scale: "paper" }],
  });

  expect(viewportContent(host)?.plan?.lines.every((line) => line.dashes === undefined)).toBe(true);

  viewport.setScene({ ...scene, lineTypes: undefined });

  expect(viewportContent(host)?.plan?.lines.every((line) => line.dashes === undefined)).toBe(true);
});
