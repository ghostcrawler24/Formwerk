import { vi } from "vitest";

import type { SceneMesh } from "../src/backend/BackendClient";
import { meshesFromBytes } from "../src/backend/MeshBytes";
import type { MockBackendClient } from "../src/backend/MockBackendClient";
import { MockMeshes } from "../src/backend/mock/Meshes";

// The mesh store at Seam C (#620, #622), for every test that builds an answer of the core itself or
// looks at what the views ask for.

/**
 * Lets `meshes` of `backend` also know `meshes`, those of an answer a test built itself; like the
 * core, the mock otherwise only knows what its own answers named.
 */
export function knowMeshes(backend: MockBackendClient, meshes: readonly SceneMesh[]): void {
  const known = new MockMeshes();
  meshes.forEach((mesh) => known.hold(mesh));
  const real = backend.meshes.bind(backend);
  vi.spyOn(backend, "meshes").mockImplementation(async (keys) => {
    const own = await real(keys);
    const more = meshesFromBytes(known.bytes(own.missing));
    return { meshes: new Map([...own.meshes, ...more.meshes]), missing: more.missing };
  });
}
