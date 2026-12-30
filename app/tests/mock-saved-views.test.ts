import { expect, test } from "vitest";

import type {
  ErrorMessage,
  ProjectSavedView,
  ProjectState,
  Result,
} from "../src/backend/BackendClient";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { MOCK_ATTRIBUTES, MOCK_NEW_PROJECT_PEN_SETS } from "../src/backend/mock/Attributes";
import type { MockProjectState } from "../src/backend/mock/MockProject";
import { floorPlanView } from "../src/backend/mock/Views";
import { MockViewSessions, mockSavedView } from "../src/backend/mock/SavedViews";

// Die Saved Views des Mocks (#580) im Merge, wie im Kern (`project-kernel/tests/saved_views.rs`):
// je Feld wie eine Notiz, eine neue aus dem Branch bekommt in `main` ihre Main ID. Dazu
// Umbenennen, Duplizieren und Löschen (#582).

const FOLDER = "/projekte/musterhaus";

/** The data of `result`; throws with the message of an error. */
async function ok<T>(result: Promise<Result<T, ErrorMessage>>): Promise<T> {
  const answer = await result;
  if (answer.status === "error") {
    throw new Error(answer.error.message);
  }
  return answer.data;
}

async function savedViewsOf(backend: MockBackendClient): Promise<ProjectSavedView[] | undefined> {
  return (await ok(backend.projectState())).savedViews;
}

test("a new Saved View on each branch are both there after the merge, the one of the branch with its Main ID", async () => {
  const backend = new MockBackendClient({ folders: { [FOLDER]: { files: [] } } });
  await ok(backend.createProject(FOLDER));
  const create = (name: string, scale: number) =>
    ok(backend.createSavedView({ viewId: "view-001", name, scale }));
  await create("Start", 100);
  await ok(backend.modelCommit("Start", ""));
  await ok(backend.createBranch("variante", "VA"));
  await create("Variante", 50);
  await ok(backend.modelCommit("Variante", ""));
  expect((await savedViewsOf(backend))?.[1].id).toMatch(/^saved-view~/);
  await ok(backend.switchBranch("main", null));
  expect((await savedViewsOf(backend))?.map(({ name }) => name)).toEqual(["Start"]);
  await create("Main", 20);
  await ok(backend.modelCommit("Main", ""));

  await ok(backend.mergeStart("variante"));
  await ok(backend.mergeKeepAll());
  await ok(backend.mergeTakeAllWithoutConflict());
  await ok(backend.mergeFinish());

  expect(await savedViewsOf(backend)).toEqual([
    mockSavedView("saved-view-001", "Start", "view-001", 100),
    mockSavedView("saved-view-002", "Main", "view-001", 20),
    mockSavedView("saved-view-003", "Variante", "view-001", 50),
  ]);
  // The counter goes on after the merge.
  await create("Danach", 100);
  expect((await savedViewsOf(backend))?.at(-1)?.id).toBe("saved-view-004");
});

/** A project with the Saved View „Umbau“ at 1:50 in its last Model Commit. */
async function withUmbau(): Promise<MockBackendClient> {
  const backend = new MockBackendClient({ folders: { [FOLDER]: { files: [] } } });
  await ok(backend.createProject(FOLDER));
  await ok(backend.createSavedView({ viewId: "view-001", name: "Umbau", scale: 50 }));
  await ok(backend.modelCommit("Start", ""));
  return backend;
}

/** The message of the error of `result`. */
async function refusal(result: Promise<Result<unknown, ErrorMessage>>): Promise<string | null> {
  const answer = await result;
  return answer.status === "error" ? answer.error.message : null;
}

test("renaming, duplicating and deleting are one Working Change each; a copy is named after the original with the next free number", async () => {
  const backend = await withUmbau();
  const names = async () => (await savedViewsOf(backend))?.map(({ id, name }) => `${id} ${name}`);

  await ok(backend.duplicateSavedView("saved-view-001"));
  await ok(backend.duplicateSavedView("saved-view-001"));
  await ok(backend.duplicateSavedView("saved-view-002"));
  expect(await names()).toEqual([
    "saved-view-001 Umbau",
    "saved-view-002 Umbau Kopie",
    "saved-view-003 Umbau Kopie 2",
    "saved-view-004 Umbau Kopie 3",
  ]);
  await ok(backend.deleteSavedView("saved-view-004"));
  await ok(backend.deleteSavedView("saved-view-003"));
  await ok(backend.deleteSavedView("saved-view-002"));
  await ok(backend.renameSavedView("saved-view-001", "Bad"));

  const { entries } = await ok(backend.workingChanges());
  expect(entries.map(({ entityId, name, operation }) => [entityId, name, operation])).toEqual([
    ["saved-view-001", "Saved View Bad", "updated"],
  ]);
  // The ID of a deleted one is not given out again.
  await ok(backend.duplicateSavedView("saved-view-001"));
  expect(await names()).toEqual(["saved-view-001 Bad", "saved-view-005 Bad Kopie"]);
});

test("an unknown Saved View, no name and the same name are errors in the kernel's words", async () => {
  const backend = await withUmbau();

  expect(await refusal(backend.renameSavedView("saved-view-009", "Bad"))).toBe(
    "invalid change: saved-view-009 is no Saved View",
  );
  expect(await refusal(backend.renameSavedView("saved-view-001", " "))).toBe(
    "invalid change: a Saved View needs a name",
  );
  expect(await refusal(backend.renameSavedView("saved-view-001", "Umbau"))).toBe(
    "invalid change: saved-view-001 has this name already",
  );
  expect(await refusal(backend.duplicateSavedView("view-001"))).toBe(
    "invalid change: view-001 is no Saved View",
  );
  expect(await refusal(backend.deleteSavedView("view-001"))).toBe(
    "invalid change: view-001 is no Saved View",
  );
});

test("a Saved View deleted on the branch goes in main with the merge; its copy from the branch gets a Main ID", async () => {
  const backend = await withUmbau();
  await ok(backend.createBranch("variante", "VA"));
  await ok(backend.duplicateSavedView("saved-view-001"));
  await ok(backend.deleteSavedView("saved-view-001"));
  await ok(backend.modelCommit("Variante", ""));
  await ok(backend.switchBranch("main", null));
  expect((await savedViewsOf(backend))?.map(({ name }) => name)).toEqual(["Umbau"]);

  await ok(backend.mergeStart("variante"));
  await ok(backend.mergeTakeAllWithoutConflict());
  await ok(backend.mergeFinish());

  expect(await savedViewsOf(backend)).toEqual([
    mockSavedView("saved-view-002", "Umbau Kopie", "view-001", 50),
  ]);
});

test("a copy has the region, the Pen Set and the Layer Combination of the original; renamed, an open Saved View keeps its scene, deleted it loses it", async () => {
  const backend = await withUmbau();
  const created = await ok(
    backend.changeCadAttributes([
      {
        action: "create",
        kind: "layerCombination",
        settings: [
          { key: "name", value: "Rohbau" },
          { key: "layers", value: [] },
        ],
      },
    ]),
  );
  const region = { center: [2, 1.5] as [number, number], width: 6 };
  const combinations = [
    { kind: "penSet" as const, id: "pen-set-003" },
    { kind: "layerCombination" as const, id: created.state.layerCombinations![0].id },
  ];
  await ok(
    backend.changeSavedView("saved-view-001", [
      { setting: "region", value: region },
      ...combinations.map((combination) => ({ setting: "combination" as const, ...combination })),
    ]),
  );
  const saved = await ok(backend.saveSavedView("saved-view-001"));

  const copied = await ok(backend.duplicateSavedView("saved-view-001"));
  expect(copied.state.savedViews?.[1].saved).toEqual(saved.state.savedViews?.[0].saved);
  expect(copied.state.savedViews?.[1].saved.region).toEqual(region);
  expect(copied.state.savedViews?.[1].saved.combinations).toHaveLength(2);

  await ok(backend.openSavedView("saved-view-001"));
  const open = await ok(backend.openSavedView("saved-view-002"));
  expect(open.viewScenes?.[1].scene).toEqual(open.viewScenes?.[0].scene);
  const renamed = await ok(backend.renameSavedView("saved-view-001", "Bad"));
  expect(renamed.state.viewScenes).toEqual(open.viewScenes);
  const deleted = await ok(backend.deleteSavedView("saved-view-001"));
  expect(deleted.state.viewScenes).toEqual(open.viewScenes?.slice(1));
  const undone = await ok(backend.undo());
  expect(undone.state.savedViews).toHaveLength(2);
  expect(undone.state.viewScenes).toEqual(open.viewScenes?.slice(1));
});

test("until a Storey has its View, its ID takes the Pen Set, which goes to the View then (#579)", async () => {
  const penSet = { setting: "combination", kind: "penSet", id: "pen-set-003" } as const;
  const project = mockProject(FOLDER, "Musterhaus");
  const backend = new MockBackendClient({
    folders: { [FOLDER]: { project } },
    attributes: { penSet: MOCK_NEW_PROJECT_PEN_SETS },
  });
  await ok(backend.openProject(FOLDER));

  const waiting = await ok(backend.changeSavedView("storey-ground", [penSet]));

  expect(waiting.scenes[0].penSetId).toBe("pen-set-003");

  const attributes = { ...MOCK_ATTRIBUTES, penSet: MOCK_NEW_PROJECT_PEN_SETS };
  const stateOf = (project: ProjectState) => ({ project, attributes }) as unknown as MockProjectState;
  const sessions = new MockViewSessions();
  expect(sessions.set(stateOf(project), "storey-ground", [penSet])).toBeNull();
  const migrated = stateOf({ ...project, views: [floorPlanView("view-001", project.storeys[0])] });
  sessions.settle(migrated);
  expect(sessions.plans(migrated, []).storeys.get("storey-ground")?.penSetId).toBe("pen-set-003");
  sessions.reset("view-001");
  expect(sessions.plans(migrated, []).storeys.get("storey-ground")?.penSetId).toBeNull();
});
