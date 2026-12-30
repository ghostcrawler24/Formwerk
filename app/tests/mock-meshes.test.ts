import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

import type { ErrorMessage, MeshGeometry, Result } from "../src/backend/BackendClient";
import {
  meshesFromBytes,
  trianglesOfPolygon,
  type PlanGeometry,
  type PlanPolygon,
} from "../src/backend/MeshBytes";
import { MockMeshes, meshBytes } from "../src/backend/mock/Meshes";
import { windowAndSlabBackend } from "./branchSupport";
import { areaOf } from "./planGeometrySupport";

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

/** Whether `text`, an answer as JSON, holds numbers of a mesh. */
const holdsNumbers = (answer: unknown) =>
  /"(positions|normals|indices|groups|edges)":/.test(JSON.stringify(answer));

/** The lowest and the highest corner of a mesh. */
function box({ positions }: MeshGeometry): [number[], number[]] {
  const along = (axis: number) => [...positions].filter((_, index) => index % 3 === axis);
  return [
    [0, 1, 2].map((axis) => Math.min(...along(axis))),
    [0, 1, 2].map((axis) => Math.max(...along(axis))),
  ];
}

const goldenFile = (name: string) =>
  Uint8Array.from(
    readFileSync(path.join(path.dirname(fileURLToPath(import.meta.url)), "parity", name)),
  );

test("the mock writes the bytes the core writes", () => {
  const golden = goldenFile("meshes.bin");

  const written = meshBytes(meshesFromBytes(golden.buffer));

  expect(new Uint8Array(written)).toEqual(golden);
});

test("of the same polygons the mock gives the floor plans the core gives (#662)", () => {
  const golden = meshesFromBytes(goldenFile("plan-meshes.bin").buffer);
  // The core writes a whole number of the header as 0.0, so only the content can be the same.
  expect(meshesFromBytes(meshBytes(golden))).toEqual(golden);

  const mock = new MockMeshes();
  for (const [key, plan] of golden.plans) {
    const ringOf = ({ firstVertex, vertexCount }: PlanPolygon) =>
      Array.from({ length: vertexCount }, (_, index): [number, number] => {
        const at = 2 * (firstVertex + index);
        return [plan.anchor[0] + plan.positions[at], plan.anchor[1] + plan.positions[at + 1]];
      });
    mock.holdPlan(key, { fills: plan.fills.map(ringOf), outlines: plan.outlines.map(ringOf) });
  }

  const { plans } = meshesFromBytes(mock.bytes([...golden.plans.keys()]));

  // Which triangles fill a polygon is up to each, not where they lie and what they fill.
  const contentOf = (plan: PlanGeometry) => ({
    anchor: plan.anchor,
    positions: [...plan.positions].map((value) => expect.closeTo(value, 5)),
    ...Object.fromEntries(
      (["fills", "outlines"] as const).map((name) => [
        name,
        plan[name].map((polygon) => [
          polygon.firstVertex,
          polygon.vertexCount,
          expect.closeTo(areaOf(trianglesOfPolygon(plan, polygon)), 5),
        ]),
      ]),
    ),
  });
  const written = (plan: PlanGeometry) => ({
    anchor: plan.anchor,
    positions: [...plan.positions],
    ...Object.fromEntries(
      (["fills", "outlines"] as const).map((name) => [
        name,
        plan[name].map((polygon) => [
          polygon.firstVertex,
          polygon.vertexCount,
          areaOf(trianglesOfPolygon(plan, polygon)),
        ]),
      ]),
    ),
  });
  expect([...plans.keys()]).toEqual([...golden.plans.keys()]);
  expect([...plans.values()].map(written)).toEqual([...golden.plans.values()].map(contentOf));
});

test("like the core, the mock names the area of a slab beside its cut-outs, and its outline over them (#664)", () => {
  const golden = [...meshesFromBytes(goldenFile("plan-meshes.bin").buffer).plans.values()];
  const mock = new MockMeshes();
  const square = (x: number, y: number, width: number, height: number): [number, number][] => [
    [x, y],
    [x + width, y],
    [x + width, y + height],
    [x, y + height],
  ];
  mock.holdPlan("wall", { fills: [], outlines: [square(0, 0, 4, 0.24)] });
  mock.holdPlan("slab", {
    fills: [],
    outlines: [square(0, 1, 4, 2)],
    cutouts: [square(1, 1.5, 1, 1)],
  });

  const { plans } = meshesFromBytes(mock.bytes(["wall", "slab"]));

  const filledBy = (plan: PlanGeometry) =>
    (["outlines", "areas"] as const).map((name) =>
      plan[name].map((polygon) => areaOf(trianglesOfPolygon(plan, polygon)).toFixed(4)),
    );
  expect([...plans.values()].map(filledBy)).toEqual(golden.map(filledBy));
  expect(filledBy(plans.get("slab")!)).toEqual([["8.0000"], ["7.0000"]]);
});

test("the mock gives the triangles of every floor plan its scenes name (#662)", async () => {
  const backend = windowAndSlabBackend();
  const opened = ok(await backend.openProject(FOLDER)).scenes[0]!;
  ok(await backend.moveObjects(["wall-001"], [0, 1]));
  const compared = ok(
    await backend.compareScene("storey-ground", { kind: "lastCommit" }, null, null),
  );
  const branch = ok(await backend.branchScene("main", "storey-ground", null));

  expect(compared.basePlanKeys!.map(({ entityId }) => entityId)).toContain("wall-001");
  for (const { planKeys, outlines, cutPolygons } of [
    opened,
    branch,
    { planKeys: compared.basePlanKeys, outlines: compared.baseOutlines, cutPolygons: null },
  ]) {
    for (const { entityId, geometryKey } of planKeys!) {
      const plan = (await backend.meshes([geometryKey!])).plans.get(geometryKey!)!;
      const own = outlines.filter((outline) => outline.entityId === entityId);
      expect(plan.outlines.map(({ vertexCount }) => vertexCount)).toEqual(
        own.map(({ points }) => points.length),
      );
      for (const polygon of [...plan.outlines, ...plan.fills]) {
        expect(areaOf(trianglesOfPolygon(plan, polygon))).toBeGreaterThan(0);
      }
      if (cutPolygons !== null) {
        expect(plan.fills).toHaveLength(
          cutPolygons.filter((polygon) => polygon.entityId === entityId).length,
        );
      }
    }
  }
});

test("the mock gives the geometry of every mesh its scenes name, and names an unknown key", async () => {
  const backend = windowAndSlabBackend();
  const { meshes } = ok(await backend.openProject(FOLDER)).allStoreysScene;
  const keys = meshes.map(({ meshKey }) => meshKey);

  const found = await backend.meshes([...keys, "0".repeat(32), "0".repeat(32)]);

  expect(found.missing).toEqual(["0".repeat(32)]);
  expect([...found.meshes.keys()]).toEqual(keys);
  expect(meshes).toHaveLength(3);
  // wall-001: 6 m long, 0.24 m thick, 2.8 m high.
  const wall = meshes.find(({ entityId }) => entityId === "wall-001")!;
  const near = (corner: number[]) => corner.map((value) => expect.closeTo(value, 6));
  expect(box(found.meshes.get(wall.meshKey)!)).toEqual([
    near([0, -0.12, 0]),
    near([6, 0.12, 2.8]),
  ]);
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
  // What the commit has of wall-001 lies where the wall was before it moved.
  const old = compared.find(({ entityId }) => entityId === "wall-001")!;
  expect(box(found.meshes.get(old.meshKey)!)[0][1]).toBeCloseTo(-0.12, 6);
});

test("like the core, no answer of the mock holds the numbers of a mesh, it only names them (#623)", async () => {
  const backend = windowAndSlabBackend();
  const opened = ok(await backend.openProject(FOLDER));
  const moved = ok(await backend.moveObjects(["wall-001"], [0, 1]));
  const answers = [
    opened,
    moved,
    ok(await backend.projectState()),
    ok(await backend.compareModelScene({ kind: "lastCommit" }, null)),
    ok(await backend.compareScene("storey-ground", { kind: "lastCommit" }, null, null)),
    ok(await backend.branchModelScene("main")),
    ok(await backend.branchScene("main", "storey-ground", null)),
  ];

  expect(moved.state.allStoreysScene.meshes).toHaveLength(3);
  expect(answers.map(holdsNumbers)).toEqual(answers.map(() => false));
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
