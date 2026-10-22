// Change Entries im Ergebnis (#137) at Seam C: like the core, the mock's result of every
// accepted change carries one entry per Project Entity with created, updated or deleted;
// a blocked change carries none.
//
// Why this test calls the mock and not `<App>`: `BackendClient` is the seam of the UI tests
// itself (ADR 0001), and the UI selects what a change created by these entries („Kopieren“,
// „Multiplizieren“, „Teilen“, „Stutzen“, a new Kriterien-Set), so the mock has to give them as
// the core does, Rückgängig and blocked changes included, which no screen shows. What the UI
// does with them, the tests through `<App>` show (copy, multiply, split-line, trim,
// find-select); the core's rule is tested at Seam A and B (`tests/change_entries.rs`).
import { expect, test } from "vitest";

import type { ChangeResult, ErrorMessage, ProjectState, Result } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** Musterhaus with wall-001 on y = 0 and wall-002 on y = 3, each 4 m along x. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  return project;
}

/** The mock with Musterhaus open. */
async function openMusterhaus(): Promise<MockBackendClient> {
  const backend = new MockBackendClient({
    recentProjects: [],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  expect((await backend.openProject(FOLDER)).status).toBe("ok");
  return backend;
}

/** The accepted or blocked result of a change. */
async function changed(result: Promise<Result<ChangeResult, ErrorMessage>>): Promise<ChangeResult> {
  const answer = await result;
  if (answer.status !== "ok") {
    throw new Error(answer.error.message);
  }
  return answer.data;
}

test("moving two walls gives two updated entries, deleting one a deleted one, Rückgängig a created one", async () => {
  const backend = await openMusterhaus();

  const moved = await changed(backend.moveObjects(["wall-001", "wall-002"], [1, 0]));

  expect(moved.status).toBe("accepted");
  expect(moved.entries).toEqual([
    { entityId: "wall-001", operation: "updated", recordPath: "objects/wall-001/object.json" },
    { entityId: "wall-002", operation: "updated", recordPath: "objects/wall-002/object.json" },
  ]);

  const deleted = await changed(backend.deleteObjects(["wall-002"]));

  expect(deleted.entries).toEqual([
    { entityId: "wall-002", operation: "deleted", recordPath: "objects/wall-002/object.json" },
  ]);

  const undone = await changed(backend.undo());

  expect(undone.entries).toEqual([
    { entityId: "wall-002", operation: "created", recordPath: "objects/wall-002/object.json" },
  ]);
});

test("a blocked change gives no entries", async () => {
  const backend = await openMusterhaus();

  const blocked = await changed(
    backend.createWall({
      baseStorey: "storey-upper",
      start: [0, 6],
      end: [4, 6],
      parameters: [],
      connections: { start: [], end: [] },
    }),
  );

  expect(blocked.status).toBe("blocked");
  expect(blocked.entries).toEqual([]);
});
