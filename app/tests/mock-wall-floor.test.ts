import { expect, test } from "vitest";

import type { ErrorMessage, ParameterValue, Result } from "../src/backend/BackendClient";
import { MockBackendClient } from "../src/backend/MockBackendClient";
import { mockProject } from "../src/backend/mock/Scene";

/*
 * Der Boden der Wand im Mock (#667): Wie im Kern ist `SceneWall.floor` die Höhe des Geschosses plus
 * der Versatz unten, gleich welche Änderung die beiden setzt. Auch Kopien und Teile einer Wand
 * haben den Versatz ihres Originals, und der Körper steht auf diesem Boden.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const GROUND = { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 };
const UPPER = { id: "storey-001", name: "Obergeschoss", elevation: 3, height: 3 };

function ok<T>(result: Result<T, ErrorMessage>): T {
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

/** Draws a wall on the Erdgeschoss from `start` to `end`, its floor `baseOffset` above it. */
async function drawWall(
  backend: MockBackendClient,
  start: [number, number],
  end: [number, number],
  baseOffset: number,
): Promise<void> {
  ok(
    await backend.createWall({
      baseStorey: GROUND.id,
      start,
      end,
      parameters: [
        { key: "height", value: 2.8 },
        { key: "thickness", value: 0.24 },
        { key: "baseOffset", value: baseOffset },
      ],
    }),
  );
}

/** Musterhaus with an Obergeschoss at 3 m and wall-001 from (0, 0) to (4, 0), 0.5 m up. */
async function raisedWall(): Promise<MockBackendClient> {
  const backend = new MockBackendClient({
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
  });
  ok(await backend.openProject(FOLDER));
  ok(await backend.changeStoreys([GROUND, { ...UPPER, id: null }]));
  await drawWall(backend, [0, 0], [4, 0], 0.5);
  return backend;
}

/** Sets the parameter `key` of wall-001 to `value`. */
async function setWall(
  backend: MockBackendClient,
  key: string,
  value: ParameterValue,
): Promise<void> {
  ok(await backend.changeObjectParameters(["wall-001"], [{ key, value }]));
}

/** The floor of each wall by its ID, after a look at its body, which stands on it. */
async function floors(backend: MockBackendClient): Promise<Record<string, number>> {
  const { scenes, allStoreysScene } = ok(await backend.projectState());
  const walls = scenes.flatMap((scene) => scene.walls);
  for (const { entityId, floor } of walls) {
    const { meshKey } = allStoreysScene.meshes.find((mesh) => mesh.entityId === entityId)!;
    const { positions } = (await backend.meshes([meshKey])).meshes.get(meshKey)!;
    const heights = [...positions].filter((_, index) => index % 3 === 2);
    expect(Math.min(...heights), entityId).toBeCloseTo(floor, 5);
  }
  return Object.fromEntries(walls.map(({ entityId, floor }) => [entityId, floor]));
}

test("the floor of a wall follows its settings, also back with „Rückgängig“", async () => {
  const backend = await raisedWall();
  expect(await floors(backend)).toEqual({ "wall-001": 0.5 });

  await setWall(backend, "baseOffset", 0.2);
  expect(await floors(backend)).toEqual({ "wall-001": 0.2 });

  // With a Top Storey the offset starts again at 0.
  await setWall(backend, "topStorey", UPPER.id);
  expect(await floors(backend)).toEqual({ "wall-001": 0 });

  ok(await backend.undo());
  expect(await floors(backend)).toEqual({ "wall-001": 0.2 });

  await setWall(backend, "baseStorey", UPPER.id);
  expect(await floors(backend)).toEqual({ "wall-001": 3.2 });
});

test("„Erhöhen“ raises the floor of a wall, and each raised copy has its own", async () => {
  const backend = await raisedWall();
  const raise = (copies: number) =>
    backend.transformObjects({
      entityIds: ["wall-001"],
      transformation: { kind: "raise", difference: 0.25 },
      copies,
    });

  ok(await raise(0));
  expect(await floors(backend)).toEqual({ "wall-001": 0.75 });

  ok(await raise(2));
  expect(await floors(backend)).toEqual({ "wall-001": 0.75, "wall-002": 1, "wall-003": 1.25 });
});

test("a copy moved in plan stands as high as its original", async () => {
  const backend = await raisedWall();

  ok(
    await backend.transformObjects({
      entityIds: ["wall-001"],
      transformation: { kind: "move", offset: [0, 2] },
      copies: 1,
    }),
  );

  expect(await floors(backend)).toEqual({ "wall-001": 0.5, "wall-002": 0.5 });
});

test("the floor of a wall goes along with its Storey, to another one and into the copy there", async () => {
  const backend = await raisedWall();

  ok(await backend.moveToStoreys(["wall-001"], [UPPER.id], true));
  expect(await floors(backend)).toEqual({ "wall-001": 0.5, "wall-002": 3.5 });

  ok(await backend.changeStoreys([{ ...GROUND, height: 3.2 }, { ...UPPER, elevation: 3.2 }]));
  expect(await floors(backend)).toEqual({ "wall-001": 0.5, "wall-002": 3.7 });

  ok(await backend.moveToStoreys(["wall-001"], [UPPER.id], false));
  expect(await floors(backend)).toEqual({ "wall-001": 3.7, "wall-002": 3.7 });
});

test("„Einfügen“ gives the copy the offset the wall had when it was copied", async () => {
  const backend = await raisedWall();
  ok(await backend.copyToClipboard(["wall-001"]));
  await setWall(backend, "baseOffset", 0.1);

  ok(await backend.pasteFromClipboard(UPPER.id));

  expect(await floors(backend)).toEqual({ "wall-001": 0.1, "wall-002": 3.5 });
});

test("the parts of a wall stand as high as the whole one", async () => {
  const bent = await raisedWall();
  ok(await bent.splitWall({ wallId: "wall-001", distance: 2, target: [2, 1] }));
  expect(await floors(bent)).toEqual({ "wall-001": 0.5, "wall-002": 0.5 });

  const divided = await raisedWall();
  ok(
    await divided.splitObjects(
      ["wall-001"],
      [
        [2, -1],
        [2, 1],
      ],
    ),
  );
  expect(await floors(divided)).toEqual({ "wall-001": 0.5, "wall-002": 0.5 });

  // „Stutzen“ between two crossing walls leaves a wall on either side.
  const trimmed = await raisedWall();
  await drawWall(trimmed, [1, -1], [1, 1], 0);
  await drawWall(trimmed, [3, -1], [3, 1], 0);
  ok(await trimmed.trimWall({ wallId: "wall-001", point: [2, 0] }));
  expect(await floors(trimmed)).toEqual({
    "wall-001": 0.5,
    "wall-002": 0,
    "wall-003": 0,
    "wall-004": 0.5,
  });
});
