import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

import type { ErrorMessage, MeshGeometry, Result, SceneMesh } from "../src/backend/BackendClient";
import { meshesFromBytes } from "../src/backend/MeshBytes";
import { meshBytes } from "../src/backend/mock/Meshes";
import { windowAndSlabBackend } from "./branchSupport";

/*
 * Der Mesh-Store des Mocks (#620): Wie der Kern antwortet er auf `meshes(keys)` mit der Geometrie
 * jedes Mesh, das er in einer Szene genannt hat, im selben Binärformat. Die Kanten rechnet er aus
 * dem Mesh, mit dem Knickwinkel der 3D-View.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

function ok<T>(result: Result<T, ErrorMessage>): T {
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

/** What `geometry` must be for `mesh`, which carries its numbers itself. */
function expectGeometryOf(mesh: SceneMesh, geometry: MeshGeometry | undefined): void {
  expect(geometry, mesh.entityId).toBeDefined();
  expect([...geometry!.positions]).toEqual(mesh.positions.map(Math.fround));
  expect([...geometry!.normals]).toEqual(mesh.normals.map(Math.fround));
  expect([...geometry!.indices]).toEqual(mesh.indices);
  expect(geometry!.groups).toEqual(mesh.groups);
}

test("the mock writes the bytes the core writes", () => {
  const golden = Uint8Array.from(
    readFileSync(path.join(path.dirname(fileURLToPath(import.meta.url)), "parity/meshes.bin")),
  );

  const written = meshBytes(meshesFromBytes(golden.buffer));

  expect(new Uint8Array(written)).toEqual(golden);
});

test("the mock gives the geometry of every mesh its scenes name, and names an unknown key", async () => {
  const backend = windowAndSlabBackend();
  const { meshes } = ok(await backend.openProject(FOLDER)).allStoreysScene;
  const keys = meshes.map(({ meshKey }) => meshKey);

  const found = await backend.meshes([...keys, "0".repeat(32), "0".repeat(32)]);

  expect(found.missing).toEqual(["0".repeat(32)]);
  expect([...found.meshes.keys()]).toEqual(keys);
  expect(meshes).toHaveLength(3);
  for (const mesh of meshes) {
    expectGeometryOf(mesh, found.meshes.get(mesh.meshKey));
  }
});

test("the mock also knows the meshes of the Compare Mode and of a branch", async () => {
  const backend = windowAndSlabBackend();
  ok(await backend.openProject(FOLDER));
  ok(await backend.moveObjects(["wall-001"], [0, 1]));
  const compared = ok(await backend.compareModelScene({ kind: "lastCommit" }, null)).baseMeshes;
  const branch = ok(await backend.branchModelScene("main")).meshes;
  expect(compared.length).toBeGreaterThan(0);

  const meshes = [...compared, ...branch];
  const found = await backend.meshes(meshes.map(({ meshKey }) => meshKey));

  expect(found.missing).toEqual([]);
  for (const mesh of meshes) {
    expectGeometryOf(mesh, found.meshes.get(mesh.meshKey));
  }
});

test("the edges of a wall of the mock are the twelve of its box, without the diagonals of its faces", async () => {
  const backend = windowAndSlabBackend();
  const { meshes } = ok(await backend.openProject(FOLDER)).allStoreysScene;
  const { meshKey } = meshes.find(({ entityId }) => entityId === "wall-001")!;

  const { edges } = (await backend.meshes([meshKey])).meshes.get(meshKey)!;

  const lengths = Array.from({ length: edges.length / 6 }, (_, index) => {
    const [ax, ay, az, bx, by, bz] = edges.subarray(index * 6, index * 6 + 6);
    return Math.hypot(bx - ax, by - ay, bz - az).toFixed(3);
  });
  // wall-001: 6 m long, 0.24 m thick, 2.8 m high.
  expect(lengths.sort()).toEqual([
    ...Array(4).fill("0.240"),
    ...Array(4).fill("2.800"),
    ...Array(4).fill("6.000"),
  ]);
});
