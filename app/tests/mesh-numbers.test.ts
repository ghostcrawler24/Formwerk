import { expect, test } from "vitest";

import type { MeshGeometry } from "../src/backend/BackendClient";
import { mockContent, type MockMesh } from "../src/backend/mock/Meshes";
import {
  mockProject,
  mockStoreyScene,
  mockWallMesh,
} from "../src/backend/MockBackendClient";
import { touchedBy } from "../src/workspace/Marquee";
import { meshCoordinate, type GeometryOf } from "../src/workspace/MeshNumbers";

/*
 * Zahlen aus dem Mesh-Store (#623): Er hält Koordinaten mit 32 Bit. Die Werkzeuge rechnen mit der
 * Dezimalzahl, für die sie stehen, damit ein Punkt auf einer Kante auf ihr liegt.
 */

test.each([0, 3.2, -0.12, 21.3, 2.0125, 0.000001, 1234.567, 20000.123])(
  "a coordinate of 32 bits is read as the decimal number it stands for: %d",
  (value) => {
    expect(meshCoordinate(Math.fround(value))).toBe(value);
  },
);

test("a coordinate that is no short decimal stays as it is", () => {
  const onAnArc = Math.fround(Math.SQRT1_2);

  expect(meshCoordinate(onAnArc)).toBe(onAnArc);
});

/** The geometry of `mesh` alone, with 32 bits as in the mesh store. */
function only(mesh: MockMesh): GeometryOf {
  const geometry: MeshGeometry = {
    positions: Float32Array.from(mesh.positions),
    normals: Float32Array.from(mesh.normals),
    indices: Uint32Array.from(mesh.indices),
    groups: mesh.groups,
    edges: new Float32Array(),
  };
  return (meshKey) => (meshKey === mesh.meshKey ? geometry : undefined);
}

/** The rectangle from (0, −1) to (`right`, 1). */
const area = (right: number) => [
  { x: 0, y: -1 },
  { x: right, y: -1 },
  { x: right, y: 1 },
  { x: 0, y: 1 },
];

test("the marquee touches a wall that begins on its edge", () => {
  // As 32 bits 3.2 is 3.2000000477, beside the rectangle.
  const mesh = mockWallMesh("wall-001", { x: 3.2, y: 0 }, { x: 6, y: 0 });
  const scene = { meshes: [mesh], outlines: [] };

  expect([...touchedBy(area(3.2), scene, only(mesh))]).toEqual(["wall-001"]);
  expect([...touchedBy(area(3.19), scene, only(mesh))]).toEqual([]);
});

test("the state of the mock takes no mesh without its numbers", () => {
  const project = mockProject("C:\\Projekte\\Musterhaus", "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
  ]);
  const [{ positions: _, ...named }] = scene.meshes;

  expect(mockContent({ ...project, scenes: [scene] }).scenes).toEqual([scene]);
  expect(() => mockContent({ ...project, scenes: [{ ...scene, meshes: [named] }] })).toThrow(
    "no numbers",
  );
});
