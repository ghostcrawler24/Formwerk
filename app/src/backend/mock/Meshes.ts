/**
 * The mesh store of the mock (#620). Like the core it answers `meshes(keys)` with the geometry of
 * every mesh its scenes named by a Mesh Key, in the binary format of the core; `derivedState` puts
 * in the meshes of the project, of a comparison, a branch and a merge, `aiOpenSet` those of the
 * preview of the AI. The mock builds no solids, so the model edges come from
 * the mesh, by the angle between its faces. Under the Plan-Geometrie-Schlüssel (#662) it answers
 * with the triangles of the floor plan of a component, cut when they are asked for.
 *
 * Like in the core a mesh of an answer only names its geometry (#623). In the state of the mock it
 * has the numbers itself ({@link MockMesh}): its changes move and rebuild them.
 */

import type {
  FoundMeshes,
  MeshFaceGroup,
  MeshGeometry,
  PlanGeometry,
  PlanPolygon,
  ProjectState,
  SceneMesh,
  StoreyScene,
} from "../BackendClient";
import { signedArea } from "../../plan/Polygon";
import { trianglesOf } from "../../viewport/Triangulation";

/** A display mesh of the state of the mock: with its numbers, as in `MeshGeometry`. */
export interface MockMesh extends SceneMesh {
  positions: number[];
  normals: number[];
  indices: number[];
  groups: { -readonly [Field in keyof MeshFaceGroup]: MeshFaceGroup[Field] }[];
}

/** The scene of a Storey in the state of the mock. */
export interface MockStoreyScene extends StoreyScene {
  meshes: MockMesh[];
}

/** The project in the state of the mock; its scene of all Storeys comes with an answer. */
export interface MockContent extends ProjectState {
  scenes: MockStoreyScene[];
}

/**
 * `project` as the state of the mock keeps it. The changes of the mock make it of the meshes of
 * the state before, so its meshes have their numbers; one without is a mistake of the mock.
 */
export function mockContent(project: ProjectState): MockContent {
  if (!hasNumbers(project)) {
    throw new Error("A mesh in the state of the mock has no numbers.");
  }
  return project;
}

function hasNumbers(project: ProjectState): project is MockContent {
  return project.scenes.every(({ meshes }) => meshes.every(isMockMesh));
}

function isMockMesh(mesh: SceneMesh): mesh is MockMesh {
  return "positions" in mesh;
}

/** The points of a polygon in project coordinates (metres). */
type Ring = readonly (readonly [x: number, y: number])[];

/** The polygons of a component in the floor plan. */
export interface MockPlanPolygons {
  readonly fills: readonly Ring[];
  readonly outlines: readonly Ring[];
  /** The cut-outs in its outline, if it has any: those of a slab. */
  readonly cutouts?: readonly Ring[];
}

export class MockMeshes {
  readonly #meshes = new Map<string, MockMesh>();
  readonly #plans = new Map<string, MockPlanPolygons>();

  /** Keeps the polygons of a component under its Plan-Geometrie-Schlüssel. */
  holdPlan(geometryKey: string, polygons: MockPlanPolygons): void {
    if (!this.#plans.has(geometryKey)) {
      this.#plans.set(geometryKey, polygons);
    }
  }

  /** Keeps the geometry of `mesh` under its Mesh Key; returns the mesh of an answer that names it. */
  hold(mesh: MockMesh): SceneMesh {
    if (!this.#meshes.has(mesh.meshKey)) {
      this.#meshes.set(mesh.meshKey, mesh);
    }
    const { positions: _p, normals: _n, indices: _i, groups: _g, ...named } = mesh;
    return named;
  }

  /**
   * `scene` as the core answers it: its meshes only name their geometry, which is kept here. A
   * mesh without numbers stays as it is.
   */
  named<Scene extends { meshes: SceneMesh[] }>(scene: Scene): Scene {
    return {
      ...scene,
      meshes: scene.meshes.map((mesh) => (isMockMesh(mesh) ? this.hold(mesh) : mesh)),
    };
  }

  /** The answer of the core to `meshes(keys)`, see {@link meshBytes}. */
  bytes(keys: readonly string[]): ArrayBuffer {
    const meshes = new Map<string, MeshGeometry>();
    const plans = new Map<string, PlanGeometry>();
    const missing: string[] = [];
    for (const key of new Set(keys)) {
      const mesh = this.#meshes.get(key);
      const plan = this.#plans.get(key);
      if (mesh !== undefined) {
        meshes.set(key, geometryOf(mesh));
      } else if (plan !== undefined) {
        plans.set(key, planGeometryOf(plan));
      } else {
        missing.push(key);
      }
    }
    return meshBytes({ meshes, plans, missing });
  }
}

function geometryOf({ positions, normals, indices, groups }: MockMesh): MeshGeometry {
  return {
    positions: Float32Array.from(positions),
    normals: Float32Array.from(normals),
    indices: Uint32Array.from(indices),
    groups,
    edges: Float32Array.from(edgesOf(positions, indices)),
  };
}

/**
 * The triangles of `fills` and `outlines`, and of the outlines without `cutouts`, as the core gives
 * them, from their first point on.
 */
function planGeometryOf({ fills, outlines, cutouts = [] }: MockPlanPolygons): PlanGeometry {
  const [x0, y0] = [...outlines, ...fills].flat()[0] ?? [0, 0];
  const positions: number[] = [];
  const indices: number[] = [];
  const add = (points: Ring, holes: readonly Ring[]): PlanPolygon => {
    const corners = [points, ...holes].flat();
    const firstVertex = positions.length / 2;
    const start = indices.length;
    positions.push(...corners.flatMap(([x, y]) => [x - x0, y - y0]));
    const clockwise = signedArea(points.map((point) => ({ point, bulge: 0 }))) < 0;
    for (const [a, b, c] of points.length < 3 ? [] : trianglesOf(points, holes)) {
      indices.push(...(clockwise ? [a, c, b] : [a, b, c]).map((index) => firstVertex + index));
    }
    return { firstVertex, vertexCount: corners.length, start, count: indices.length - start };
  };
  const whole = (points: Ring) => add(points, []);
  const drawn = { fills: fills.map(whole), outlines: outlines.map(whole) };
  const areas =
    cutouts.length === 0 ? drawn.outlines : outlines.map((points) => add(points, cutouts));
  return {
    anchor: [x0, y0],
    positions: Float32Array.from(positions),
    indices: Uint32Array.from(indices),
    ...drawn,
    areas,
  };
}

/**
 * `found` in the binary format of display meshes (#619), as the core writes it in
 * `crates/application-orchestrator/src/scene/mesh_bytes.rs`; `MeshBytes.ts` reads it.
 */
export function meshBytes({ meshes, plans, missing }: FoundMeshes): ArrayBuffer {
  let count = 0;
  const section = ({ length }: { length: number }) => {
    const offset = count;
    count += length;
    return { offset, length };
  };
  const header = new TextEncoder().encode(
    JSON.stringify({
      meshes: [...meshes].map(([meshKey, { groups, positions, normals, indices, edges }]) => ({
        meshKey,
        groups,
        positions: section(positions),
        normals: section(normals),
        indices: section(indices),
        edges: section(edges),
      })),
      missing,
      // Left out if there is none, as the core does it.
      ...(plans.size > 0 && {
        plans: [...plans].map(([geometryKey, { anchor, fills, outlines, areas, ...numbers }]) => ({
          geometryKey,
          anchor,
          fills,
          outlines,
          ...(areas !== outlines && { areas }),
          positions: section(numbers.positions),
          indices: section(numbers.indices),
        })),
      }),
    }),
  );
  // Identifier, version and length of the header, then the numbers from a multiple of 4 on.
  const beforeHeader = 12;
  const firstNumber = Math.ceil((beforeHeader + header.length) / 4) * 4;
  const buffer = new ArrayBuffer(firstNumber + count * 4);
  const bytes = new Uint8Array(buffer);
  const view = new DataView(buffer);
  bytes.set(new TextEncoder().encode("FWMB"));
  view.setUint32(4, 1, true);
  view.setUint32(8, header.length, true);
  bytes.set(header, beforeHeader);
  let place = firstNumber;
  const sections = [
    ...[...meshes.values()].flatMap((mesh) => [
      mesh.positions,
      mesh.normals,
      mesh.indices,
      mesh.edges,
    ]),
    ...[...plans.values()].flatMap((plan) => [plan.positions, plan.indices]),
  ];
  for (const numbers of sections) {
    bytes.set(new Uint8Array(numbers.buffer, numbers.byteOffset, numbers.byteLength), place);
    place += numbers.byteLength;
  }
  return buffer;
}

type Vector = readonly [number, number, number];

/** The cosine of the angle between two faces up to which their common edge is none: 1°. */
const FLAT = Math.cos(Math.PI / 180);

/**
 * The edges of a mesh as the 3D view found them with `EdgesGeometry` of three.js: every side of a
 * triangle that no other shares, and those between two triangles with more than 1° between them.
 * Corners at the same place (to 0.1 mm) count as one, since each face has its own.
 */
function edgesOf(positions: readonly number[], indices: readonly number[]): number[] {
  const edges: number[] = [];
  const cornerAt = (index: number): Vector => [
    positions[index * 3],
    positions[index * 3 + 1],
    positions[index * 3 + 2],
  ];
  const nameOf = (corner: Vector) => corner.map((value) => Math.round(value * 1e4)).join(",");
  /** The sides met once so far, by the names of their corners, with the normal of the triangle. */
  const open = new Map<string, { from: Vector; to: Vector; normal: Vector }>();
  for (let first = 0; first < indices.length; first += 3) {
    const corners = [0, 1, 2].map((corner) => cornerAt(indices[first + corner]));
    const names = corners.map(nameOf);
    if (new Set(names).size < 3) {
      continue;
    }
    const normal = normalOf(corners);
    for (let side = 0; side < 3; side++) {
      const next = (side + 1) % 3;
      const [from, to] = [corners[side], corners[next]];
      const other = open.get(`${names[next]}|${names[side]}`);
      if (other === undefined) {
        open.set(`${names[side]}|${names[next]}`, { from, to, normal });
        continue;
      }
      open.delete(`${names[next]}|${names[side]}`);
      const cosine = normal.reduce((sum, value, axis) => sum + value * other.normal[axis], 0);
      if (cosine <= FLAT) {
        edges.push(...from, ...to);
      }
    }
  }
  for (const { from, to } of open.values()) {
    edges.push(...from, ...to);
  }
  return edges;
}

/** The unit normal of the triangle `corners`. */
function normalOf([a, b, c]: readonly Vector[]): Vector {
  const [ux, uy, uz] = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
  const [vx, vy, vz] = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
  const [x, y, z] = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
  const length = Math.hypot(x, y, z) || 1;
  return [x / length, y / length, z / length];
}
