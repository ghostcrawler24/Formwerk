import { expect, test } from "vitest";

import type { ErrorMessage, Result } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";

/*
 * Der Merge mit der Host-Kette (#645) im Mock wie im Kern
 * (`crates/project-kernel/tests/merge_parts.rs`): Main IDs Ebene für Ebene, und was eine Seite
 * aus einem Bauteil herausnahm, bevor sie es löschte, bleibt im Projekt.
 */

const FOLDER = "C:/Projekte/Musterhaus";

function ok<T>(result: Result<T, ErrorMessage>): T {
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

/** wall-001 and wall-002, freeform-001 in wall-001 and freeform-002 in that, on `variante`. */
async function onVariante(): Promise<MockBackendClient> {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 6, y: 3 } },
    ]),
  ];
  const freeform = { objectType: "freeform", name: "Kasten" };
  const backend = new MockBackendClient({
    folders: {
      [FOLDER]: {
        project,
        components: [
          { id: "freeform-001", hostId: "wall-001", ...freeform },
          { id: "freeform-002", hostId: "freeform-001", ...freeform },
        ],
      },
    },
  });
  ok(await backend.openProject(FOLDER));
  ok(await backend.createBranch("variante", null));
  ok(await backend.switchBranch("variante"));
  return backend;
}

/** The Freiformen of the Bauteil-Liste with their hosts. */
async function freeforms(backend: MockBackendClient): Promise<string[]> {
  return ok(await backend.componentList())
    .filter(({ objectType }) => objectType === "freeform")
    .map(({ id, hostId }) => (hostId == null ? id : `${id} in ${hostId}`));
}

/** Merges `source` into the current branch with everything taken. */
async function merge(backend: MockBackendClient, source: string): Promise<void> {
  ok(await backend.mergeStart(source));
  ok(await backend.mergeKeepAll());
  ok(await backend.mergeTakeAllWithoutConflict());
  ok(await backend.mergeFinish());
}

test("into main each component gets its Main ID after its host, level by level", async () => {
  const backend = await onVariante();
  const made = ok(
    await backend.createWindow({
      hostRef: "wall-001",
      distance: 0.5,
      anchor: "center",
      exteriorSide: "left",
      parameters: [{ key: "width", value: 0.5 }],
    }),
  );
  expect(made.message).toBeNull();
  const window = made.entries.find(({ operation }) => operation === "created")!.entityId;
  ok(await backend.moveIntoBlock({ entityIds: ["freeform-001"], hostRef: window }));
  ok(await backend.multiplyOpening({ entityId: window, count: 6, distance: 0.8 }));
  ok(await backend.modelCommit("Sieben Fenster", ""));
  ok(await backend.switchBranch("main"));
  await merge(backend, "variante");

  const [commit] = ok(await backend.history(0, 1));
  const mainIds = [...commit!.description.matchAll(/^- (\S+) heißt jetzt (\S+)$/gm)];
  expect(mainIds).toHaveLength(19);
  const numberOf = (id: string) => Number(id.split("-").at(-1));
  const hosts = new Map((await freeforms(backend)).map((row) => row.split(" in ") as [string, string]));
  expect(hosts.size).toBe(14);
  for (const [id, host] of hosts) {
    if (host.startsWith("freeform-")) {
      expect(numberOf(host), `${host} before ${id}`).toBeLessThan(numberOf(id));
    }
  }
});

test("what was taken out of a wall before it was deleted stays, on either side", async () => {
  for (const into of ["main", "variante"]) {
    const backend = await onVariante();
    ok(await backend.moveIntoBlock({ entityIds: ["freeform-001"], hostRef: "wall-002" }));
    ok(await backend.deleteObjects(["wall-001"]));
    ok(await backend.modelCommit("Ohne Südwand", ""));
    ok(await backend.switchBranch("main"));
    ok(await backend.createWall({ baseStorey: "storey-ground", start: [0, 9], end: [4, 9], parameters: [] }));
    ok(await backend.modelCommit("Nordwand", ""));
    ok(await backend.switchBranch(into));

    await merge(backend, into === "main" ? "variante" : "main");

    expect(await freeforms(backend), into).toEqual([
      "freeform-001 in wall-002",
      "freeform-002 in freeform-001",
    ]);
  }
});

test("a component both sides moved is one question about its host", async () => {
  for (const answer of ["target", "incoming"] as const) {
    const backend = await onVariante();
    ok(await backend.moveIntoBlock({ entityIds: ["freeform-001"], hostRef: "wall-002" }));
    ok(await backend.modelCommit("In die Nordwand", ""));
    ok(await backend.switchBranch("main"));
    ok(await backend.moveIntoBlock({ entityIds: ["freeform-001"], hostRef: null }));
    ok(await backend.modelCommit("Gelöst", ""));

    const { step2 } = ok(await backend.mergeStart("variante"));
    expect(step2.map(({ key, conflicts }) => [key, conflicts.map(({ path }) => path)])).toEqual([
      ["chg:freeform-001", ["references.hostRef"]],
    ]);
    ok(await backend.mergeKeepAll());
    ok(await backend.mergeAnswer("chg:freeform-001|references.hostRef", answer));
    ok(await backend.mergeFinish());

    expect(await freeforms(backend)).toEqual([
      answer === "target" ? "freeform-001" : "freeform-001 in wall-002",
      "freeform-002 in freeform-001",
    ]);
  }
});
