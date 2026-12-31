import { Color, LineBasicMaterial, LineDashedMaterial, LineSegments, Mesh } from "three";
import { expect, test } from "vitest";

import type { MeshGeometry } from "../src/backend/BackendClient";
import { MeshTable } from "../src/viewport/MeshTable";
import { Viewport } from "../src/viewport";
import { ProposedShapes, type ViewportProposed } from "../src/viewport/Proposed";
import { drawnFaces } from "./planAreas";
import { drawnPieces } from "./planLines";

/*
 * Die Vorschau eines offenen AI Change Set (#223) ohne WebGL, im 3D-Modell aus den Netzen, im
 * Grundriss aus den Umrissen: Was ein Vorschlag mit einem Bauteil tut, ist an der Linie zu sehen. Ein Bauteil, das er ausblendet
 * (#596), unterscheidet sich von einem gelöschten und von einem geänderten.
 */

const ACCENT = "#0a84ff";
const DIM = "#86868b";
const MARKS: ViewportProposed[] = ["created", "updated", "hidden", "deleted"];

/** One triangle per mark, named after it. */
const meshes = MARKS.map((proposed) => ({ entityId: proposed, meshKey: proposed, proposed }));

/** The geometry of each of them. */
const geometryOf = (): MeshGeometry => ({
  positions: new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0]),
  normals: new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1]),
  indices: new Uint32Array([0, 1, 2]),
  groups: [{ name: "top", start: 0, count: 3, surfaceId: null }],
  edges: new Float32Array([0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 0]),
});

/** How `shapes` draws the component `id`: colour, dashed, and whether its faces are filled. */
function look(shapes: ProposedShapes, id: string): { color: string; dashed: boolean; filled: boolean } {
  const parts = shapes.group.children.find((child) => child.name === id)?.children ?? [];
  const line = parts.find((part) => part instanceof LineSegments) as LineSegments;
  const material = line.material as LineBasicMaterial;
  const dashed = material instanceof LineDashedMaterial;
  // Without the distances three.js draws a dashed line solid.
  expect(line.geometry.hasAttribute("lineDistance")).toBe(dashed);
  return {
    color: `#${new Color(material.color).getHexString()}`,
    dashed,
    filled: parts.some((part) => part instanceof Mesh),
  };
}

test("in 3D a component about to be hidden is dashed like a deleted one, in the colour of the highlight", () => {
  const shapes = new ProposedShapes(new MeshTable(geometryOf), ACCENT, DIM);

  shapes.set({ meshes });

  expect(MARKS.map((id) => look(shapes, id))).toEqual([
    { color: ACCENT, dashed: false, filled: true },
    { color: ACCENT, dashed: false, filled: true },
    { color: ACCENT, dashed: true, filled: false },
    { color: DIM, dashed: true, filled: false },
  ]);
  shapes.dispose();
});

test("in the floor plan too, where nothing of the proposal is filled", () => {
  const host = document.createElement("div");
  const viewport = new Viewport(host, { renderer: "none" });
  // One triangle per mark, side by side.
  const outlines = MARKS.map((entityId, x) => ({
    entityId,
    points: [[x, 0], [x + 1, 0], [x, 1]] as const,
    pen: 1,
    kind: "cut" as const,
  }));

  viewport.setProposed({ meshes: [], outlines, walls: MARKS.map((id) => ({ entityId: id, proposed: id })) });

  const pieces = drawnPieces(host, "lines", "proposed");
  const looks = MARKS.map((_, mark) =>
    // The three sides of a triangle look the same.
    [...new Set(pieces.slice(mark * 3, mark * 3 + 3).map(({ color, pattern }) => `${color} ${pattern === null ? "solid" : "dashed"}`))],
  );
  expect(pieces).toHaveLength(12);
  expect(looks).toEqual([[`${ACCENT} solid`], [`${ACCENT} solid`], [`${ACCENT} dashed`], [`${DIM} dashed`]]);
  expect(drawnFaces(host, "fills", "proposed")).toEqual([]);
  viewport.dispose();
});
