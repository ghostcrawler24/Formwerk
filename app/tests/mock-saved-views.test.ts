import { expect, test } from "vitest";

import type { ErrorMessage, ProjectSavedView, Result } from "../src/backend/BackendClient";
import { MockBackendClient } from "../src/backend/MockBackendClient";
import { mockSavedView } from "../src/backend/mock/SavedViews";

// Die Saved Views des Mocks (#580) im Merge, wie im Kern (`project-kernel/tests/saved_views.rs`):
// je Feld wie eine Notiz, eine neue aus dem Branch bekommt in `main` ihre Main ID.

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
