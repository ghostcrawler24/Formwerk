import { expect, test } from "vitest";

import type {
  ChangeResult,
  ErrorMessage,
  ProjectState,
  Result,
  SceneMesh,
} from "../src/backend/BackendClient";
import type { MockBackendClient } from "../src/backend/MockBackendClient";
import { windowAndSlabBackend } from "./branchSupport";

/*
 * Mesh Key des Mocks (#618): Wie im Kern nennt jedes Mesh jeder Szene seine Geometrie mit einem
 * Schlüssel, der für dasselbe Bauteil und dieselbe Geometrie überall gleich ist.
 */

function ok<T>(result: Result<T, ErrorMessage>): T {
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

/** The state after a change that must be accepted. */
function accepted(result: Result<ChangeResult, ErrorMessage>): ProjectState {
  const change = ok(result);
  expect(change.status).toBe("accepted");
  return change.state;
}

const keysOf = (meshes: SceneMesh[]) =>
  Object.fromEntries(meshes.map((mesh) => [`${mesh.entityId}/${mesh.layerIndex}`, mesh.meshKey]));

/** The Mesh Keys of the 3D view of `state`, the same as those of its floor plans. */
function keys(state: ProjectState): Record<string, string> {
  const model = keysOf(state.allStoreysScene.meshes);
  expect(keysOf(state.scenes.flatMap((scene) => scene.meshes))).toEqual(model);
  return model;
}

/** Musterhaus opened: wall-001 with a window and slab-001. */
async function opened(): Promise<{ backend: MockBackendClient; before: Record<string, string> }> {
  const backend = windowAndSlabBackend();
  const state = ok(await backend.openProject("C:\\Projekte\\Musterhaus"));
  return { backend, before: keys(state) };
}

test("a mesh of the mock has a key of 128 bits that only its geometry changes", async () => {
  const { backend, before } = await opened();
  expect(Object.keys(before).sort()).toEqual(["slab-001/0", "wall-001/0", "window-001/0"]);
  for (const key of Object.values(before)) {
    expect(key).toMatch(/^[0-9a-f]{32}$/);
  }
  expect(new Set(Object.values(before)).size).toBe(3);

  const locked = accepted(await backend.changeAiAccess(["wall-001"], "locked"));
  expect(locked.allStoreysScene.meshes.map((mesh) => mesh.aiAccess)).toContain("locked");
  expect(keys(locked)).toEqual(before);

  const moved = keys(accepted(await backend.moveObjects(["wall-001"], [0, 1])));
  expect(moved["wall-001/0"]).not.toBe(before["wall-001/0"]);
  expect(moved["slab-001/0"]).toBe(before["slab-001/0"]);

  expect(keys(ok(await backend.undo()).state)).toEqual(before);
});

test("the Compare Mode and a branch name the same geometry by the key the project had", async () => {
  const { backend, before } = await opened();
  accepted(await backend.moveObjects(["wall-001"], [0, 1]));

  const compared = ok(await backend.compareModelScene({ kind: "lastCommit" }, null));
  const branch = ok(await backend.branchModelScene("main"));

  expect(keysOf(compared.baseMeshes)).toMatchObject({ "wall-001/0": before["wall-001/0"] });
  expect(keysOf(branch.meshes)).toEqual(before);
});
