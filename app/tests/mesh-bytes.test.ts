import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

import { meshesFromBytes, trianglesOfPolygon } from "../src/backend/MeshBytes";
import { areaOf } from "./planGeometrySupport";

/*
 * Das Binärformat der Anzeige-Meshes (#619): Der Rust-Test
 * `crates/application-orchestrator/tests/mesh_bytes.rs` schreibt die Antwort von `meshes(keys)` für
 * ein kleines Projekt als Golden File (Paritäts-Seam, ADR 0001); hier liest sie der Leser der UI.
 * Das Projekt hat eine Wand von (0, 0) nach (4, 0), 2,80 m hoch, und eine Decke. Die Fake-Engine
 * baut je Bauteil ein Dreieck: bei der Wand Anfang und Ende der Achse und darüber das Ende oben.
 * `plan-meshes.bin` hat dazu die Dreiecke der Grundrisse (#662); die Decke hat darin eine Aussparung
 * von 1 m × 1 m und eine Schraffur.
 */

/** The Golden File as the webview gets an answer: an `ArrayBuffer` of its own. */
function goldenFile(name = "meshes.bin"): ArrayBuffer {
  const file = readFileSync(path.join(path.dirname(fileURLToPath(import.meta.url)), "parity", name));
  return Uint8Array.from(file).buffer;
}

/** The format with `header` and the numbers `numbers`, written by hand. */
function bytesOf(header: string, numbers: readonly number[] = []): ArrayBuffer {
  const text = new TextEncoder().encode(header);
  const first = Math.ceil((12 + text.length) / 4) * 4;
  const bytes = new Uint8Array(first + numbers.length * 4);
  const view = new DataView(bytes.buffer);
  bytes.set(new TextEncoder().encode("FWMB"));
  view.setUint32(4, 1, true);
  view.setUint32(8, text.length, true);
  bytes.set(text, 12);
  numbers.forEach((number, index) => view.setFloat32(first + index * 4, number, true));
  return bytes.buffer;
}

test("the reader gives the meshes the core wrote, by their Mesh Keys", () => {
  const { meshes, missing } = meshesFromBytes(goldenFile());

  expect(missing).toEqual(["0".repeat(32)]);
  expect(meshes.size).toBe(2);
  for (const key of meshes.keys()) {
    expect(key).toMatch(/^[0-9a-f]{32}$/);
  }
  const [wall, slab] = [...meshes.values()];

  const height = Math.fround(2.8);
  expect([...wall.positions]).toEqual([0, 0, 0, 4, 0, 0, 4, 0, height]);
  expect([...wall.normals].map((value) => value + 0)).toEqual([0, -1, 0, 0, -1, 0, 0, -1, 0]);
  expect([...wall.edges]).toEqual([0, 0, 0, 4, 0, 0, 4, 0, 0, 4, 0, height, 4, 0, height, 0, 0, 0]);
  // Every named face has one triangle.
  expect(wall.groups.map(({ name }) => name)).toEqual(
    expect.arrayContaining(["left", "right", "start", "end", "top", "bottom"]),
  );
  expect(wall.groups.map(({ start, count }) => [start, count])).toEqual(
    wall.groups.map((_, index) => [index * 3, 3]),
  );
  expect([...wall.indices]).toEqual(wall.groups.flatMap(() => [0, 1, 2]));

  expect([slab.positions.length, slab.normals.length, slab.edges.length]).toEqual([9, 9, 18]);
  expect(slab.groups.map(({ name }) => name)).toEqual(expect.arrayContaining(["top", "bottom"]));
  expect(slab.indices.length).toBe(slab.groups.length * 3);
});

test("the reader gives the floor plans the core wrote, by their Plan-Geometrie-Schlüssel", () => {
  const bytes = goldenFile("plan-meshes.bin");
  const { meshes, plans, missing } = meshesFromBytes(bytes);

  expect(missing).toEqual([]);
  expect(meshes.size).toBe(1);
  expect(plans.size).toBe(2);
  const [wall, slab] = [...plans.values()];
  const areas = [wall, slab].map((plan) => ({
    fills: plan.fills.map((polygon) => areaOf(trianglesOfPolygon(plan, polygon))),
    outlines: plan.outlines.map((polygon) => areaOf(trianglesOfPolygon(plan, polygon))),
    areas: plan.areas.map((polygon) => areaOf(trianglesOfPolygon(plan, polygon))),
  }));
  // The wall is 4 m long and 0.24 m thick, the slab 4 × 2 m.
  expect(areas[0].fills).toEqual([expect.closeTo(0.96, 5)]);
  expect(areas[0].outlines).toEqual([expect.closeTo(0.96, 5)]);
  expect(areas[1].fills).toEqual([expect.closeTo(7, 5)]);
  expect(areas[1].outlines).toEqual([expect.closeTo(8, 5)]);
  // The core names the area without the cut-out only where there is one (#664).
  expect(wall.areas).toBe(wall.outlines);
  expect(areas[1].areas).toEqual([expect.closeTo(7, 5)]);
  // The positions count from the first corner of the outline.
  for (const plan of [wall, slab]) {
    const [outline] = plan.outlines;
    expect([...trianglesOfPolygon(plan, outline).positions.slice(0, 2)]).toEqual([0, 0]);
    expect([plan.positions.buffer, plan.indices.buffer]).toEqual([bytes, bytes]);
  }
  expect(slab.anchor).toEqual([0, 1]);
});

test("floor plans that end too early are refused", () => {
  const bytes = goldenFile("plan-meshes.bin");
  for (let length = 0; length < bytes.byteLength; length += 7) {
    expect(() => meshesFromBytes(bytes.slice(0, length)), `the first ${length} bytes`).toThrow(
      "Die Mesh-Daten sind unvollständig.",
    );
  }
});

test("lengths of a floor plan that do not fit together are refused", () => {
  const plan = {
    geometryKey: "d4",
    anchor: [2600000.25, -1.5],
    fills: [{ firstVertex: 0, vertexCount: 3, start: 0, count: 3 }],
    outlines: [{ firstVertex: 3, vertexCount: 3, start: 3, count: 3 }],
    positions: { offset: 0, length: 12 },
    indices: { offset: 12, length: 6 },
  };
  const read = (change: object) => () =>
    meshesFromBytes(
      bytesOf(
        JSON.stringify({ meshes: [], missing: [], plans: [{ ...plan, ...change }] }),
        Array.from({ length: 18 }, () => 0),
      ),
    );
  const damaged = /^Die Mesh-Daten sind beschädigt/;
  expect(read({})().plans.get("d4")).toMatchObject({ anchor: plan.anchor, fills: plan.fills });

  expect(read({ anchor: undefined })).toThrow(damaged);
  expect(read({ positions: undefined })).toThrow(damaged);
  expect(read({ positions: { offset: 0, length: 11 }, indices: { offset: 11, length: 7 } })).toThrow(
    damaged,
  );
  expect(read({ positions: { offset: 0, length: 14 }, indices: { offset: 14, length: 4 } })).toThrow(
    damaged,
  );
  expect(read({ fills: [{ firstVertex: 4, vertexCount: 3, start: 0, count: 3 }] })).toThrow(damaged);
  expect(read({ fills: [{ firstVertex: 0, vertexCount: 3, start: 6, count: 3 }] })).toThrow(damaged);
  expect(read({ fills: [{ firstVertex: 0, vertexCount: 3, start: 0, count: 2 }] })).toThrow(damaged);
  expect(read({ areas: plan.fills })().plans.get("d4")?.areas).toEqual(plan.fills);
  expect(read({ areas: 1 })).toThrow(damaged);
  expect(read({ areas: [...plan.fills, ...plan.outlines] })).toThrow(damaged);
  expect(read({ areas: [{ firstVertex: 0, vertexCount: 3, start: 6, count: 3 }] })).toThrow(damaged);
});

test("the numbers lie in the bytes themselves, not in a copy", () => {
  const bytes = goldenFile();

  for (const mesh of meshesFromBytes(bytes).meshes.values()) {
    expect(mesh.positions).toBeInstanceOf(Float32Array);
    expect(mesh.indices).toBeInstanceOf(Uint32Array);
    for (const numbers of [mesh.positions, mesh.normals, mesh.indices, mesh.edges]) {
      expect(numbers.buffer).toBe(bytes);
    }
  }
});

test("bytes of another kind or version are refused", () => {
  const foreign = goldenFile();
  new Uint8Array(foreign).set(new TextEncoder().encode("glTF"));
  expect(() => meshesFromBytes(foreign)).toThrow("Das sind keine Mesh-Daten von Formwerk.");

  const newer = goldenFile();
  new DataView(newer).setUint32(4, 2, true);
  expect(() => meshesFromBytes(newer)).toThrow(
    "Die Mesh-Daten haben die Formatversion 2, lesbar ist nur 1.",
  );
});

test("bytes that end anywhere too early are refused", () => {
  const bytes = goldenFile();

  for (let length = 0; length < bytes.byteLength; length++) {
    expect(() => meshesFromBytes(bytes.slice(0, length)), `the first ${length} bytes`).toThrow(
      "Die Mesh-Daten sind unvollständig.",
    );
  }
});

/** The header of one mesh with sections of these lengths, one after the other. */
function headerOf(
  lengths: readonly [positions: number, normals: number, indices: number, edges: number],
  groups: readonly object[] = [],
): string {
  let offset = 0;
  const [positions, normals, indices, edges] = lengths.map((length) => {
    const section = { offset, length };
    offset += length;
    return section;
  });
  const mesh = { meshKey: "a1", groups, positions, normals, indices, edges };
  return JSON.stringify({ meshes: [mesh], missing: [] });
}

test("lengths that do not fit together are refused", () => {
  const numbers = Array.from({ length: 27 }, () => 0);
  const read = (header: string) => () => meshesFromBytes(bytesOf(header, numbers));
  const damaged = /^Die Mesh-Daten sind beschädigt/;
  expect(read(headerOf([9, 9, 3, 6]))().meshes.size).toBe(1);

  expect(read("{")).toThrow(damaged);
  expect(read("{}")).toThrow(damaged);
  expect(read("null")).toThrow(damaged);
  expect(read('{"meshes":[{"meshKey":"a1"}],"missing":[]}')).toThrow(damaged);
  expect(read('{"meshes":[],"missing":[]}')).toThrow(damaged);
  expect(read(headerOf([9, 9, 3, 6]).replace('"offset":9', '"offset":8'))).toThrow(damaged);
  expect(read(headerOf([6, 12, 3, 6]))).toThrow(damaged);
  expect(read(headerOf([9, 9, 6, 3]))).toThrow(damaged);
  expect(read(headerOf([9, 9, 3, 6], [{ name: "top", start: 3, count: 3 }]))).toThrow(damaged);
  expect(read(headerOf([28, 0, 0, 0]))).toThrow("Die Mesh-Daten sind unvollständig.");
  expect(read(headerOf([-3, 9, 3, 6]))).toThrow(damaged);
  expect(read(headerOf([1.5, 9, 3, 6]))).toThrow(damaged);
});
