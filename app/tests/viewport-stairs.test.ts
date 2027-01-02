import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { mockStoreyScene } from "../src/backend/MockBackendClient";
import { stairLayout } from "../src/plan/StairLayout";
import { Viewport } from "../src/viewport";
import type { ViewportScene, ViewportStair } from "../src/viewport/ViewportTypes";
import { showingMocks } from "./meshSupport";

// Jede Änderung am Projekt bringt dem Grundriss eine neue Szene (#613): Die Aufteilung einer
// Treppe, die darin gleich bleibt, rechnet er nicht noch einmal, die einer geänderten schon.

vi.mock("../src/plan/StairLayout", async (importOriginal) => {
  const original = await importOriginal<typeof import("../src/plan/StairLayout")>();
  return { ...original, stairLayout: vi.fn(original.stairLayout) };
});

let host: HTMLElement;
let viewport: Viewport;

beforeEach(() => {
  host = document.createElement("div");
  document.body.append(host);
  viewport = showingMocks(
    (geometryOf) => new Viewport(host, { renderer: "none", geometryOf }),
  );
  vi.mocked(stairLayout).mockClear();
});

afterEach(() => {
  viewport.dispose();
  host.remove();
});

/** The straight stair `entityId`, 1 m wide, from 0 to 2.8 m, with `shape` in place of its own. */
function stair(entityId: string, shape: Partial<ViewportStair["shape"]> = {}): ViewportStair {
  return {
    entityId,
    walkingLine: [
      [0, 0],
      [4.2, 0],
    ],
    shape: {
      form: "landing",
      spiral: null,
      walkingLineSide: "center",
      width: 1,
      base: 0,
      top: 2.8,
      landingLength: null,
      rise: { kind: "targetRiser", length: 0.175 },
      riserCount: null,
      going: null,
      ...shape,
    },
  };
}

/** Shows a new scene with `stairs`; how many layouts that took. */
function layoutsFor(...stairs: ViewportStair[]): number {
  const before = vi.mocked(stairLayout).mock.calls.length;
  const scene = { ...mockStoreyScene("storey-ground", []), stairs } as ViewportScene;
  // As from the backend: equal, but never the same objects.
  viewport.setScene(structuredClone(scene));
  return vi.mocked(stairLayout).mock.calls.length - before;
}

test("a new scene lays out only the stairs that are new or changed", () => {
  const other = stair("stair-002");
  expect(layoutsFor(stair("stair-001"), other)).toBe(2);
  expect(layoutsFor(stair("stair-001"), other)).toBe(0);

  const moved: ViewportStair = {
    ...stair("stair-001"),
    walkingLine: [
      [0, 1],
      [4.2, 1],
    ],
  };
  expect(layoutsFor(moved, other), "Lauflinie").toBe(1);
  expect(layoutsFor(moved, other)).toBe(0);
  expect(layoutsFor(stair("stair-001", { width: 1.2 }), other), "Breite").toBe(1);
  expect(layoutsFor(stair("stair-001", { width: 1.2, top: 3 }), other), "Geschosshöhe").toBe(1);
  expect(vi.mocked(stairLayout).mock.lastCall?.[0]).toMatchObject({ width: 1.2, top: 3 });
});

test("a stair that was gone is laid out again", () => {
  expect(layoutsFor(stair("stair-001"))).toBe(1);
  expect(layoutsFor()).toBe(0);
  expect(layoutsFor(stair("stair-001"))).toBe(1);
});
