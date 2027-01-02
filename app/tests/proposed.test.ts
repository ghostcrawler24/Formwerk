import { Color, LineBasicMaterial, LineDashedMaterial, LineSegments, Mesh } from "three";
import { expect, test } from "vitest";

import type { MeshGeometry } from "../src/backend/BackendClient";
import { MeshTable } from "../src/viewport/MeshTable";
import { ProposedShapes, type ViewportProposed } from "../src/viewport/Proposed";

/*
 * Die Vorschau eines offenen AI Change Set (#223) als reines Modul, ohne Viewport und WebGL: was
 * ein Vorschlag mit einem Bauteil tut, ist an der Linie zu sehen. Ein Bauteil, das er ausblendet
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

test("a component about to be hidden is dashed like a deleted one, in the colour of the highlight", () => {
  const shapes = new ProposedShapes(new MeshTable(geometryOf), ACCENT, DIM);
  const outlines = MARKS.map((entityId) => ({
    entityId,
    points: [[0, 0], [1, 0], [0, 1]] as const,
  }));

  shapes.set({ meshes, outlines });
  expect(MARKS.map((id) => look(shapes, id))).toEqual([
    { color: ACCENT, dashed: false, filled: false },
    { color: ACCENT, dashed: false, filled: false },
    { color: ACCENT, dashed: true, filled: false },
    { color: DIM, dashed: true, filled: false },
  ]);

  shapes.set({ meshes });
  expect(MARKS.map((id) => look(shapes, id).filled)).toEqual([true, true, false, false]);
  shapes.dispose();
});
