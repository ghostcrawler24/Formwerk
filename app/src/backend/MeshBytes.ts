/**
 * The binary format of display meshes (#619) and of the triangles of the floor plan (#662), the answer of the core to `meshes(keys)`. The
 * core writes and documents it in `crates/application-orchestrator/src/scene/mesh_bytes.rs`;
 * here is the reader of the UI. The numbers stay where they are: every array of a mesh is a view
 * into the bytes, so the bytes are in memory as long as one of their meshes is.
 */

/** Where the vertices and triangles of a polygon lie in a {@link PlanGeometry}. */
export interface PlanPolygon {
  /** Its first vertex; the others follow in the order of its points. */
  readonly firstVertex: number;
  /** Number of its vertices, one per point. */
  readonly vertexCount: number;
  /** Position of its first index in `indices`. */
  readonly start: number;
  /** Number of its indices, three per triangle. */
  readonly count: number;
}

/** The triangles of the polygons of a component in the floor plan (#662). */
export interface PlanGeometry {
  /**
   * Where the positions count from, in project coordinates (metres), so that they stay exact as
   * 32 bit numbers however far the component lies from the origin.
   */
  readonly anchor: readonly [x: number, y: number];
  /** Vertex positions as consecutive x, y, from the anchor on. */
  readonly positions: Float32Array<ArrayBuffer>;
  /** Every three indices into the vertices form one triangle, counter-clockwise. */
  readonly indices: Uint32Array<ArrayBuffer>;
  /**
   * The cut areas, as many as the component has in `StoreyScene.cutPolygons` and in their order,
   * without the holes in them.
   */
  readonly fills: readonly PlanPolygon[];
  /**
   * The outlines, as many as it has in `StoreyScene.outlines` and in their order; those of a slab
   * with its cut-outs filled.
   */
  readonly outlines: readonly PlanPolygon[];
  /**
   * The outlines without the cut-outs in them, for a view that fills the component itself, as many
   * as `outlines` and in their order; the `outlines` themselves if none has a cut-out.
   */
  readonly areas: readonly PlanPolygon[];
}

/** The triangles of a display mesh on the faces of one name, with their Surface. */
export interface MeshFaceGroup {
  /**
   * Name of the faces: a side of the wall (`left`, `right`, `start`, `end`, `top`, `bottom`) or
   * of the slab (`top`, `bottom`, `edge-<n>`, `cutout-<k>-edge-<n>`), or a face inside it
   * (`boundary-<n>` between layer n and n + 1, `notch`, `slope-divider`).
   */
  readonly name: string;
  /** Position of the group's first index in `indices`. */
  readonly start: number;
  /** Number of the group's indices, three per triangle. */
  readonly count: number;
  /**
   * ID of the Surface the faces show (see the Storey's `surfaces`): that of their side, else
   * that of the layer's Building Material; `null` for none.
   */
  readonly surfaceId: string | null;
}

/** The geometry of a display mesh, in project coordinates (metres) with Z up. */
export interface MeshGeometry {
  /** Vertex positions as consecutive x, y, z. */
  readonly positions: Float32Array<ArrayBuffer>;
  /** Unit normal per vertex as consecutive x, y, z. */
  readonly normals: Float32Array<ArrayBuffer>;
  /** Every three indices into the vertices form one triangle. */
  readonly indices: Uint32Array<ArrayBuffer>;
  /**
   * The triangles by the name of the faces they lie on, each group with the Surface it shows:
   * ranges of `indices` one after the other that together hold every triangle once.
   */
  readonly groups: readonly MeshFaceGroup[];
  /** The model edges as line segments: x, y, z of both ends, six numbers per segment. */
  readonly edges: Float32Array<ArrayBuffer>;
}

/** What `BackendClient.meshes` finds. */
export interface FoundMeshes {
  /** The geometry of every mesh the backend holds, by Mesh Key, in the order of the keys. */
  readonly meshes: ReadonlyMap<string, MeshGeometry>;
  /**
   * The triangles of the floor plan of every component the backend holds, by
   * Plan-Geometrie-Schlüssel (`ScenePlanKey.geometryKey`), in the order of the keys.
   */
  readonly plans: ReadonlyMap<string, PlanGeometry>;
  /** The keys the backend does not know (any more), each once. */
  readonly missing: readonly string[];
}

/** What the bytes start with. */
const IDENTIFIER = "FWMB";
/** The version of the format, the only one it reads. */
const VERSION = 1;
/** The bytes before the header: identifier, version and length of the header. */
const BEFORE_HEADER = 12;
/** The bytes of a number. */
const NUMBER = 4;

/** Where the numbers of a section lie, both counted in numbers from the first one. */
interface Section {
  readonly offset: number;
  readonly length: number;
}

/** The JSON header, if the bytes are what the core wrote. */
interface Header {
  readonly meshes: readonly {
    readonly meshKey: string;
    readonly groups: readonly MeshFaceGroup[];
    readonly positions: Section;
    readonly normals: Section;
    readonly indices: Section;
    readonly edges: Section;
  }[];
  readonly missing: readonly string[];
  /** Only if there are any. */
  readonly plans?: readonly {
    readonly geometryKey: string;
    readonly anchor: readonly [number, number];
    readonly fills: readonly PlanPolygon[];
    readonly outlines: readonly PlanPolygon[];
    /** Only if they are not the `outlines`. */
    readonly areas?: readonly PlanPolygon[];
    readonly positions: Section;
    readonly indices: Section;
  }[];
}

/**
 * The meshes and floor plans in `bytes`. Throws an `Error` with a text for the user for bytes that are none, have
 * another version of the format or are cut off or damaged, instead of giving wrong numbers.
 *
 * The typed arrays read in the byte order of the computer, which is little endian like the
 * format on everything a webview runs on.
 */
export function meshesFromBytes(bytes: ArrayBuffer): FoundMeshes {
  const view = new DataView(bytes);
  const has = (length: number) => {
    if (bytes.byteLength < length) {
      throw new Error("Die Mesh-Daten sind unvollständig.");
    }
  };
  has(4);
  if (new TextDecoder().decode(new Uint8Array(bytes, 0, 4)) !== IDENTIFIER) {
    throw new Error("Das sind keine Mesh-Daten von Formwerk.");
  }
  has(8);
  const version = view.getUint32(4, true);
  if (version !== VERSION) {
    throw new Error(
      `Die Mesh-Daten haben die Formatversion ${version}, lesbar ist nur ${VERSION}.`,
    );
  }
  has(BEFORE_HEADER);
  const headerLength = view.getUint32(8, true);
  const firstNumber = Math.ceil((BEFORE_HEADER + headerLength) / NUMBER) * NUMBER;
  has(firstNumber);
  const header = headerIn(new Uint8Array(bytes, BEFORE_HEADER, headerLength));

  let read = 0;
  /** The place of `section`, which must be the next one, in bytes. */
  const placeOf = ({ offset, length }: Section): number => {
    if (offset !== read || !Number.isSafeInteger(length) || length < 0) {
      throw damaged("Die Abschnitte schließen nicht aneinander an");
    }
    const place = firstNumber + read * NUMBER;
    has(place + length * NUMBER);
    read += length;
    return place;
  };
  const floats = (section: Section) =>
    new Float32Array(bytes, placeOf(section), section.length);

  const meshes = new Map<string, MeshGeometry>();
  for (const { meshKey, groups, positions, normals, indices, edges } of header.meshes) {
    // In the order in which they lie in the bytes.
    const mesh: MeshGeometry = {
      positions: floats(positions),
      normals: floats(normals),
      indices: new Uint32Array(bytes, placeOf(indices), indices.length),
      groups,
      edges: floats(edges),
    };
    if (!fitsTogether(mesh)) {
      throw damaged(`Die Längen des Mesh „${meshKey}“ passen nicht zusammen`);
    }
    meshes.set(meshKey, mesh);
  }
  const plans = new Map<string, PlanGeometry>();
  for (const { geometryKey, positions, indices, ...named } of header.plans ?? []) {
    const { anchor, fills, outlines, areas = outlines } = named;
    const plan: PlanGeometry = {
      anchor,
      positions: floats(positions),
      indices: new Uint32Array(bytes, placeOf(indices), indices.length),
      fills,
      outlines,
      areas,
    };
    if (!planFitsTogether(plan)) {
      throw damaged(`Die Längen des Grundrisses „${geometryKey}“ passen nicht zusammen`);
    }
    plans.set(geometryKey, plan);
  }
  if (firstNumber + read * NUMBER !== bytes.byteLength) {
    throw damaged("Nach dem letzten Mesh folgen weitere Bytes");
  }
  return { meshes, plans, missing: header.missing };
}

/** The header in `bytes`, with every field it must have. */
function headerIn(bytes: Uint8Array<ArrayBuffer>): Header {
  let header: Partial<Header> | null;
  try {
    header = JSON.parse(new TextDecoder().decode(bytes)) as Partial<Header> | null;
  } catch {
    throw damaged("Der Header ist kein JSON");
  }
  const complete =
    Array.isArray(header?.meshes) &&
    Array.isArray(header.missing) &&
    (header.meshes as Partial<Header["meshes"][number]>[]).every(
      (mesh) =>
        typeof mesh?.meshKey === "string" &&
        Array.isArray(mesh.groups) &&
        [mesh.positions, mesh.normals, mesh.indices, mesh.edges].every(Boolean),
    ) &&
    (header.plans === undefined ||
      (Array.isArray(header.plans) &&
        (header.plans as Partial<NonNullable<Header["plans"]>[number]>[]).every(
          (plan) =>
            typeof plan?.geometryKey === "string" &&
            [plan.anchor, plan.fills, plan.outlines, plan.areas ?? []].every(Array.isArray) &&
            [plan.positions, plan.indices].every(Boolean),
        )));
  if (!complete) {
    throw damaged("Dem Header fehlen Angaben");
  }
  return header as Header;
}

/** Whether the lengths of `mesh` make whole vertices, triangles and segments. */
function fitsTogether({ positions, normals, indices, groups, edges }: MeshGeometry): boolean {
  return (
    positions.length % 3 === 0 &&
    normals.length === positions.length &&
    indices.length % 3 === 0 &&
    edges.length % 6 === 0 &&
    groups.every(({ start, count }) => start >= 0 && count >= 0 && start + count <= indices.length)
  );
}

/** Whether the lengths of `plan` make whole points and triangles and its polygons lie in them. */
function planFitsTogether(plan: PlanGeometry): boolean {
  const { positions, indices, fills, outlines, areas } = plan;
  const within = (start: number, count: number, length: number) =>
    start >= 0 && count >= 0 && start + count <= length;
  return (
    positions.length % 2 === 0 &&
    indices.length % 3 === 0 &&
    areas.length === outlines.length &&
    [...fills, ...outlines, ...areas].every(
      ({ firstVertex, vertexCount, start, count }) =>
        within(firstVertex, vertexCount, positions.length / 2) &&
        within(start, count, indices.length) &&
        count % 3 === 0,
    )
  );
}

/** The triangles of one polygon, ready for a buffer of its own. */
export interface PolygonTriangles {
  /** Its points as consecutive x, y, from the anchor of its component on. */
  readonly positions: Float32Array<ArrayBuffer>;
  /** Every three indices into these points form one triangle, counter-clockwise. */
  readonly indices: Uint32Array<ArrayBuffer>;
}

/**
 * The triangles of `polygon`, one of the `fills`, `outlines` or `areas` of `plan`. Its positions are
 * a view into those of `plan`, its indices are its own.
 */
export function trianglesOfPolygon(plan: PlanGeometry, polygon: PlanPolygon): PolygonTriangles {
  const { firstVertex, vertexCount, start, count } = polygon;
  return {
    positions: plan.positions.subarray(2 * firstVertex, 2 * (firstVertex + vertexCount)),
    indices: plan.indices.slice(start, start + count).map((index) => index - firstVertex),
  };
}

function damaged(reason: string): Error {
  return new Error(`Die Mesh-Daten sind beschädigt: ${reason}.`);
}
