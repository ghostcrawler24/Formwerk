import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

import { meshesFromBytes } from "../src/backend/MeshBytes";

/*
 * Das Binärformat der Anzeige-Meshes (#619): Der Rust-Test
 * `crates/application-orchestrator/tests/mesh_bytes.rs` schreibt die Antwort von `meshes(keys)` für
 * ein kleines Projekt als Golden File (Paritäts-Seam, ADR 0001); hier liest sie der Leser der UI.
 * Das Projekt hat eine Wand von (0, 0) nach (4, 0), 2,80 m hoch, und eine Decke. Die Fake-Engine
 * baut je Bauteil ein Dreieck: bei der Wand Anfang und Ende der Achse und darüber das Ende oben.
 */

/** The Golden File as the webview gets an answer: an `ArrayBuffer` of its own. */
function goldenFile(): ArrayBuffer {
  const file = readFileSync(path.join(path.dirname(fileURLToPath(import.meta.url)), "parity/meshes.bin"));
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
