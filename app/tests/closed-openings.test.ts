import { expect, test } from "vitest";

import type {
  ChangeResult,
  ErrorMessage,
  ParameterSetting,
  ProjectState,
  Result,
  SceneMesh,
  StoreyScene,
} from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { showInModel, showView } from "./displaySupport";

/*
 * The hole of a window the Umbau-Filter hides (#587) at Seam C: in the floor plan the wall is whole
 * there, so that a click hits it, in every view by its own filter. What a Layer or a View Override
 * hides leaves its hole. In every scene, also that of 3D, the wall has another body then, so another
 * Mesh Key (#655). The mock answers like the core (Seam B, `renovation_filter.rs`).
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const GROUND = "view-001";
const ALL = "renovation-filter-001";
const NEW_AND_EXISTING = "renovation-filter-002";
const DEMOLITION_AND_EXISTING = "renovation-filter-003";

async function ok<T>(answer: Promise<Result<T, ErrorMessage>>): Promise<T> {
  const result = await answer;
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

async function accepted(answer: Promise<Result<ChangeResult, ErrorMessage>>): Promise<ChangeResult> {
  const result = await ok(answer);
  if (result.status !== "accepted") {
    throw new Error(JSON.stringify(result.message));
  }
  return result;
}

/** The existing walls wall-001 from (0, 0) to (4, 0) and wall-002 from (4, 0) to (4, 3). */
async function musterhaus(): Promise<MockBackendClient> {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
    { id: "storey-001", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  project.views = [
    { id: GROUND, viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
    { id: "view-002", viewType: "floorPlan", name: "Obergeschoss", storeyId: "storey-001" },
  ];
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 4, y: 0 }, end: { x: 4, y: 3 } },
    ]),
    mockStoreyScene("storey-001", []),
  ];
  const backend = new MockBackendClient({ folders: { [FOLDER]: { project } } });
  await ok(backend.openProject(FOLDER));
  await accepted(
    backend.changeObjectParameters(
      ["wall-001", "wall-002"],
      [{ key: "renovationStatus", value: "existing" }],
    ),
  );
  return backend;
}

/** A window in wall-001, 1 m wide with its centre at `distance`. */
function addWindow(backend: MockBackendClient, distance: number, more: ParameterSetting[] = []) {
  return accepted(
    backend.createWindow({
      hostRef: "wall-001",
      distance,
      anchor: "center",
      exteriorSide: "right",
      parameters: [{ key: "width", value: 1 }, ...more],
    }),
  );
}

const draw = (backend: MockBackendClient, id: string, filter: string): Promise<ProjectState> =>
  ok(
    showView(backend, id, [
      { setting: "combination", kind: "renovationFilter", id: filter },
    ]),
  );

/** The components whose cut area holds the point (`x`, `y`) of the plan, each area a rectangle. */
function at(scene: StoreyScene | null | undefined, x: number, y = 0): string[] {
  return (scene?.outlines ?? [])
    .filter(({ points }) => {
      const xs = points.map(([px]) => px);
      const ys = points.map(([, py]) => py);
      return (
        Math.min(...xs) < x && x < Math.max(...xs) && Math.min(...ys) < y && y < Math.max(...ys)
      );
    })
    .map(({ entityId }) => entityId);
}

/** The Mesh Key of the wall `id` among `meshes`. */
function keyOf(meshes: readonly SceneMesh[], id = "wall-001"): string {
  const [mesh, ...others] = meshes.filter(({ entityId }) => entityId === id);
  expect(others).toEqual([]);
  return mesh.meshKey;
}

/** 3D with the Umbau-Filter `filter`, that of the session. */
const show = (backend: MockBackendClient, filter: string): Promise<ProjectState> =>
  ok(showInModel(backend, filter));

test("each open view closes the holes its own filter hides, and what shows through from below", async () => {
  const backend = await musterhaus();
  // Without the field it is new.
  await addWindow(backend, 1);
  await addWindow(backend, 2.5, [{ key: "renovationStatus", value: "demolish" }]);
  for (const [viewId, name] of [
    [GROUND, "Abbruch"],
    [GROUND, "Neubau"],
    ["view-002", "Oben"],
  ]) {
    await accepted(backend.createSavedView({ viewId, name, scale: 50 }));
  }
  for (const id of ["saved-view-001", "saved-view-002", "saved-view-003"]) {
    await ok(backend.openSavedView(id));
  }

  await draw(backend, "saved-view-001", DEMOLITION_AND_EXISTING);
  await draw(backend, "saved-view-002", NEW_AND_EXISTING);
  const state = await draw(backend, "saved-view-003", DEMOLITION_AND_EXISTING);

  const both = (scene: StoreyScene | null | undefined) => [at(scene, 1), at(scene, 2.5)];
  const [demolition, next, above] = state.viewScenes ?? [];
  expect(both(demolition.scene)).toEqual([["wall-001"], ["window-002"]]);
  expect(both(next.scene)).toEqual([["window-001"], ["wall-001"]]);
  expect(both(above.sceneBelow)).toEqual([["wall-001"], ["window-002"]]);
  expect(both(state.scenes[0])).toEqual([["window-001"], ["window-002"]]);

  const open = keyOf(state.allStoreysScene.meshes);
  const keys = [demolition.scene, next.scene].map(({ meshes }) => keyOf(meshes));
  expect(new Set([open, ...keys]).size).toBe(3);
  expect(keyOf(above.sceneBelow?.meshes ?? [])).toBe(keys[0]);
  expect(keyOf(state.scenes[0].meshes)).toBe(open);
  expect((await backend.meshes([open, ...keys])).missing).toEqual([]);
});

test("3D has another body of a wall in which the filter of the session hides a window, a branch too", async () => {
  const backend = await musterhaus();
  await addWindow(backend, 1);
  const all = await show(backend, ALL);
  const open = keyOf(all.allStoreysScene.meshes);

  // Nothing of a wall is hidden: all stays as it is.
  const next = await show(backend, NEW_AND_EXISTING);
  expect(next.allStoreysScene).toEqual(all.allStoreysScene);

  const demolition = await show(backend, DEMOLITION_AND_EXISTING);
  const closed = keyOf(demolition.allStoreysScene.meshes);
  expect(closed).not.toBe(open);
  expect(keyOf(demolition.allStoreysScene.meshes, "wall-002")).toBe(
    keyOf(all.allStoreysScene.meshes, "wall-002"),
  );
  // The floor plan has its own filter.
  expect(demolition.scenes).toEqual(all.scenes);
  expect((await backend.meshes([open, closed])).missing).toEqual([]);
  expect(keyOf((await show(backend, ALL)).allStoreysScene.meshes)).toBe(open);
  expect(keyOf((await show(backend, DEMOLITION_AND_EXISTING)).allStoreysScene.meshes)).toBe(closed);
});

test("a hidden Layer and a View Override leave the hole; the filter closes it on a hidden Layer too", async () => {
  const backend = await musterhaus();
  await addWindow(backend, 1);
  await accepted(
    backend.setViewOverride(GROUND, ["window-001"], [{ key: "visibility", value: "hidden" }]),
  );
  expect(at((await draw(backend, GROUND, ALL)).scenes[0], 1)).toEqual([]);
  const overridden = await draw(backend, GROUND, DEMOLITION_AND_EXISTING);
  expect(at(overridden.scenes[0], 1)).toEqual([]);
  const open = keyOf(overridden.allStoreysScene.meshes);
  expect(keyOf(overridden.scenes[0].meshes)).toBe(open);
  await accepted(backend.resetViewOverrides(GROUND, ["window-001"]));

  const created = await accepted(
    backend.changeCadAttributes([
      {
        action: "create",
        kind: "layer",
        settings: [
          { key: "name", value: "Fenster" },
          { key: "visible", value: true },
        ],
      },
    ]),
  );
  const layer = created.entries[0].entityId;
  await accepted(
    backend.changeObjectParameters(["window-001"], [{ key: "layerRef", value: layer }]),
  );
  await accepted(
    backend.changeCadAttributes([
      { action: "change", id: layer, settings: [{ key: "visible", value: false }] },
    ]),
  );
  const hidden = await draw(backend, GROUND, ALL);
  expect(at(hidden.scenes[0], 1)).toEqual([]);
  expect(keyOf(hidden.allStoreysScene.meshes)).toBe(open);
  expect(at((await draw(backend, GROUND, DEMOLITION_AND_EXISTING)).scenes[0], 1)).toEqual([
    "wall-001",
  ]);
  const filtered = await show(backend, DEMOLITION_AND_EXISTING);
  expect(keyOf(filtered.allStoreysScene.meshes)).not.toBe(open);
});

test("a corner window the filter hides leaves both walls whole", async () => {
  const backend = await musterhaus();
  await accepted(backend.joinCorners(["wall-001", "wall-002"]));
  await addWindow(backend, 3.5, [
    { key: "corner", value: true },
    { key: "corner.end", value: "end" },
    { key: "corner.legWidth", value: 0.8 },
  ]);

  const legs = (state: ProjectState) => [at(state.scenes[0], 3.5), at(state.scenes[0], 4, 0.5)];
  expect(legs(await draw(backend, GROUND, ALL))).toEqual([["window-001"], ["window-001"]]);
  expect(legs(await draw(backend, GROUND, DEMOLITION_AND_EXISTING))).toEqual([
    ["wall-001"],
    ["wall-002"],
  ]);

  const [open, closed] = [
    await show(backend, ALL),
    await show(backend, DEMOLITION_AND_EXISTING),
  ].map(({ allStoreysScene: { meshes } }) => meshes);
  for (const wall of ["wall-001", "wall-002"]) {
    expect(keyOf(closed, wall)).not.toBe(keyOf(open, wall));
  }
});
