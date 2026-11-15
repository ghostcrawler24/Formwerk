import { Group, LineBasicMaterial, LineDashedMaterial, MeshBasicMaterial } from "three";
import { expect, test } from "vitest";

import {
  drawPreviewShape,
  isScreenBound,
  PREVIEW_KINDS,
  type PreviewContext,
} from "../src/viewport/PreviewDrawers";
import { snapSymbol, USER_ORIGIN_SYMBOL } from "../src/viewport/SnapSymbols";
import type { PreviewShape, SnapKind } from "../src/viewport";

/*
 * Das Zeichnen der Vorschau (#247) als Tabelle nach Art der Vorschau und die Fang-Symbole als
 * reines Modul. Kein Viewport, kein WebGL: die Zeichner bekommen eine Gruppe und zeichnen
 * hinein.
 */

const P1 = { x: 1, y: 2 };
const P2 = { x: 4, y: 6 };

/** Von jeder Art der Vorschau eine Form; der Typ lässt eine neue Art nicht unbemerkt durch. */
const SHAPES: { [K in PreviewShape["kind"]]: Extract<PreviewShape, { kind: K }> } = {
  line: { kind: "line", start: P1, end: P2 },
  rectangle: { kind: "rectangle", corners: [P1, P2] },
  polygon: { kind: "polygon", points: [P1, P2, { x: 0, y: 5 }] },
  outlines: { kind: "outlines", entityIds: [], offset: { x: 1, y: 0 } },
  snapMarker: { kind: "snapMarker", point: P1, snap: "endpoint", text: "Endpunkt" },
  guideLine: { kind: "guideLine", point: P1, direction: { x: 1, y: 0 }, text: "Spurlinie" },
  dimension: { kind: "dimension", start: P1, end: P2, text: "5.00 m" },
  label: { kind: "label", point: P1, text: "3.00 m" },
  userOrigin: { kind: "userOrigin", point: P1 },
  area: { kind: "area", points: [P1, P2, { x: 0, y: 5 }] },
  copySign: { kind: "copySign", point: P1, several: false },
  warningSign: { kind: "warningSign", point: P1, text: "window-001 passt nicht in die Wand" },
};

/** Alle Fangarten; der Typ lässt eine neue Art nicht unbemerkt durch. */
const SNAP_KINDS: { [K in SnapKind]: K } = {
  endpoint: "endpoint",
  midpoint: "midpoint",
  center: "center",
  intersection: "intersection",
  perpendicular: "perpendicular",
  tangent: "tangent",
  referenceLine: "referenceLine",
  edge: "edge",
  userOrigin: "userOrigin",
  division: "division",
  distance: "distance",
  guideCrossing: "guideCrossing",
  guideLine: "guideLine",
  gridPoint: "gridPoint",
  gridLine: "gridLine",
  openingCentre: "openingCentre",
  openingGap: "openingGap",
  openingEdge: "openingEdge",
  openingFlush: "openingFlush",
};

function contextWithLabels(): { context: PreviewContext; labels: string[] } {
  const labels: string[] = [];
  const context: PreviewContext = {
    group: new Group(),
    material: new LineBasicMaterial(),
    dashedMaterial: new LineDashedMaterial(),
    areaMaterial: new MeshBasicMaterial(),
    guideMaterial: new LineBasicMaterial(),
    pixelsPerMetre: 50,
    width: 800,
    height: 600,
    centre: { x: 0, y: 0 },
    shownOf: () => [],
    addLabel: (_className, text) => {
      labels.push(text);
    },
  };
  return { context, labels };
}

test("jede Art der Vorschau hat einen Zeichner", () => {
  expect([...PREVIEW_KINDS].sort()).toEqual(Object.keys(SHAPES).sort());
});

test("jede Art der Vorschau zeichnet etwas: eine Form oder einen Text", () => {
  for (const shape of Object.values(SHAPES)) {
    const { context, labels } = contextWithLabels();
    drawPreviewShape(shape, context);
    // Die Umrisse ohne Bauteile ergeben eine leere Gruppe, aber eine Gruppe.
    expect(context.group.children.length + labels.length, shape.kind).toBeGreaterThan(0);
  }
});

test("Texte der Vorschau gehen an addLabel, mit der Fangmarke und der Maßlinie auch Formen", () => {
  const labelled = [
    "snapMarker",
    "guideLine",
    "dimension",
    "label",
    "copySign",
    "warningSign",
  ] as const;
  for (const kind of labelled) {
    const { context, labels } = contextWithLabels();
    drawPreviewShape(SHAPES[kind], context);
    expect(labels, kind).toHaveLength(1);
  }
  const { context, labels } = contextWithLabels();
  drawPreviewShape({ kind: "copySign", point: P1, several: true }, context);
  expect(labels).toEqual(["++"]);
});

test("gestrichelt zeichnet mit dem gestrichelten Material", () => {
  const { context } = contextWithLabels();
  drawPreviewShape({ kind: "rectangle", corners: [P1, P2], dashed: true }, context);
  const [line] = context.group.children as unknown as { material: unknown }[];
  expect(line.material).toBe(context.dashedMaterial);
});

test("eine Fläche unter drei Punkten wird nicht gezeichnet", () => {
  const { context } = contextWithLabels();
  drawPreviewShape({ kind: "area", points: [P1, P2] }, context);
  expect(context.group.children).toHaveLength(0);
});

test("am Zoom hängen Fangmarke, Ursprung, Spurlinie, Maßlinie und Texte", () => {
  const bound = PREVIEW_KINDS.filter((kind) => isScreenBound(kind)).sort();
  expect(bound).toEqual(
    ["copySign", "dimension", "guideLine", "label", "snapMarker", "userOrigin", "warningSign"].sort(),
  );
});

test("die Fang-Symbole sind rein: jede Art liefert Segmente in −1 bis 1, bei gleicher Eingabe gleich", () => {
  for (const kind of Object.values(SNAP_KINDS)) {
    const symbol = snapSymbol(kind);
    expect(symbol.length, kind).toBeGreaterThan(0);
    for (const [from, to] of symbol) {
      for (const value of [...from, ...to]) {
        expect(Math.abs(value), kind).toBeLessThanOrEqual(1);
      }
    }
    expect(snapSymbol(kind), kind).toEqual(symbol);
  }
  expect(USER_ORIGIN_SYMBOL).toHaveLength(6);
});
