import { expect, test } from "vitest";

import { mockSceneWall } from "../src/backend/MockBackendClient";
import { DEFAULT_INPUT_AIDS } from "../src/workspace/InputAids";
import { GRID_SNAPS, POINT_SNAPS, SNAPS, type SnapContext } from "../src/workspace/DrawingAid";
import { SNAP_LOOKS, snapSymbol } from "../src/viewport/SnapSymbols";
import type { SnapKind } from "../src/viewport";

/** Alle Fangarten mit ihrem Namen, wie ihn Statusleiste und Marker zeigen. */
const NAMES: { [K in SnapKind]: string } = {
  endpoint: "Endpunkt",
  midpoint: "Mitte",
  center: "Zentrum",
  intersection: "Schnittpunkt",
  perpendicular: "Lot",
  tangent: "Tangente",
  referenceLine: "Auf Bezugslinie",
  edge: "Kante",
  userOrigin: "Benutzerursprung",
  division: "Teilung",
  distance: "Abstand",
  guideCrossing: "Schnitt zweier Spurlinien",
  guideLine: "Spurlinie",
  gridPoint: "Rasterpunkt",
  gridLine: "Rasterlinie",
  openingCentre: "Wandmitte",
  openingGap: "Gleicher Abstand",
  openingEdge: "An Kante",
  openingFlush: "Flucht",
};

/** Der Kontext einer Suche: wall-001 von (0, 0) nach (2, 0), der Zeiger bei `point`. */
function contextAt(point: { x: number; y: number }): SnapContext {
  return {
    target: { point, radius: 0.1, line: null },
    walls: [mockSceneWall("wall-001", { x: 0, y: 0 }, { x: 2, y: 0 })],
    origin: undefined,
    aids: DEFAULT_INPUT_AIDS,
    pixelsPerMetre: undefined,
    units: undefined,
    edges: false,
    trackLines: [],
  };
}

test("jede Fangart hat einen Namen, ein Symbol und eine Suche", () => {
  expect(Object.keys(SNAPS).sort()).toEqual(Object.keys(NAMES).sort());
  for (const kind of Object.keys(NAMES) as SnapKind[]) {
    expect(SNAPS[kind].name, kind).toBe(NAMES[kind]);
    expect(SNAPS[kind].symbol.length, kind).toBeGreaterThan(0);
    expect(SNAPS[kind].symbol, kind).toBe(SNAP_LOOKS[kind].symbol);
    expect(snapSymbol(kind), kind).toBe(SNAPS[kind].symbol);
    expect(typeof SNAPS[kind].find, kind).toBe("function");
  }
});

test("die Reihenfolge der Fangarten ist der Vorrang: Punktarten, dann Raster", () => {
  expect(POINT_SNAPS).toEqual([
    "endpoint",
    "userOrigin",
    "midpoint",
    "center",
    "division",
    "distance",
    "intersection",
    "perpendicular",
    "tangent",
    "referenceLine",
    "edge",
    "guideCrossing",
    "guideLine",
  ]);
  expect(GRID_SNAPS).toEqual(["gridPoint", "gridLine"]);
});

test("eine Fangart findet ihren Punkt am Zeiger", () => {
  const found = SNAPS.endpoint.find(contextAt({ x: 2.03, y: 0.02 }));
  expect(found?.point).toEqual({ x: 2, y: 0 });
  expect(found?.connections).toEqual([{ wallId: "wall-001", end: "end" }]);
  expect(SNAPS.midpoint.find(contextAt({ x: 1.02, y: 0.03 }))?.point).toEqual({ x: 1, y: 0 });
});

test("eine Fangart findet nichts, wenn der Zeiger fern liegt", () => {
  expect(SNAPS.endpoint.find(contextAt({ x: 1, y: 1 }))).toBeNull();
  expect(SNAPS.midpoint.find(contextAt({ x: 0.2, y: 0 }))).toBeNull();
});

test("Teilung und Abstand finden nur, wenn der Sonderfang sie wählt", () => {
  const context = {
    ...contextAt({ x: 1, y: 0.02 }),
    aids: { ...DEFAULT_INPUT_AIDS, specialSnap: { kind: "division", parts: 2 } as const },
  };
  expect(SNAPS.division.find(context)?.point).toEqual({ x: 1, y: 0 });
  expect(SNAPS.distance.find(context)).toBeNull();
  expect(SNAPS.division.find(contextAt({ x: 1, y: 0.02 }))).toBeNull();
});
