import { expect, test } from "vitest";

import type {
  ErrorMessage,
  ProjectState,
  Result,
  SavedViewSetting,
  StoreyScene,
} from "../src/backend/BackendClient";
import { MOCK_NEW_PROJECT_PEN_SETS } from "../src/backend/mock/Attributes";
import { LastState } from "../src/backend/DisplayChange";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";

/*
 * Eine andere Darstellung antwortet nur mit dem, was anders gezeichnet wird (#666, ADR 0024): Die
 * Tabellen, die Farben und was gezeigt wird. In den letzten Zustand gesetzt ergibt sie genau den
 * Zustand, den der Mock hat. Der Kern gegen dasselbe: `tests/display_change.rs` an Seam B.
 */

const FOLDER = "/projekte/musterhaus";
const [GROUND, UPPER, SAVED] = ["view-001", "view-002", "saved-view-001"];
const [ALL, DEMOLITION_AND_EXISTING] = ["renovation-filter-001", "renovation-filter-003"];

async function ok<T>(answer: Promise<Result<T, ErrorMessage>>): Promise<T> {
  const result = await answer;
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

const combination = (
  kind: Extract<SavedViewSetting, { setting: "combination" }>["kind"],
  id: string | null,
): SavedViewSetting => ({ setting: "combination", kind, id });
const filter = (id: string | null) => combination("renovationFilter", id);
const penSet = (id: string | null) => combination("penSet", id);

/**
 * Two Storeys with a floor plan each and an open Saved View of the lower one, on which stand the
 * existing wall-001 with the new window-001, the demolished wall-002 and the new wall-003.
 */
async function house(): Promise<{ backend: MockBackendClient; state: ProjectState }> {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
    { id: "storey-001", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  project.views = [
    { id: GROUND, viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
    { id: UPPER, viewType: "floorPlan", name: "Obergeschoss", storeyId: "storey-001" },
  ];
  const wall = (entityId: string, y: number) => ({
    entityId,
    start: { x: 0, y },
    end: { x: 4, y },
  });
  project.scenes = [
    mockStoreyScene("storey-ground", [
      wall("wall-001", 0),
      wall("wall-002", 3),
      wall("wall-003", 6),
    ]),
    mockStoreyScene("storey-001", [wall("wall-004", 0)]),
  ];
  const backend = new MockBackendClient({
    folders: { [FOLDER]: { project } },
    attributes: { penSet: MOCK_NEW_PROJECT_PEN_SETS },
  });
  await ok(backend.openProject(FOLDER));
  for (const [id, value] of [
    ["wall-001", "existing"],
    ["wall-002", "demolish"],
  ]) {
    await ok(backend.changeObjectParameters([id], [{ key: "renovationStatus", value }]));
  }
  await ok(
    backend.createWindow({
      hostRef: "wall-001",
      distance: 2,
      anchor: "center",
      exteriorSide: "right",
      parameters: [{ key: "width", value: 1 }],
    }),
  );
  await ok(backend.createSavedView({ viewId: GROUND, name: "Umbau", scale: 50 }));
  return { backend, state: await ok(backend.openSavedView(SAVED)) };
}

/** `state` as the core sends it: the lists the mock leaves out where they are empty. */
function complete(state: ProjectState): ProjectState {
  const of = (scene: StoreyScene): StoreyScene => ({
    ...scene,
    slabs: scene.slabs ?? [],
    openings: scene.openings ?? [],
    stairs: scene.stairs ?? [],
    penSetId: scene.penSetId ?? null,
  });
  return {
    ...state,
    scenes: state.scenes.map(of),
    viewScenes: state.viewScenes?.map(({ viewId, scene, sceneBelow }) => ({
      viewId,
      scene: of(scene),
      sceneBelow: sceneBelow == null ? undefined : of(sceneBelow),
    })),
    scenesBelow: state.scenesBelow?.map(({ storeyId, scene }) => ({ storeyId, scene: of(scene) })),
  };
}

test("another Pen Set brings its tables and no component, and leaves all other scenes the same objects", async () => {
  const { backend, state } = await house();
  const last = new LastState();
  last.take(state);

  const change = await ok(backend.changeSavedView(SAVED, [penSet("pen-set-004")]));
  const after = last.after(change)!;

  expect(change.scenes.map(({ place }) => place)).toEqual([{ kind: "view", id: SAVED }]);
  expect(change.scenes[0]).toMatchObject({ penSetId: "pen-set-004", records: [], pieces: [] });
  expect(change.model).toBeUndefined();
  expect(JSON.stringify(change)).not.toContain('"points"');
  expect(after.scenes[0]).toBe(state.scenes[0]);
  expect(after.allStoreysScene).toBe(state.allStoreysScene);
  // What was drawn is the same object, so nobody compares it.
  const [before, drawn] = [state, after].map(({ viewScenes }) => viewScenes![0].scene);
  expect(drawn.outlines[0]).toBe(before.outlines[0]);
  const geometry = (scene: StoreyScene) => scene.planKeys!.map(({ geometryKey }) => geometryKey);
  expect(geometry(drawn)).toEqual(geometry(before));
});

test("an Umbau-Filter there and back brings the wall with the closed hole once, all else by its key", async () => {
  const { backend, state } = await house();
  const last = new LastState();
  last.take(state);
  const sent = async (id: string) => {
    const changes = [
      await ok(backend.changeSavedView(GROUND, [filter(id)])),
      await ok(backend.chooseRenovationFilter(id)),
      await ok(backend.changeSavedView(SAVED, [filter(id)])),
    ];
    const after = changes.map((change) => last.after(change)!).at(-1)!;
    const pieces = changes.flatMap(({ scenes }) => scenes.flatMap((scene) => scene.pieces));
    const records = changes.flatMap(({ scenes, model }) => [
      ...scenes.flatMap((scene) => scene.records),
      ...(model?.records ?? []),
    ]);
    return { after, pieces: pieces.length, records: records.length };
  };

  const filtered = await sent(DEMOLITION_AND_EXISTING);
  // Of wall-001 the pieces without the hole, and its other mesh in the plan, 3D and the Saved View.
  expect(filtered.pieces).toBe(1);
  expect(filtered.after.scenes[0].walls.map(({ entityId }) => entityId)).toEqual([
    "wall-001",
    "wall-002",
  ]);
  const back = await sent(ALL);
  expect(back.pieces).toBe(0);
  expect(complete(back.after)).toEqual(
    complete({
      ...state,
      views: back.after.views,
      savedViews: back.after.savedViews,
      sceneRevision: back.after.sceneRevision,
    }),
  );
  expect(await sent(DEMOLITION_AND_EXISTING)).toMatchObject({
    pieces: 0,
    records: filtered.records,
  });
});

test("whatever is set one after the other, the changes give the state the mock has", async () => {
  const [{ backend, state }, whole] = [await house(), await house()];
  const last = new LastState();
  last.take(state);
  const settings = [
    filter(DEMOLITION_AND_EXISTING),
    penSet("pen-set-004"),
    { setting: "style", value: "wireframe" } as const,
    combination("modelViewOptions", "model-view-options-002"),
    filter("renovation-filter-002"),
    { setting: "style", value: "hiddenLine" } as const,
    combination("modelViewOptions", null),
    penSet(null),
    filter(null),
  ];
  const check = async (what: string, change: (of: MockBackendClient) => Promise<unknown>) => {
    const answer = (await change(backend)) as Awaited<ReturnType<typeof backend.changeSavedView>>;
    const after = last.after(await ok(Promise.resolve(answer)));
    await change(whole.backend);
    const expected = await ok(whole.backend.projectState());
    const { sceneRevision } = after!;
    expect(complete(after!), what).toEqual(complete({ ...expected, sceneRevision }));
  };

  for (const setting of settings) {
    for (const id of [SAVED, GROUND, UPPER]) {
      await check(`${id} ${JSON.stringify(setting)}`, (of) => of.changeSavedView(id, [setting]));
    }
    for (const id of [DEMOLITION_AND_EXISTING, ALL]) {
      await check(`3D ${id}`, (of) => of.chooseRenovationFilter(id));
    }
  }
  await check("as saved", (of) => of.resetSavedView(SAVED));
});

test("the revision rises with every change and setting, and stays while a state is only read", async () => {
  const { backend, state } = await house();
  const read = async () => (await ok(backend.projectState())).sceneRevision;
  expect(await read()).toBe(state.sceneRevision);

  const shown = await ok(backend.changeSavedView(GROUND, [penSet("pen-set-004")]));
  expect(shown.basedOn).toBe(state.sceneRevision);
  expect(shown.knownSince).toBe(state.sceneRevision);
  expect(shown.sceneRevision).toBeGreaterThan(shown.basedOn);
  const filtered = await ok(backend.chooseRenovationFilter(DEMOLITION_AND_EXISTING));
  expect(filtered.basedOn).toBe(shown.sceneRevision);
  expect(filtered.knownSince).toBe(state.sceneRevision);
  expect(await read()).toBe(filtered.sceneRevision);

  const { state: changed } = await ok(
    backend.changeObjectParameters(["wall-003"], [{ key: "renovationStatus", value: "existing" }]),
  );
  expect(changed.sceneRevision).toBeGreaterThan(filtered.sceneRevision);
  await backend.closeProject();
  const again = await ok(backend.openProject(FOLDER));
  expect(again.sceneRevision).toBeGreaterThanOrEqual(changed.sceneRevision);
});

test("a change that names what nobody has gives no state, and none does until the next whole one", async () => {
  const { backend, state } = await house();
  const last = new LastState();
  const change = await ok(backend.changeSavedView(GROUND, [filter(DEMOLITION_AND_EXISTING)]));
  expect(last.after(change)).toBeNull();

  const next = await ok(backend.changeSavedView(GROUND, [filter(ALL)]));
  last.take(state);
  // The state came before a change nobody saw; that one still fits, and then the next.
  expect(last.after(next)).toBeNull();
  expect(last.after(change)?.sceneRevision).toBe(change.sceneRevision);
  expect(last.after(change), "twice").toBeNull();
  expect(last.after(next)?.sceneRevision).toBe(next.sceneRevision);
  const known = { ...next, basedOn: next.sceneRevision };
  expect(last.after({ ...known, knownSince: change.sceneRevision })).toBeNull();

  last.take(await ok(backend.projectState()));
  expect(
    last.after(await ok(backend.changeSavedView(GROUND, [penSet("pen-set-002")]))),
  ).not.toBeNull();
});
