import { expect, test } from "vitest";

import type { ChangeResult, ErrorMessage, Result } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";

/*
 * „In Block aufnehmen“ und „Aus Block lösen“ (#642) im Mock wie im Kern
 * (`crates/project-kernel/tests/move_into_block.rs`). Den Weg vom Block in die Wand und zurück
 * hält das Golden File `parity/in-block-aufnehmen.json` fest.
 */

const FOLDER = "C:/Projekte/Musterhaus";

/** wall-001 and wall-002, freeform-001 with freeform-002 in it, and generic-001. */
async function openBackend(): Promise<MockBackendClient> {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  const storeyId = "storey-ground";
  const backend = new MockBackendClient({
    folders: {
      [FOLDER]: {
        project,
        components: [
          { id: "freeform-001", objectType: "freeform", storeyId },
          { id: "freeform-002", objectType: "freeform", hostId: "freeform-001" },
          { id: "generic-001", objectType: "genericObject", storeyId },
        ],
      },
    },
  });
  await backend.openProject(FOLDER);
  return backend;
}

async function lockLayerOfTheWalls(backend: MockBackendClient): Promise<void> {
  accepted(
    await backend.changeCadAttributes(
      [{ action: "change", id: "layer-001", settings: [{ key: "locked", value: true }] }],
      "Layer sperren",
    ),
  );
}

function accepted(result: Result<ChangeResult, ErrorMessage>): ChangeResult {
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  expect(result.data.message).toBeNull();
  return result.data;
}

/** The Freiformen and Objekte with their host or Storey. */
async function places(backend: MockBackendClient): Promise<string[]> {
  const list = await backend.componentList();
  if (list.status !== "ok") {
    throw new Error(list.error.message);
  }
  return list.data.map(({ id, hostId, storeyId }) =>
    hostId == null ? `${id} on ${storeyId}` : `${id} in ${hostId}`,
  );
}

const START = [
  "freeform-001 on storey-ground",
  "freeform-002 in freeform-001",
  "generic-001 on storey-ground",
];

test("several go into a wall at once and out again, each time in one Undo Step", async () => {
  const backend = await openBackend();
  const all = ["freeform-002", "freeform-001", "generic-001"];

  const taken = accepted(await backend.moveIntoBlock({ entityIds: all, hostRef: "wall-002" }));

  expect(taken.state.undo).toBe("In Block aufnehmen");
  expect(taken.entries).toEqual(
    ["freeform-001", "freeform-002", "generic-001"].map((entityId) => ({
      entityId,
      operation: "updated",
      recordPath: `objects/wall-002/${entityId}.json`,
    })),
  );
  const inside = ["freeform-001 in wall-002", START[1], "generic-001 in wall-002"];
  expect(await places(backend)).toEqual(inside);

  const released = accepted(await backend.moveIntoBlock({ entityIds: all, hostRef: null }));
  expect(released.state.undo).toBe("Aus Block lösen");
  expect(await places(backend)).toEqual(START);
  accepted(await backend.undo());
  expect(await places(backend)).toEqual(inside);
  accepted(await backend.undo());
  expect(await places(backend)).toEqual(START);
});

test("what the kernel refuses the mock refuses in its words", async () => {
  const backend = await openBackend();
  const messages = [];
  for (const change of [
    { entityIds: ["freeform-001"], hostRef: "freeform-002" },
    { entityIds: ["generic-001"], hostRef: "generic-001" },
    { entityIds: ["freeform-001"], hostRef: null },
    { entityIds: ["wall-001"], hostRef: "wall-002" },
    { entityIds: ["freeform-001"], hostRef: "wall-009" },
    { entityIds: [], hostRef: null },
  ]) {
    const result = await backend.moveIntoBlock(change);
    messages.push(result.status === "error" ? result.error.message : result.data.status);
  }

  expect(messages).toEqual([
    "Die Freiform freeform-001 lässt sich nicht in freeform-002 aufnehmen: freeform-002 sitzt " +
      "selbst in freeform-001.",
    "Das Bauteil generic-001 lässt sich nicht in sich selbst aufnehmen.",
    "invalid change: freeform-001 sits in no component",
    "invalid change: wall-001 is no freeform or genericObject of the project",
    "invalid change: host wall-009 is no 3D Object of the project",
    "invalid change: no component given to take into a Block or out of it",
  ]);
  expect(await places(backend)).toEqual(START);
});

test("a host on a locked Layer takes nothing in", async () => {
  const backend = await openBackend();
  await lockLayerOfTheWalls(backend);

  const result = await backend.moveIntoBlock({ entityIds: ["generic-001"], hostRef: "wall-001" });

  expect(result).toMatchObject({
    status: "ok",
    data: {
      status: "blocked",
      message: expect.stringMatching(
        /^Die Bauteile wurden nicht aufgenommen: Die Wand wall-001 liegt auf dem gesperrten Layer „.+“\.$/,
      ),
    },
  });
  expect(await places(backend)).toEqual(START);
});

test("a stair hosts like every other component: what sits in it goes along with it", async () => {
  const backend = await openBackend();
  const storeys = accepted(
    await backend.changeStoreys([
      { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 2.8 },
      { id: null, name: "Obergeschoss", elevation: 2.8, height: 2.8 },
      { id: null, name: "Dachgeschoss", elevation: 5.6, height: 2.8 },
    ]),
  ).state.storeys;
  const upper = storeys[1];
  accepted(
    await backend.createStair({
      baseStorey: "storey-ground",
      topStorey: upper.id,
      walkingLine: [
        [10, 1],
        [14.2, 1],
      ],
      parameters: [],
    }),
  );

  const taken = accepted(
    await backend.moveIntoBlock({ entityIds: ["freeform-001"], hostRef: "stair-001" }),
  );
  expect(taken.entries.map(({ recordPath }) => recordPath)).toEqual([
    "objects/stair-001/freeform-001.json",
    "objects/stair-001/freeform-002.json",
  ]);
  const hits = async (field: string, value: string) => {
    const found = await backend.selectByCriteria(
      [{ field, operator: "is", value }],
      "storey-ground",
      null,
    );
    return found.status === "ok" ? found.data.sort() : found.error.message;
  };
  expect(await hits("host", "stair-001")).toEqual(["freeform-001"]);
  expect(await hits("block", "stair-001")).toEqual(["freeform-001", "freeform-002", "stair-001"]);

  // Listed beside the stair, it goes along with it and not twice.
  const both = ["stair-001", "freeform-001"];
  accepted(await backend.moveObjects(both, [0, 1]));
  accepted(await backend.moveToStoreys(both, [upper.id], false));
  const listed = await backend.componentList();
  const nested = listed.status === "ok" ? listed.data.find(({ id }) => id === "freeform-002") : null;
  expect(nested?.storeyId).toBe(upper.id);

  accepted(
    await backend.transformObjects({
      entityIds: both,
      transformation: { kind: "move", offset: [0, 3] },
      copies: 1,
    }),
  );
  const copies = ["stair-002 on storey-001", "freeform-003 in stair-002", "freeform-004 in freeform-003"];
  expect(await places(backend)).toEqual(expect.arrayContaining(copies));
  await backend.copyToClipboard(["stair-002", "freeform-003"]);
  accepted(await backend.pasteFromClipboard("storey-ground"));
  const pasted = ["stair-003 on storey-ground", "freeform-005 in stair-003", "freeform-006 in freeform-005"];
  expect(await places(backend)).toEqual(expect.arrayContaining(pasted));

  accepted(await backend.deleteObjects(both));
  accepted(await backend.deleteObjects(["stair-003"]));
  expect((await places(backend)).sort()).toEqual([START[2], ...copies].sort());
  accepted(await backend.moveIntoBlock({ entityIds: ["freeform-003"], hostRef: null }));
  expect(await places(backend)).toContain("freeform-003 on storey-001");
});
