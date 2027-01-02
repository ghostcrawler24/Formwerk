import { expect, test } from "vitest";

import type {
  ChangeResult,
  ErrorMessage,
  ParameterSetting,
  ParameterValue,
  Result,
  SceneOpening,
} from "../src/backend/BackendClient";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";

/*
 * „Spiegeln“ einer Wand spiegelt ihre Fenster und Türen (#654), im Mock wie im Kern
 * (`crates/project-kernel/tests/mirrored_openings.rs`): Bandseite, Schieberichtung, Teilung und
 * Rahmenbreiten wechseln die Seite, auch in einer Kopie; zweimal gespiegelt ist wie zuvor.
 */

const FOLDER = "C:/Projekte/Musterhaus";

function data<T>(result: Result<T, ErrorMessage>): T {
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

function accepted(result: Result<ChangeResult, ErrorMessage>): void {
  const { status, message } = data(result);
  expect({ status, message }).toEqual({ status: "accepted", message: null });
}

const settings = (values: Record<string, ParameterValue>): ParameterSetting[] =>
  Object.entries(values).map(([key, value]) => ({ key, value }));

const mullion = (position: number): ParameterSetting[][] => [settings({ position, width: 0.08 })];

/** Unequal frame widths and fields, the frame 1.18 m wide. */
const UNEQUAL = settings({
  "frame.sides": "perSide",
  "frame.widths.left": 0.05,
  "frame.widths.right": 0.1,
  division: true,
  "division.mullions": mullion(0.4),
  "division.fields": [
    settings({ operation: "turn", hinge: "left" }),
    settings({ operation: "tiltTurn", hinge: "left" }),
  ],
});

/** wall-001, 6 m long, with a hinged door at 1 m, a sliding one at 3 m and a window at 5 m. */
async function backendWith(window: ParameterSetting[]): Promise<MockBackendClient> {
  const backend = new MockBackendClient({
    folders: {
      [FOLDER]: {
        project: mockProject(FOLDER, "Musterhaus"),
        components: [
          { id: "freeform-001", hostId: "window-001", objectType: "freeform", name: "Kasten" },
        ],
      },
    },
  });
  await backend.openProject(FOLDER);
  accepted(
    await backend.createWall({
      baseStorey: "storey-ground",
      start: [0, 0],
      end: [6, 0],
      parameters: settings({ height: 2.8, thickness: 0.24 }),
      connections: { start: [], end: [] },
    }),
  );
  // A new sliding door runs to the side of the tool's hinge.
  for (const [distance, hingeSide, more] of [
    [1, "left", {}],
    [3, "right", { doorKind: "sliding" }],
  ] as const) {
    accepted(
      await backend.createDoor({
        hostRef: "wall-001",
        distance,
        anchor: "center",
        hingeSide,
        swingSide: "left",
        parameters: settings({ width: 0.9, height: 2.1, ...more }),
      }),
    );
  }
  accepted(
    await backend.createWindow({
      hostRef: "wall-001",
      distance: 5,
      anchor: "center",
      exteriorSide: "right",
      parameters: settings({ width: 1.2, height: 1.4, sillHeight: 0.8 }),
    }),
  );
  if (window.length > 0) {
    accepted(await backend.changeObjectParameters(["window-001"], window));
  }
  return backend;
}

async function mirror(
  backend: MockBackendClient,
  entityIds: string[],
  copies = 0,
): Promise<Result<ChangeResult, ErrorMessage>> {
  return backend.transformObjects({
    entityIds,
    transformation: {
      kind: "mirror",
      axis: [
        [10, 0],
        [10, 1],
      ],
    },
    copies,
  });
}

async function opening(backend: MockBackendClient, id: string): Promise<SceneOpening> {
  const found = data(await backend.projectState())
    .scenes.flatMap((scene) => scene.openings ?? [])
    .find(({ entityId }) => entityId === id);
  if (found === undefined) {
    throw new Error(`no opening ${id}`);
  }
  return found;
}

/** The values `keys` of the opening `id`, a table by its cells without the position of the row. */
async function values(backend: MockBackendClient, id: string, keys: string[]): Promise<unknown[]> {
  const list = data(await backend.objectParameters([id]));
  return keys.map((key) => {
    const value = list.find((parameter) => parameter.key === key)?.value;
    return Array.isArray(value)
      ? value.map((row) =>
          row.filter((cell) => cell.key !== "row").map((cell) => cell.value),
        )
      : value;
  });
}

const WINDOW_KEYS = [
  "frame.widths.left",
  "frame.widths.right",
  "division.mullions",
  "division.fields",
];

const UNEQUAL_VALUES = [0.05, 0.1, [[0.4, 0.08]], [["turn", "left"], ["tiltTurn", "left"]]];
const MIRRORED_VALUES = [0.1, 0.05, [[0.78, 0.08]], [["tiltTurn", "right"], ["turn", "right"]]];

async function expectMirrored(backend: MockBackendClient, ids: [string, string, string]) {
  const [door, sliding, window] = ids;
  expect(await opening(backend, door)).toMatchObject({
    centerDistance: 5,
    hingeSide: "right",
    swingSide: "left",
  });
  expect(await values(backend, sliding, ["slideTo", "swingSide"])).toEqual(["left", "left"]);
  expect(await opening(backend, window)).toMatchObject({
    centerDistance: 1,
    exteriorSide: "right",
  });
  expect(await values(backend, window, WINDOW_KEYS)).toEqual(MIRRORED_VALUES);
}

test("a mirrored wall mirrors its windows and doors; mirrored twice, they are as before", async () => {
  const backend = await backendWith(UNEQUAL);
  const before = data(await backend.projectState()).scenes;

  accepted(await mirror(backend, ["wall-001"]));

  await expectMirrored(backend, ["door-001", "door-002", "window-001"]);
  accepted(await mirror(backend, ["window-001", "wall-001"]));
  expect(data(await backend.projectState()).scenes[0].openings).toEqual(before[0].openings);
  expect(await values(backend, "window-001", WINDOW_KEYS)).toEqual(UNEQUAL_VALUES);
});

test("the mirrored copy of a wall has mirrored windows and doors of its own with what sits in them", async () => {
  const backend = await backendWith(UNEQUAL);

  accepted(await mirror(backend, ["wall-001"], 1));

  await expectMirrored(backend, ["door-003", "door-004", "window-002"]);
  expect((await opening(backend, "window-002")).hostId).toBe("wall-002");
  expect(await values(backend, "window-001", WINDOW_KEYS)).toEqual(UNEQUAL_VALUES);
  const list = data(await backend.componentList());
  expect(list.find(({ id }) => id === "freeform-002")?.hostId).toBe("window-002");
});

test("values of the type become values of the mirrored window and go when it is mirrored back", async () => {
  for (const way of [
    (backend: MockBackendClient) => mirror(backend, ["wall-001"]),
    (backend: MockBackendClient) =>
      backend.flipOpenings({ entityIds: ["window-001"], flip: "hinge" }),
  ]) {
    const backend = await backendWith(UNEQUAL);
    accepted(await backend.saveAsType({ entityId: "window-001", name: "Holz" }));
    const origins = async () =>
      data(await backend.objectParameters(["window-001"]))
        .filter(({ key }) => WINDOW_KEYS.includes(key))
        .map(({ origin }) => origin);
    expect(await origins()).toEqual(["type", "type", "type", "type"]);

    accepted(await way(backend));

    expect(await values(backend, "window-001", WINDOW_KEYS)).toEqual(MIRRORED_VALUES);
    expect(await origins()).toEqual(["override", "override", "override", "override"]);
    accepted(await way(backend));
    expect(await origins()).toEqual(["type", "type", "type", "type"]);
  }
});

test("a window without its wall is not mirrored, with the text of the core", async () => {
  const backend = await backendWith([]);

  expect(await mirror(backend, ["window-001"])).toEqual({
    status: "error",
    error: {
      message:
        "invalid change: window-001 is a Subblock of wall-001 and mirrors only with its host",
    },
  });
});
