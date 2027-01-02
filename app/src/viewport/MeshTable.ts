import { BufferAttribute, BufferGeometry } from "three";

import type { ViewportMesh } from "./ViewportTypes";

/**
 * The triangles of a mesh on the faces of one name (e.g. `left`, `top`): a range of its
 * indices with its Surface. A `MeshFaceGroup` of `BackendClient` is one.
 */
export interface ModelFaceGroup {
  readonly name: string;
  /** Position of the first index in `indices`. */
  readonly start: number;
  /** Number of indices, three per triangle. */
  readonly count: number;
  /** ID of the Surface the faces show; `null`: none. */
  readonly surfaceId?: string | null;
}

/**
 * The geometry of a display mesh in project coordinates (metres), as the mesh store of the UI
 * holds it under its Mesh Key. A `MeshGeometry` of `BackendClient` is one. The viewport draws
 * from these arrays without a copy and does not change them.
 */
export interface ModelGeometry {
  /** Vertex positions as consecutive x, y, z. */
  readonly positions: Float32Array<ArrayBuffer>;
  /** Unit normal per vertex as consecutive x, y, z. */
  readonly normals: Float32Array<ArrayBuffer>;
  /** Every three indices into the vertices form one triangle. */
  readonly indices: Uint32Array<ArrayBuffer>;
  /** The triangles by the faces they lie on; empty: the whole mesh shows one Surface. */
  readonly groups: readonly ModelFaceGroup[];
  /** The model edges as line segments: x, y, z of both ends, six numbers per segment. */
  readonly edges: Float32Array<ArrayBuffer>;
}

/** The geometry of three.js under a Mesh Key: the faces, by their groups, and the edges. */
export interface BuiltMesh {
  readonly faces: BufferGeometry;
  readonly edges: BufferGeometry;
  readonly groups: readonly ModelFaceGroup[];
}

/** What it draws of a mesh whose geometry it does not get: nothing. */
const NOTHING: BuiltMesh = build({
  positions: new Float32Array(),
  normals: new Float32Array(),
  indices: new Uint32Array(),
  groups: [],
  edges: new Float32Array(),
});

/**
 * The geometry of three.js by Mesh Key (#621): built once when a mesh first needs it, shared by
 * all meshes with the key, and freed as soon as {@link keep} does not name the key any more. It
 * depends on nothing but the key: colours, textures and their size are up to the materials.
 */
export class MeshTable {
  readonly #geometryOf: (meshKey: string) => ModelGeometry | undefined;
  readonly #meshes = new Map<string, BuiltMesh>();
  #built = 0;

  /** With `geometryOf`, which gives the geometry under a Mesh Key where it has it. */
  constructor(geometryOf: (meshKey: string) => ModelGeometry | undefined) {
    this.#geometryOf = geometryOf;
  }

  /** How many meshes it has built so far, for tests. */
  get built(): number {
    return this.#built;
  }

  /** The meshes it holds, by Mesh Key, in the order in which they were built. */
  get meshes(): ReadonlyMap<string, BuiltMesh> {
    return this.#meshes;
  }

  /**
   * The geometry of `mesh`, built if it is not there yet. A mesh only names its geometry (#623):
   * where `geometryOf` does not have it, there is nothing to draw until it is asked again.
   */
  get({ meshKey }: ViewportMesh): BuiltMesh {
    const there = this.#meshes.get(meshKey);
    if (there !== undefined) {
      return there;
    }
    const geometry = this.#geometryOf(meshKey);
    if (geometry === undefined) {
      return NOTHING;
    }
    const built = build(geometry);
    this.#built += 1;
    this.#meshes.set(meshKey, built);
    return built;
  }

  /** Frees every mesh whose key is not in `meshKeys`. */
  keep(meshKeys: ReadonlySet<string>): void {
    for (const [meshKey, { faces, edges }] of this.#meshes) {
      if (!meshKeys.has(meshKey)) {
        faces.dispose();
        edges.dispose();
        this.#meshes.delete(meshKey);
      }
    }
  }
}

/** Builds the faces and the model edges of `geometry`. */
function build({ positions, normals, indices, groups, edges: segments }: ModelGeometry): BuiltMesh {
  const faces = new BufferGeometry();
  faces.setAttribute("position", new BufferAttribute(positions, 3));
  faces.setAttribute("normal", new BufferAttribute(normals, 3));
  faces.setAttribute("uv", new BufferAttribute(boxMappingUvs(positions, normals), 2));
  faces.setIndex(new BufferAttribute(indices, 1));
  groups.forEach(({ start, count }, index) => faces.addGroup(start, count, index));

  const edges = new BufferGeometry();
  edges.setAttribute("position", new BufferAttribute(segments, 3));
  return { faces, edges, groups };
}

/**
 * Texture coordinates by box mapping: each vertex is projected along the main axis of its
 * normal onto the plane of the other two (x and y for a face looking up or down, y and z
 * along x, x and z along y), in metres; the texture of a Surface repeats in its size. Two
 * numbers per vertex of `positions` and `normals` (three each).
 */
export function boxMappingUvs(
  positions: ArrayLike<number>,
  normals: ArrayLike<number>,
): Float32Array<ArrayBuffer> {
  const count = Math.floor(positions.length / 3);
  const uvs = new Float32Array(count * 2);
  for (let vertex = 0; vertex < count; vertex += 1) {
    const x = positions[vertex * 3] ?? 0;
    const y = positions[vertex * 3 + 1] ?? 0;
    const z = positions[vertex * 3 + 2] ?? 0;
    const nx = Math.abs(normals[vertex * 3] ?? 0);
    const ny = Math.abs(normals[vertex * 3 + 1] ?? 0);
    const nz = Math.abs(normals[vertex * 3 + 2] ?? 0);
    const [u, v] = nz >= nx && nz >= ny ? [x, y] : nx >= ny ? [y, z] : [x, z];
    uvs[vertex * 2] = u;
    uvs[vertex * 2 + 1] = v;
  }
  return uvs;
}
