import { BufferAttribute, BufferGeometry } from "three";

import type { BuiltMesh } from "./MeshTable";
import type { ViewportMeshPart } from "./ViewportTypes";

/** What a mesh says of the components it shows: its own and the promoted details in it (#646). */
interface MeshOwners {
  readonly entityId: string;
  readonly parts?: readonly ViewportMeshPart[] | null;
}

/** The IDs of the components `mesh` shows: its own, then its promoted details. */
export function componentsOf(mesh: MeshOwners): string[] {
  return [mesh.entityId, ...(mesh.parts ?? []).map(({ entityId }) => entityId)];
}

/**
 * The component each of the groups `groups` of `mesh` belongs to: the promoted detail that names
 * it, otherwise the component of the mesh.
 */
export function ownersOf(mesh: MeshOwners, groups: readonly { readonly name: string }[]): string[] {
  return groups.map(
    ({ name }) =>
      mesh.parts?.find((part) => part.groups.includes(name))?.entityId ?? mesh.entityId,
  );
}

/** The opening of every promoted detail in `meshes`, by the ID of the detail. */
export function hostsOfParts(meshes: readonly MeshOwners[]): ReadonlyMap<string, string> {
  return new Map(
    meshes.flatMap(({ entityId, parts }) =>
      (parts ?? []).map((part) => [part.entityId, entityId] as const),
    ),
  );
}

/**
 * `ids` with the openings of the promoted details among them: in a floor plan a detail has no
 * lines of its own, so its opening stands for it. `ids` itself without such a detail.
 */
export function withHosts(
  ids: ReadonlySet<string>,
  hosts: ReadonlyMap<string, string>,
): ReadonlySet<string> {
  const added = [...ids].flatMap((id) => hosts.get(id) ?? []);
  return added.length === 0 ? ids : new Set([...ids, ...added]);
}

/**
 * `marks` with one for the opening, by `hosts`, of each promoted detail among them that has none
 * itself, for a floor plan (see {@link withHosts}): `change`, as something in the opening changed, whatever was
 * done to the detail. `marks` itself without such a detail.
 */
export function withHostMarks<Mark extends { readonly entityId: string; readonly change: string }>(
  marks: readonly Mark[],
  hosts: ReadonlyMap<string, string>,
  change: Mark["change"],
): readonly Mark[] {
  const marked = new Set(marks.map(({ entityId }) => entityId));
  const added: Mark[] = [];
  for (const mark of marks) {
    const host = hosts.get(mark.entityId);
    if (host !== undefined && !marked.has(host)) {
      marked.add(host);
      added.push({ ...mark, entityId: host, change });
    }
  }
  return added.length === 0 ? marks : [...marks, ...added];
}

/** What a view draws of one component in a mesh; see {@link piecesOf}. */
export interface MeshPiece {
  readonly entityId: string;
  readonly faces: BufferGeometry;
  readonly edges: BufferGeometry;
  /** Whether the geometry is the piece's own, for the view to free, not that of the mesh. */
  readonly owned: boolean;
}

/**
 * `built`, the geometry of `mesh`, by the components it shows, each for itself: whole without
 * promoted details; with some, each detail and what is left to the component of the mesh as
 * geometry of its own, with the model edges between its corners. Only those `wanted` names.
 */
export function piecesOf(
  mesh: MeshOwners,
  built: BuiltMesh,
  wanted: (entityId: string) => boolean,
): MeshPiece[] {
  if ((mesh.parts ?? []).length === 0) {
    const { faces, edges } = built;
    return wanted(mesh.entityId) ? [{ entityId: mesh.entityId, faces, edges, owned: false }] : [];
  }
  const owners = ownersOf(mesh, built.groups);
  return componentsOf(mesh)
    .filter(wanted)
    .flatMap((entityId) => {
      const own = built.groups.filter((_, index) => owners[index] === entityId);
      return own.length === 0
        ? []
        : [{ entityId, faces: facesOf(built, own), edges: edgesOf(built, own), owned: true }];
    });
}

/** Whether triangle `faceIndex`, by its place in the indices, is in the group. */
export function hasFace(
  { start, count }: { readonly start: number; readonly count: number },
  faceIndex: number,
): boolean {
  return faceIndex * 3 >= start && faceIndex * 3 < start + count;
}

/** The corners of the faces in `groups`, three per triangle, as places in the vertices. */
export function cornersOf(
  { faces }: Pick<BuiltMesh, "faces">,
  groups: BuiltMesh["groups"],
): number[] {
  const indices = faces.getIndex()!.array;
  return groups.flatMap(({ start, count }) => Array.from(indices.slice(start, start + count)));
}

function facesOf(built: BuiltMesh, groups: BuiltMesh["groups"]): BufferGeometry {
  const corners = cornersOf(built, groups);
  const geometry = new BufferGeometry();
  for (const name of ["position", "normal"]) {
    const { array } = built.faces.getAttribute(name);
    const values = corners.flatMap((corner) => [0, 1, 2].map((axis) => array[corner * 3 + axis]!));
    geometry.setAttribute(name, new BufferAttribute(Float32Array.from(values), 3));
  }
  return geometry;
}

function edgesOf(built: BuiltMesh, groups: BuiltMesh["groups"]): BufferGeometry {
  // The same place to 0.1 mm: every face has corners of its own.
  const placeOf = (array: ArrayLike<number>, vertex: number) =>
    [0, 1, 2].map((axis) => Math.round(array[vertex * 3 + axis]! * 1e4)).join(",");
  const positions = built.faces.getAttribute("position").array;
  const places = new Set(cornersOf(built, groups).map((corner) => placeOf(positions, corner)));
  const ends = built.edges.getAttribute("position").array;
  const segments: number[] = [];
  for (let vertex = 0; vertex * 3 + 5 < ends.length; vertex += 2) {
    if (places.has(placeOf(ends, vertex)) && places.has(placeOf(ends, vertex + 1))) {
      segments.push(...ends.slice(vertex * 3, vertex * 3 + 6));
    }
  }
  return new BufferGeometry().setAttribute(
    "position",
    new BufferAttribute(Float32Array.from(segments), 3),
  );
}
