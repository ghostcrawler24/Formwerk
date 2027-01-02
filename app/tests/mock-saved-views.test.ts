import { expect, test } from "vitest";

import type {
  ErrorMessage,
  ParameterSetting,
  ProjectSavedView,
  ProjectState,
  Result,
  SavedViewSetting,
} from "../src/backend/BackendClient";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { MOCK_ATTRIBUTES, MOCK_NEW_PROJECT_PEN_SETS } from "../src/backend/mock/Attributes";
import type { MockProjectState } from "../src/backend/mock/MockProject";
import { floorPlanView } from "../src/backend/mock/Views";
import { MockViewSessions, mockSavedView } from "../src/backend/mock/SavedViews";
import { showView } from "./displaySupport";

// Die Saved Views des Mocks (#580) im Merge, wie im Kern (`project-kernel/tests/saved_views.rs`):
// je Feld wie eine Notiz, eine neue aus dem Branch bekommt in `main` ihre Main ID. Dazu
// Umbenennen, Duplizieren und Löschen (#582) und eigene Werte statt einer Kombination (#594).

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

/** Merges `source` into the current branch, every entry kept and taken; the state after. */
async function merged(backend: MockBackendClient, source: string): Promise<ProjectState> {
  await ok(backend.mergeStart(source));
  return answered(backend);
}

/** Finishes the merge that runs, every entry kept and taken; the state after. */
async function answered(backend: MockBackendClient): Promise<ProjectState> {
  await ok(backend.mergeKeepAll());
  await ok(backend.mergeTakeAllWithoutConflict());
  return ok(backend.mergeFinish());
}

/** The Saved Views open in `state`, and those with something unsaved with the scale shown. */
function sessionsOf(state: ProjectState) {
  return {
    open: state.viewScenes?.map(({ viewId }) => viewId),
    unsaved: state.savedViews
      ?.filter(({ unsaved }) => unsaved)
      .map(({ id, shown }) => `${id} 1:${shown.scale}`),
  };
}

/** {@link withUmbau} with the branch `variante` that has a Saved View of its own, by its ID. */
async function withVariante(): Promise<{ backend: MockBackendClient; branchId: string }> {
  const backend = await withUmbau();
  await ok(backend.createBranch("variante", "VA"));
  await ok(backend.createSavedView({ viewId: "view-001", name: "Variante", scale: 100 }));
  await ok(backend.modelCommit("Variante", ""));
  return { backend, branchId: (await savedViewsOf(backend))![1].id };
}

test("a Saved View with another ID after a merge stays open with what is unsaved of it, there and back, and so does its branch (#579)", async () => {
  const { backend, branchId } = await withVariante();
  await ok(backend.switchBranch("main", null));
  await merged(backend, "variante");
  await ok(backend.switchBranch("variante", null));
  await ok(backend.openSavedView(branchId));
  await ok(backend.changeSavedView(branchId, [{ setting: "scale", value: 10 }]));
  await backend.rememberViewBranch(branchId, "main");
  const as = (id: string) => ({ open: [id], unsaved: [`${id} 1:10`] });

  expect(sessionsOf(await ok(backend.switchBranch("main", null)))).toEqual(as("saved-view-002"));
  expect(await backend.viewBranches()).toEqual({ "saved-view-002": ["main"] });
  expect(sessionsOf(await ok(backend.switchBranch("variante", null)))).toEqual(as(branchId));
  expect(await backend.viewBranches()).toEqual({ [branchId]: ["main"] });

  const updated = await merged(backend, "main");
  expect(sessionsOf(updated)).toEqual(as("saved-view-002"));
  expect(updated.movedIds).toBeUndefined();
  expect(await backend.viewBranches()).toEqual({ "saved-view-002": ["main"] });
});

test("an own Saved View that moves up on a Pull stays open with what is unsaved of it, and the state says so once (#579)", async () => {
  const address = "https://github.com/erika/musterhaus.git";
  const backend = new MockBackendClient({ folders: { [FOLDER]: { files: [] } } });
  await ok(backend.createProject(FOLDER));
  await ok(backend.modelCommit("Start", ""));
  await ok(backend.connectRemote(address));
  const savedView = (name: string) => ({ viewId: "view-001", name, scale: 50 });
  backend.commitOnRemote(address, "main", "Von Max", "Max Muster", [], [savedView("Von Max")]);
  await ok(backend.createSavedView(savedView("Meine")));
  await ok(backend.modelCommit("Meine", ""));
  await ok(backend.openSavedView("saved-view-001"));
  await ok(backend.changeSavedView("saved-view-001", [{ setting: "scale", value: 10 }]));
  await backend.rememberViewBranch("saved-view-001", "main");

  await ok(backend.pullRemote(null));
  const pulled = await answered(backend);

  expect(pulled.movedIds).toEqual([{ from: "saved-view-001", to: "saved-view-002" }]);
  expect(pulled.savedViews?.map(({ name }) => name)).toEqual(["Von Max", "Meine"]);
  expect(sessionsOf(pulled)).toEqual({ open: ["saved-view-002"], unsaved: ["saved-view-002 1:10"] });
  expect(await backend.viewBranches()).toEqual({ "saved-view-002": ["main"] });
  const next = await ok(backend.createSavedView(savedView("Danach")));
  expect(next.state.movedIds).toBeUndefined();
});

test("a switch loses what is unsaved in a Saved View the other branch lacks, also under another ID (#579)", async () => {
  const { backend, branchId } = await withVariante();
  const lostOnMain = async () => {
    const main = (await ok(backend.branches())).find(({ name }) => name === "main");
    return ok(backend.unsavedLostAtCommit(main!.commitId!));
  };
  await ok(backend.changeSavedView("saved-view-001", [{ setting: "scale", value: 20 }]));
  expect(await lostOnMain()).toEqual([]);
  await ok(backend.changeSavedView(branchId, [{ setting: "scale", value: 10 }]));
  expect(await lostOnMain()).toEqual([branchId]);

  await ok(backend.switchBranch("main", null));
  await merged(backend, "variante");
  await ok(backend.switchBranch("variante", null));
  await ok(backend.changeSavedView(branchId, [{ setting: "scale", value: 10 }]));
  expect(await lostOnMain()).toEqual([]);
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

  const waiting = await ok(showView(backend, "storey-ground", [penSet]));

  expect(waiting.scenes[0].penSetId).toBe("pen-set-003");

  const attributes = { ...MOCK_ATTRIBUTES, penSet: MOCK_NEW_PROJECT_PEN_SETS };
  const stateOf = (project: ProjectState) => ({ project, attributes }) as unknown as MockProjectState;
  const sessions = new MockViewSessions();
  expect(sessions.set(stateOf(project), "storey-ground", [penSet])).toBeNull();
  const migrated = stateOf({ ...project, views: [floorPlanView("view-001", project.storeys[0])] });
  sessions.settle(migrated, []);
  expect(sessions.plans(migrated, []).storeys.get("storey-ground")?.penSetId).toBe("pen-set-003");
  sessions.reset("view-001");
  expect(sessions.plans(migrated, []).storeys.get("storey-ground")?.penSetId).toBeNull();
});

test("own values change only their Saved View, a copy has them too, and both ways are one Undo Step each (#594)", async () => {
  const backend = await withUmbau();
  const shown = async (index: number) => (await savedViewsOf(backend))?.[index].shown;
  const names = async () => {
    const lists = await ok(backend.cadAttributes());
    const filters = lists.find(({ kind }) => kind === "renovationFilter");
    return filters?.entries.map(({ id, name }) => `${id} ${name}`);
  };
  const supplied = await names();
  await ok(
    backend.changeSavedView("saved-view-001", [
      { setting: "combination", kind: "renovationFilter", id: "renovation-filter-002" },
    ]),
  );

  // It starts with the values of the filter chosen, although that was not saved.
  const used = await ok(backend.useOwnSettings("saved-view-001", "renovationFilter"));
  expect(used.state.undo).toBe("Eigene Einstellungen");
  expect(used.state.savedViews?.[0]).toMatchObject({ unsaved: false, shown: { combinations: [] } });
  const own = used.state.savedViews?.[0].saved.own;
  expect(own?.map(({ kind }) => kind)).toEqual(["renovationFilter"]);
  expect(own?.[0].entries).toHaveLength(1);
  expect(own?.[0].entries[0]).toContainEqual({ key: "demolish.visible", value: false });
  expect(own?.[0].entries[0].map(({ key }) => key)).not.toContain("name");

  // Edited it is unsaved; the values not sent stay.
  await ok(
    backend.changeSavedView("saved-view-001", [
      {
        setting: "own",
        kind: "renovationFilter",
        entries: [[{ key: "existing.visible", value: false }]],
      },
    ]),
  );
  expect((await savedViewsOf(backend))?.[0].unsaved).toBe(true);
  expect((await shown(0))?.own?.[0].entries[0]).toEqual(
    expect.arrayContaining([
      { key: "existing.visible", value: false },
      { key: "demolish.visible", value: false },
    ]),
  );
  await ok(backend.saveSavedView("saved-view-001"));
  await ok(backend.duplicateSavedView("saved-view-001"));
  expect((await savedViewsOf(backend))?.[1].saved).toEqual((await savedViewsOf(backend))?.[0].saved);
  expect(await names()).toEqual(supplied);

  const saved = await ok(
    backend.saveAsCombination("saved-view-001", "renovationFilter", ["Nur Neubau"]),
  );
  expect(saved.state.undo).toBe("Als Kombination speichern");
  const id = `renovation-filter-${String((supplied?.length ?? 0) + 1).padStart(3, "0")}`;
  expect(await names()).toEqual([...(supplied ?? []), `${id} Nur Neubau`]);
  expect((await savedViewsOf(backend))?.[0].saved).toEqual({
    scale: 50,
    combinations: [{ kind: "renovationFilter", id }],
  });
  expect((await shown(1))?.own).toHaveLength(1);

  // One step back it has its own values again and the project no new filter.
  await ok(backend.undo());
  expect(await names()).toEqual(supplied);
  expect((await shown(0))?.own).toHaveLength(1);
});

test("several settings of one call build on each other, all or none", async () => {
  const backend = await withUmbau();
  const id = "saved-view-001";
  const hide = (key: string): SavedViewSetting => ({
    setting: "own",
    kind: "renovationFilter",
    entries: [[{ key, value: false }]],
  });
  await ok(backend.useOwnSettings(id, "renovationFilter"));

  await ok(backend.changeSavedView(id, [hide("existing.visible"), hide("new.visible")]));

  const shown = async () => (await savedViewsOf(backend))?.[0].shown;
  const hidden = await shown();
  expect(hidden?.own?.[0].entries[0]).toEqual(
    expect.arrayContaining([
      { key: "existing.visible", value: false },
      { key: "new.visible", value: false },
    ]),
  );
  // The filter takes the place of the own values, so there are none to edit after it.
  const named: SavedViewSetting = {
    setting: "combination",
    kind: "renovationFilter",
    id: "renovation-filter-002",
  };
  expect(await refusal(backend.changeSavedView(id, [named, hide("demolish.visible")]))).toBe(
    "invalid change: the Saved View has no own values of the Renovation Filter",
  );
  expect(await shown()).toEqual(hidden);
});

test("own values the kernel refuses stay unsaved, and what no entry can have is an error (#594)", async () => {
  const backend = await withUmbau();
  const set = (kind: "penSet" | "overrideRule", ...entries: ParameterSetting[][]) =>
    backend.changeSavedView("saved-view-001", [{ setting: "own", kind, entries }]);
  expect(await refusal(set("overrideRule"))).toBe(
    "invalid change: the Saved View has no own values of the Override Rule",
  );
  expect(await refusal(backend.useOwnSettings("saved-view-009", "penSet"))).toBe(
    "invalid change: saved-view-009 is no Saved View",
  );
  expect(await refusal(backend.useOwnSettings("saved-view-001", "layer"))).toBe(
    "invalid change: a Saved View names no Layer",
  );
  await ok(backend.useOwnSettings("saved-view-001", "overrideRule"));
  expect((await savedViewsOf(backend))?.[0].saved.own).toEqual([
    { kind: "overrideRule", entries: [] },
  ]);
  expect(await refusal(backend.useOwnSettings("saved-view-001", "overrideRule"))).toBe(
    "invalid change: the Saved View has own values of the Override Rule already",
  );
  expect(await refusal(set("overrideRule", [{ key: "height", value: 3 }]))).toBe(
    "invalid change: height is no parameter of an Override Rule",
  );
  expect(await refusal(backend.saveAsCombination("saved-view-001", "overrideRule", []))).toBe(
    "invalid change: 0 names for 0 new Override Rule",
  );

  const missing = { key: "lineTypeRef", value: "line-type-999" };
  await ok(set("overrideRule", [{ key: "name", value: "Rot" }, missing]));
  for (const change of [
    backend.saveSavedView("saved-view-001"),
    backend.saveAsCombination("saved-view-001", "overrideRule", ["Rot"]),
  ]) {
    const blocked = await ok(change);
    expect(blocked.status).toBe("blocked");
    expect(blocked.message).toContain("lineTypeRef references missing Line Type line-type-999");
    expect(blocked.state.savedViews?.[0].unsaved).toBe(true);
  }
});

test("own values of a branch come along with the merge; against another filter in main they are one contradiction (#594)", async () => {
  const backend = await withUmbau();
  await ok(backend.createBranch("variante", "VA"));
  await ok(backend.useOwnSettings("saved-view-001", "renovationFilter"));
  await ok(backend.useOwnSettings("saved-view-001", "overrideRule"));
  const own = (await savedViewsOf(backend))?.[0].saved.own;
  await ok(backend.modelCommit("Variante", ""));
  await ok(backend.switchBranch("main", null));
  await ok(
    backend.changeSavedView("saved-view-001", [
      { setting: "combination", kind: "renovationFilter", id: "renovation-filter-003" },
    ]),
  );
  await ok(backend.saveSavedView("saved-view-001"));
  await ok(backend.modelCommit("Main", ""));

  await ok(backend.mergeStart("variante"));
  await ok(backend.mergeKeepAll());
  const { step2 } = await ok(backend.mergeTakeAllWithoutConflict());
  const [entry] = step2.filter(({ entityId }) => entityId === "saved-view-001");
  expect(entry.conflicts.map(({ path }) => path)).toEqual(["renovationFilterRef"]);
  await ok(backend.mergeAnswer(`${entry.key}|renovationFilterRef`, "incoming"));
  await ok(backend.mergeFinish());

  expect((await savedViewsOf(backend))?.[0].saved).toEqual({ scale: 50, combinations: [], own });
});
