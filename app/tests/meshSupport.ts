import { vi } from "vitest";

import type { BackendClient, MeshGeometry, SceneMesh } from "../src/backend/BackendClient";
import { meshesFromBytes } from "../src/backend/MeshBytes";
import type { MockBackendClient } from "../src/backend/MockBackendClient";
import { MockMeshes, type MockMesh } from "../src/backend/mock/Meshes";
import { withMeshKey } from "../src/backend/mock/Scene";

// The meshes at Seam C (#620, #622, #623): an answer only names them, their numbers come from the
// mesh store. For every test that builds an answer of the core itself, looks at the numbers or
// opens a view of its own.

/**
 * Lets `meshes` of `backend` also know `meshes`, those of an answer a test built itself; like the
 * core, the mock otherwise only knows what its own answers named.
 */
export function knowMeshes(backend: MockBackendClient, meshes: readonly MockMesh[]): void {
  const known = new MockMeshes();
  meshes.forEach((mesh) => known.hold(mesh));
  const real = backend.meshes.bind(backend);
  vi.spyOn(backend, "meshes").mockImplementation(async (keys) => {
    const own = await real(keys);
    const more = meshesFromBytes(known.bytes(own.missing));
    return { ...more, meshes: new Map([...own.meshes, ...more.meshes]), plans: own.plans };
  });
}

/** The geometry `backend` has for each of `meshes`, in their order; fails for an unknown one. */
export async function geometriesOf(
  backend: Pick<BackendClient, "meshes">,
  meshes: readonly SceneMesh[],
): Promise<MeshGeometry[]> {
  const found = await backend.meshes(meshes.map(({ meshKey }) => meshKey));
  return meshes.map(({ entityId, meshKey }) => {
    const geometry = found.meshes.get(meshKey);
    if (geometry === undefined) {
      throw new Error(`The backend does not know the mesh of ${entityId}.`);
    }
    return geometry;
  });
}

/** The heights of the vertices of a mesh. */
export function heightsOf({ positions }: MeshGeometry): number[] {
  return [...positions].filter((_, index) => index % 3 === 2);
}

/** The methods of the views that take meshes. */
const TAKES_MESHES = [
  "setScene",
  "setUnderlay",
  "setOverlays",
  "setProposed",
  "setMarks",
  "setComparison",
];

/**
 * The view `create` opens with the geometry of the meshes of the mock it is shown: whatever a test
 * hands it, it gets meshes that only name their geometry, by a key of their numbers.
 */
export function showingMocks<View extends object>(
  create: (geometryOf: (meshKey: string) => MeshGeometry | undefined) => View,
): View {
  const known = new MockMeshes();
  const named = (value: unknown): unknown => {
    if (Array.isArray(value)) {
      return value.map(named);
    }
    if (typeof value !== "object" || value === null || Object.getPrototypeOf(value) !== Object.prototype) {
      return value;
    }
    return "positions" in value
      ? known.hold(withMeshKey(value as MockMesh))
      : Object.fromEntries(Object.entries(value).map(([name, part]) => [name, named(part)]));
  };
  const view = create((meshKey) => meshesFromBytes(known.bytes([meshKey])).meshes.get(meshKey));
  const methods = view as Record<string, ((shown: unknown) => void) | undefined>;
  for (const name of TAKES_MESHES) {
    const real = methods[name]?.bind(view);
    if (real !== undefined) {
      methods[name] = (shown) => real(named(shown));
    }
  }
  return view;
}
