import { expect, test } from "vitest";

import type { ChangeResult, ErrorMessage, NewWall, Result } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";

/*
 * Die Host-Kette (#639) im Mock wie im Kern (`crates/project-kernel/tests/host_chain_changes.rs`):
 * Was in einem Fenster sitzt, geht auf jeder Ebene mit, und Kopien bekommen eigene IDs und Hosts.
 */

const FOLDER = "C:/Projekte/Musterhaus";

function accepted(result: Result<ChangeResult, ErrorMessage>): ChangeResult {
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  expect(result.data.message).toBeNull();
  expect(result.data.status).toBe("accepted");
  return result.data;
}

function wall(y: number): NewWall {
  return {
    baseStorey: "storey-ground",
    start: [0, y],
    end: [6, y],
    parameters: [
      { key: "height", value: 2.8 },
      { key: "thickness", value: 0.24 },
    ],
    connections: { start: [], end: [] },
  };
}

/**
 * wall-001 with window-001, in it freeform-001 and in that freeform-002, which no scene draws,
 * and wall-002.
 */
async function chainBackend(): Promise<MockBackendClient> {
  const freeform = { objectType: "freeform", name: "Kasten" };
  const backend = new MockBackendClient({
    folders: {
      [FOLDER]: {
        project: mockProject(FOLDER, "Musterhaus"),
        components: [
          { id: "freeform-001", hostId: "window-001", ...freeform },
          { id: "freeform-002", hostId: "freeform-001", ...freeform },
        ],
      },
    },
  });
  await backend.openProject(FOLDER);
  accepted(await backend.createWall(wall(0)));
  accepted(await backend.createWall(wall(3)));
  accepted(
    await backend.createWindow({
      hostRef: "wall-001",
      distance: 1.5,
      anchor: "center",
      exteriorSide: "left",
      parameters: [{ key: "width", value: 1 }],
    }),
  );
  return backend;
}

/** The Freiformen of the Bauteil-Liste with their hosts. */
async function freeforms(backend: MockBackendClient): Promise<string[]> {
  const list = await backend.componentList();
  if (list.status !== "ok") {
    throw new Error(list.error.message);
  }
  return list.data
    .filter(({ objectType }) => objectType === "freeform")
    .map(({ id, hostId }) => `${id} in ${hostId}`);
}

const CHAIN = ["freeform-001 in window-001", "freeform-002 in freeform-001"];

test("a window into another wall takes the files of all that sits in it along", async () => {
  const backend = await chainBackend();

  const { entries } = accepted(
    await backend.rehostOpening({ entityId: "window-001", hostRef: "wall-002", centerDistance: 3 }),
  );

  expect(entries).toEqual(
    ["freeform-001", "freeform-002", "window-001"].map((entityId) => ({
      entityId,
      operation: "updated",
      recordPath: `objects/wall-002/${entityId}.json`,
    })),
  );
  expect(await freeforms(backend)).toEqual(CHAIN);
});

test("each copy of a multiplied window has a chain of its own", async () => {
  const backend = await chainBackend();

  accepted(await backend.multiplyOpening({ entityId: "window-001", count: 2, distance: 1.5 }));

  expect(await freeforms(backend)).toEqual([
    ...CHAIN,
    "freeform-003 in window-002",
    "freeform-004 in freeform-003",
    "freeform-005 in window-003",
    "freeform-006 in freeform-005",
  ]);
  accepted(await backend.undo());
  expect(await freeforms(backend)).toEqual(CHAIN);
});

test("a wall selected with what sits in it at any depth goes as the wall", async () => {
  const selection = ["freeform-002", "wall-001"];
  const actions: ((backend: MockBackendClient, ids: string[]) => Promise<unknown>)[] = [
    async (backend, ids) => accepted(await backend.moveObjects(ids, [0, 1])),
    async (backend, entityIds) =>
      accepted(
        await backend.transformObjects({
          entityIds,
          transformation: { kind: "raise", difference: 1 },
          copies: 0,
        }),
      ),
    async (backend, entityIds) =>
      accepted(
        await backend.transformObjects({
          entityIds,
          transformation: { kind: "move", offset: [0, 1] },
          copies: 1,
        }),
      ),
    async (backend, ids) => accepted(await backend.moveToStoreys(ids, ["storey-ground"], true)),
    async (backend, ids) => {
      expect(await backend.copyToClipboard(ids)).toEqual({ status: "ok", data: null });
      return accepted(await backend.pasteFromClipboard("storey-ground"));
    },
  ];
  for (const action of actions) {
    const alone = await action(await chainBackend(), ["wall-001"]);
    expect(await action(await chainBackend(), selection)).toEqual(alone);
  }
});

test("without a host above it, what sits in a window is the error of the core", async () => {
  const backend = await chainBackend();

  expect(await backend.moveToStoreys(["freeform-001"], ["storey-ground"], false)).toEqual({
    status: "error",
    error: {
      message:
        "invalid change: freeform-001 is a Subblock of window-001 and goes to another storey only with its host",
    },
  });
});

test("what sits in a drawn window has the Storey and the Block of its wall (#640)", async () => {
  const backend = await chainBackend();
  const inBlock = await backend.selectByCriteria(
    [{ field: "block", operator: "is", value: "wall-001" }],
    "storey-ground",
    null,
  );

  expect(inBlock).toEqual({
    status: "ok",
    data: ["wall-001", "window-001", "freeform-001", "freeform-002"],
  });
  const listed = await backend.componentList();
  expect(listed.status === "ok" && listed.data.map(({ id, storeyId }) => [id, storeyId])).toEqual([
    ["freeform-001", "storey-ground"],
    ["freeform-002", "storey-ground"],
  ]);
});

test("deleting a wall deletes what sits in it at any depth, each with its Working Change (#641)", async () => {
  const backend = await chainBackend();
  const committed = await backend.modelCommit("Kette", "");
  expect(committed.status).toBe("ok");

  const { entries } = accepted(await backend.deleteObjects(["wall-001"]));

  const chain = ["freeform-001", "freeform-002", "wall-001", "window-001"];
  expect(entries.map(({ entityId, operation }) => [entityId, operation])).toEqual(
    chain.map((id) => [id, "deleted"]),
  );
  expect(await freeforms(backend)).toEqual([]);
  const changes = await backend.workingChanges();
  expect(
    changes.status === "ok" &&
      changes.data.entries.map(({ entityId, name, operation, hostId }) => [
        entityId,
        name,
        operation,
        hostId,
      ]),
  ).toEqual([
    ["freeform-001", "Freiform", "deleted", "window-001"],
    ["freeform-002", "Freiform", "deleted", "freeform-001"],
    ["wall-001", "Wand", "deleted", null],
    ["window-001", "Fenster", "deleted", "wall-001"],
  ]);
  const compared = await backend.compareScene("storey-ground", { kind: "lastCommit" }, null, null);
  expect(
    compared.status === "ok" && compared.data.changes.map(({ entityId }) => entityId),
  ).toEqual(chain);

  accepted(await backend.undo());
  expect(await freeforms(backend)).toEqual(CHAIN);
});

test("deleting a component within the chain leaves its host and takes what sits in it (#641)", async () => {
  const backend = await chainBackend();

  accepted(await backend.deleteObjects(["freeform-001"]));
  expect(await freeforms(backend)).toEqual([]);
  accepted(await backend.undo());

  const { entries } = accepted(await backend.deleteObjects(["window-001"]));
  expect(entries.map(({ entityId }) => entityId)).toEqual([
    "freeform-001",
    "freeform-002",
    "window-001",
  ]);
  expect(await freeforms(backend)).toEqual([]);
});
