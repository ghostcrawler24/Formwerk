import { fireEvent } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { mockSceneWall, mockWallMesh } from "../src/backend/MockBackendClient";
import {
  Viewport,
  viewportContent,
  type ViewportOptions,
  type ViewportScene,
} from "../src/viewport";
import { showingMocks } from "./meshSupport";
import { clientPoint } from "./planSupport";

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

/**
 * wall-001 along x from 0 to 4 with two layers, concrete from y = −0.15 to 0.05 and plaster
 * from 0.05 to 0.1, without fills: the outlines of both areas, and its lines in pen 3, the
 * contour on both faces, the boundary between the layers and the end of each layer at both
 * free ends.
 */
const scene: ViewportScene = {
  meshes: [mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })],
  walls: [
    mockSceneWall("wall-001", { x: 0, y: -0.025 }, { x: 4, y: -0.025 }, { thickness: 0.25 }),
  ],
  cutPolygons: [],
  outlines: [
    { entityId: "wall-001", points: strip(0.05, 0.1), pen: 3, kind: "cut" },
    { entityId: "wall-001", points: strip(-0.15, 0.05), pen: 3, kind: "cut" },
  ],
  lines: [
    { entityId: "wall-001", points: [[0, 0.1], [4, 0.1]], pen: 3, kind: "contour", layer: null },
    { entityId: "wall-001", points: [[0, 0.05], [0, 0.1]], pen: 3, kind: "end", layer: 0 },
    { entityId: "wall-001", points: [[4, 0.05], [4, 0.1]], pen: 3, kind: "end", layer: 0 },
    { entityId: "wall-001", points: [[0, 0.05], [4, 0.05]], pen: 3, kind: "boundary", layer: 0 },
    { entityId: "wall-001", points: [[0, -0.15], [0, 0.05]], pen: 3, kind: "end", layer: 1 },
    { entityId: "wall-001", points: [[4, -0.15], [4, 0.05]], pen: 3, kind: "end", layer: 1 },
    { entityId: "wall-001", points: [[0, -0.15], [4, -0.15]], pen: 3, kind: "contour", layer: null },
  ],
  hatchPatterns: [],
  pens: [{ number: 3, color: "#000000", width: 0.25 }],
};

test("the floor plan draws each line of the scene in its pen, by kind, instead of the outlines, which a click still hits", () => {
  const onPick = vi.fn();
  const { viewport, host } = openViewport({ onPick });

  viewport.setScene(scene);

  // Pen 3 is 0.25 mm on paper, at 1:100 0.025 m in the model.
  const drawn = (kind: string) => ({ entityId: "wall-001", kind, color: "#000000", width: 0.025 });
  expect(viewportContent(host)?.plan?.lines).toEqual([
    drawn("contour"),
    drawn("end"),
    drawn("end"),
    drawn("boundary"),
    drawn("end"),
    drawn("end"),
    drawn("contour"),
  ]);

  viewport.setLineWeight("thin");

  expect(viewportContent(host)?.plan?.lines.map((line) => [line.kind, line.width])).toEqual(
    scene.lines!.map((line) => [line.kind, 1 / 50]),
  );

  // (2, 0) inside the outline of the concrete.
  fireEvent.click(host, clientPoint(host, { x: 2, y: 0 }));
  expect(onPick.mock.calls.map(([id]) => id)).toEqual(["wall-001"]);
});
