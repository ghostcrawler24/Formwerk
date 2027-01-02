import type { ViewportMeshPart } from "./ViewportTypes";

/** What a mesh says of the components it shows: its own and the promoted details in it (#646). */
export interface MeshOwners {
  readonly entityId: string;
  readonly parts?: readonly Pick<ViewportMeshPart, "entityId" | "groups">[] | null;
}

/** The IDs of the components `mesh` shows: its own, then its promoted details. */
export function componentsOf(mesh: MeshOwners): string[] {
  return [mesh.entityId, ...(mesh.parts ?? []).map(({ entityId }) => entityId)];
}
