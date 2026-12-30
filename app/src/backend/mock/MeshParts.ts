/*
 * The promoted details (`part`, ADR 0022) in the scenes of the mock (#646), like
 * `SceneMesh.parts` of the core: which faces of the mesh of a window are whose. A `part` stands in
 * the Bauteil-Liste of the project with its host and the name of its detail
 * ({@link MockListedComponent.detail}); only „Detail fördern“ puts it there.
 */

import type { ParameterValue, SceneMesh, SceneMeshPart } from "../BackendClient";
import type { MockMesh } from "./Meshes";
import type { MockProjectState } from "./MockProject";
import { undrawnAmong } from "./Undrawn";

/** The groups of the mesh each detail has, by its name, like `opening_details` of the kernel. */
const DETAIL_GROUPS: Readonly<Record<string, readonly string[]>> = {
  frame: ["frame", "mullion", "transom", "sash"],
  glazing: ["glass"],
  "sill-interior": ["sill-interior"],
  "sill-exterior": ["sill-exterior"],
  "door-frame": ["door-frame"],
  leaf: ["leaf", "leaf-glass"],
};

/**
 * The box `mesh` of a window with the values `values` in the groups the core names: its top and its
 * reveals are the frame, its bottom the sills it has, its two long faces the glass. An empty
 * window has only its sills. The mock draws no more of a window than this box.
 */
export function withDetailGroups(
  mesh: MockMesh,
  values: Readonly<Record<string, ParameterValue | null | undefined>>,
): MockMesh {
  const sills = [
    ...(values.sillInterior === true ? ["sill-interior"] : []),
    ...(values.sillExterior === true ? ["sill-exterior"] : []),
  ];
  const empty = values.windowKind === "empty";
  // One name per triangle, two per face: top, bottom, then the sides, the long ones first and
  // third (see `mockWallMesh`).
  const names = Array.from({ length: mesh.indices.length / 3 }, (_, triangle) => {
    const face = Math.floor(triangle / 2);
    if (empty || (face === 1 && sills.length > 0)) {
      return sills[triangle % sills.length]!;
    }
    return face === 2 || face === 4 ? "glass" : "frame";
  });
  const indices: number[] = [];
  const groups = [...new Set(names)].map((name) => {
    const start = indices.length;
    names.forEach((other, triangle) => {
      if (other === name) {
        indices.push(...mesh.indices.slice(triangle * 3, triangle * 3 + 3));
      }
    });
    return { name, start, count: indices.length - start, surfaceId: null };
  });
  return { ...mesh, indices, groups };
}

/**
 * `mesh` with the promoted details of its component in `state`, each with its groups in the mesh
 * and the AI Access it has of its own or through its opening. Of two of one detail only the first
 * counts, as in the core; `mesh` as it is without any.
 */
export function withParts(state: MockProjectState, mesh: MockMesh): MockMesh {
  const details = new Set<string>();
  const parts = undrawnAmong(state.components).flatMap(({ id, hostId, detail }): SceneMeshPart[] => {
    if (hostId !== mesh.entityId || detail === undefined || details.has(detail)) {
      return [];
    }
    details.add(detail);
    const own = DETAIL_GROUPS[detail] ?? [];
    const groups = [...new Set(mesh.groups.map(({ name }) => name))].filter((name) =>
      own.includes(name),
    );
    const locked = state.lockedForAi.has(id) || state.lockedForAi.has(mesh.entityId);
    return groups.length === 0
      ? []
      : [{ entityId: id, groups, aiAccess: locked ? "locked" : "free" }];
  });
  return parts.length === 0 ? mesh : { ...mesh, parts };
}

/** The IDs of the components `mesh` shows: its own and its promoted details. */
export function shownIn(mesh: Pick<SceneMesh, "entityId" | "parts">): string[] {
  return [mesh.entityId, ...(mesh.parts ?? []).map(({ entityId }) => entityId)];
}

/**
 * The components whose shapes come from a base state with the meshes `meshes`: those among
 * `fromBase` and the openings of the promoted details among them, like in the core.
 */
export function withTheirOpenings(
  fromBase: ReadonlySet<string>,
  meshes: readonly SceneMesh[],
): ReadonlySet<string> {
  return new Set([
    ...fromBase,
    ...meshes
      .filter((mesh) => shownIn(mesh).some((id) => fromBase.has(id)))
      .map(({ entityId }) => entityId),
  ]);
}
