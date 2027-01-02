import { act, renderHook } from "@testing-library/react";
import type { ReactNode } from "react";
import { expect, test, vi } from "vitest";

import type {
  CoreClient,
  ChangeEntry,
  ErrorMessage,
  ProjectState,
  Result,
} from "../src/backend/BackendClient";
import { BackendGuard, IDLE } from "../src/backend/BackendGuard";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { SUBJECTS, subjectsOf, type Subject } from "../src/backend/Subjects";
import { ProjectProvider, useAnswerEffect } from "../src/project/ProjectContext";
import { ProjectStore, type Question } from "../src/project/ProjectStore";

/*
 * Was der Kern neben dem Zustand antwortet (#628): Aus den Change Entries einer Änderung folgt,
 * welche Antworten sich geändert haben können. Ein Zustand, der das nicht sagt (anderer Branch,
 * Pull, Merge, Aktualisieren), kann jede geändert haben, und keine Änderung geht verloren.
 */

const PROJECT = mockProject("C:\\Projekte\\Musterhaus", "Musterhaus");

const entry = (recordPath: string, operation: ChangeEntry["operation"] = "updated") => ({
  entityId: "x",
  operation,
  recordPath,
});

/** A guard whose backend answers every method called with `answer`. */
function guardAnswering(answer: unknown): BackendGuard {
  const backend = new Proxy({} as CoreClient, {
    get: (_, name) =>
      name === "branches"
        ? async () => ({ status: "ok", data: [] })
        : async () => ({ status: "ok", data: answer }),
  });
  return new BackendGuard(backend);
}

const change = (status: string, entries: ChangeEntry[]) => ({
  status,
  state: PROJECT,
  message: null,
  entries,
});

const sorted = (subjects: ReadonlySet<Subject> | readonly Subject[]) => [...subjects].sort();
const EVERYTHING = sorted(SUBJECTS);

test.each<[string, ChangeEntry["operation"], Subject[]]>([
  ["objects/wall-001/object.json", "updated", ["components"]],
  ["objects/wall-001/object.json", "created", ["components", "identities"]],
  ["objects/wall-001/window-001.json", "deleted", ["components", "identities"]],
  ["cad/layers.json", "updated", ["components", "attributes"]],
  ["storeys.json", "updated", ["components", "identities", "attributes"]],
  ["comments/comment-001.json", "created", ["comments"]],
  ["notes/note-001.json", "deleted", ["notes"]],
  // One without a rule here can change every answer but those of the repository.
  ["project.json", "updated", ["components", "identities", "attributes", "comments", "notes"]],
  [
    "schedules/schedule-001.json",
    "updated",
    ["components", "identities", "attributes", "comments", "notes"],
  ],
  // The Views with their View Overrides and the Saved Views only say what a floor plan shows.
  ["views/view-001/view.json", "updated", ["components"]],
  ["views/view-001/overrides/override-001.json", "created", ["components"]],
  ["saved-views/saved-view-001.json", "deleted", ["components"]],
  ["", "updated", ["components", "identities", "attributes", "comments", "notes"]],
])("the record „%s“ %s changes the answers on %j", (recordPath, operation, subjects) => {
  expect(sorted(subjectsOf(entry(recordPath, operation)))).toEqual(sorted(subjects));
});

test("the changes add up until a state is shown, and count once", async () => {
  const guard = guardAnswering(change("accepted", [entry("notes/note-001.json")]));
  await guard.client.undo();
  const other = guardAnswering(change("accepted", [entry("comments/comment-001.json")]));
  await other.client.undo();

  expect(sorted(guard.takeChanged())).toEqual(["notes"]);
  expect(sorted(guard.takeChanged())).toEqual([]);
  expect(sorted(other.takeChanged())).toEqual(["comments"]);
});

test.each([
  ["a blocked change", change("blocked", [])],
  ["a change that names none", change("accepted", [])],
])("%s can have changed everything", async (_, answer) => {
  const guard = guardAnswering(answer);
  await guard.client.undo();
  expect(sorted(guard.takeChanged())).toEqual(EVERYTHING);
});

test.each([
  ["projectState", PROJECT],
  ["openProject", PROJECT],
  ["switchBranch", PROJECT],
  ["createBranchAt", PROJECT],
  ["migrateCurrentBranch", PROJECT],
  ["mergeFinish", PROJECT],
  ["pullRemote", { kind: "fastForwarded", project: PROJECT }],
  ["mergeIntoMainStart", { kind: "finished", project: PROJECT }],
  ["mergeIntoMainFinish", { kind: "finished", project: PROJECT }],
] as const)("the state of „%s“ can have changed everything", async (method, answer) => {
  const guard = guardAnswering(answer);
  await (guard.client[method] as (...input: unknown[]) => Promise<unknown>)("x", "y", null, null);
  expect(sorted(guard.takeChanged())).toEqual(EVERYTHING);
});

test("another setting of a view does not say what it changed either", async () => {
  const backend = new MockBackendClient({ folders: { [PROJECT.folder]: { project: PROJECT } } });
  const guard = new BackendGuard(backend);
  await guard.client.openProject(PROJECT.folder);
  for (const change of [
    () => guard.client.changeSavedView("storey-ground", []),
    () => guard.client.chooseRenovationFilter("renovation-filter-002"),
  ]) {
    guard.takeChanged();
    expect((await change()).status).toBe("ok");
    expect(sorted(guard.takeChanged())).toEqual(EVERYTHING);
  }
});

test.each([
  ["fetchRemote", "repository"],
  ["deleteBranch", "repository"],
  ["pullRemote", "repository"],
  ["githubIssues", "comments"],
] as const)("„%s“ brings no state, but the next one says that it changed the %s", async (method, subject) => {
  const guard = guardAnswering([]);
  await (guard.client[method] as (...input: unknown[]) => Promise<unknown>)("x");
  expect(sorted(guard.takeChanged())).toEqual([subject]);
});

test("the first change after the opening asks only for what it can have changed", async () => {
  const backend = new MockBackendClient();
  vi.spyOn(backend, "openProject").mockResolvedValue({ status: "ok", data: PROJECT });
  vi.spyOn(backend, "undo").mockResolvedValue({
    status: "ok",
    data: {
      status: "accepted",
      report: [],
      message: null,
      state: PROJECT,
      entries: [entry("objects/wall-001/object.json")],
    },
  });
  const guard = new BackendGuard(backend);
  await guard.client.openProject("x");
  const store = new ProjectStore(PROJECT, { holds: () => true }, guard);
  const before = store.revisions;

  await guard.client.undo();
  store.take({ ...PROJECT });

  const asked = SUBJECTS.filter((subject) => store.revisions[subject] !== before[subject]);
  expect(asked).toEqual(["components"]);
});

/** A store whose changes the test names, and whose states it may have come without their meshes. */
function storeWith() {
  let changed = new Set<Subject>();
  let complete = true;
  const store = new ProjectStore(PROJECT, { holds: () => complete }, {
    ...IDLE,
    takeChanged: () => {
      const taken = changed;
      changed = new Set();
      return taken;
    },
  });
  const take = (subjects: readonly Subject[], state: ProjectState = { ...PROJECT }) => {
    subjects.forEach((subject) => changed.add(subject));
    store.take(state);
  };
  return { store, take, setComplete: (value: boolean) => void (complete = value) };
}

const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 0)));

test("a question runs anew only once its answer can be another one, also one a dropped state changed", async () => {
  const { store, take, setComplete } = storeWith();
  const asked = vi.fn();
  let renders = 0;
  renderHook(
    () => {
      renders += 1;
      useAnswerEffect(["notes", "comments"], () => void asked(), []);
    },
    {
      wrapper: ({ children }: { children: ReactNode }) => (
        <ProjectProvider store={store}>{children}</ProjectProvider>
      ),
    },
  );
  renders = 0;
  expect(asked).toHaveBeenCalledTimes(1);

  take(["components"]);
  await settle();
  expect(asked).toHaveBeenCalledTimes(1);

  take(["notes", "comments"]);
  await settle();
  expect(asked).toHaveBeenCalledTimes(2);

  setComplete(false);
  take(["notes"]);
  await settle();
  expect(asked).toHaveBeenCalledTimes(2);
  setComplete(true);
  take(["components"]);
  await settle();
  expect(asked).toHaveBeenCalledTimes(3);

  act(() => store.outdate(["comments"]));
  expect(asked).toHaveBeenCalledTimes(4);
  expect(renders).toBe(0);
});

test("a question that failed runs anew after the next state, whatever that changed, and once per state", async () => {
  const { store, take } = storeWith();
  let fails = true;
  const asked = vi.fn();
  const { result } = renderHook(
    () =>
      useAnswerEffect(
        ["notes"],
        (failed) => {
          asked();
          if (fails) {
            failed();
          }
        },
        [],
      ),
    {
      wrapper: ({ children }: { children: ReactNode }) => (
        <ProjectProvider store={store}>{children}</ProjectProvider>
      ),
    },
  );
  await settle();
  expect(asked).toHaveBeenCalledTimes(1);

  // No new state, and none of its subjects.
  act(() => store.outdate(["comments"]));
  expect(asked).toHaveBeenCalledTimes(1);

  take(["components"]);
  await settle();
  expect(asked).toHaveBeenCalledTimes(2);

  fails = false;
  take([]);
  await settle();
  expect(asked).toHaveBeenCalledTimes(3);
  take(["components"]);
  await settle();
  expect(asked).toHaveBeenCalledTimes(3);

  // What fails only later is told with the function the hook gives.
  result.current();
  take([]);
  await settle();
  expect(asked).toHaveBeenCalledTimes(4);
});

test("a shared question is asked once until its answer can be another one, and an error is not kept", async () => {
  const { store, take } = storeWith();
  const backend = new BackendGuard(new MockBackendClient({})).client;
  const ask = vi.fn(async (): Promise<Result<number, ErrorMessage>> => ({ status: "ok", data: 1 }));
  const kept: Question<number> = { key: "kept", of: ["components"], keep: true, ask };

  await Promise.all([store.load(backend, kept), store.load(backend, kept)]);
  take(["notes"]);
  await store.load(backend, kept);
  expect(ask).toHaveBeenCalledTimes(1);

  take(["components"]);
  ask.mockResolvedValueOnce({ status: "error", error: { message: "Nein" } });
  await Promise.all([store.load(backend, kept), store.load(backend, kept)]);
  expect(ask).toHaveBeenCalledTimes(2);
  expect(await store.load(backend, kept)).toEqual({ status: "ok", data: 1 });
  expect(ask).toHaveBeenCalledTimes(3);

  // Without `keep` only those who ask at the same time share it.
  ask.mockClear();
  const shared: Question<number> = { ...kept, key: "shared", keep: false };
  await Promise.all([store.load(backend, shared), store.load(backend, shared)]);
  expect(ask).toHaveBeenCalledTimes(1);
  await store.load(backend, shared);
  expect(ask).toHaveBeenCalledTimes(2);
});

test("an answer on its way from before a change is not given for the state after it", async () => {
  const { store, take } = storeWith();
  const backend = new BackendGuard(new MockBackendClient({})).client;
  const answers: ((result: Result<string, ErrorMessage>) => void)[] = [];
  const question: Question<string> = {
    key: "branches",
    of: ["repository"],
    ask: () => new Promise((resolve) => void answers.push(resolve)),
  };
  const before = store.load(backend, question);
  take(["repository"]);
  const after = store.load(backend, question);
  answers[0]!({ status: "ok", data: "alt" });
  answers[1]!({ status: "ok", data: "neu" });

  expect(await before).toEqual({ status: "ok", data: "alt" });
  expect(await after).toEqual({ status: "ok", data: "neu" });
});
