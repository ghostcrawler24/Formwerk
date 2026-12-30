import { expect, test } from "vitest";

import type {
  ChangeResult,
  ErrorMessage,
  NewStair,
  Result,
  WalkingLineOperation,
} from "../src/backend/BackendClient";
import { MockBackendClient } from "../src/backend/MockBackendClient";

/*
 * Die Treppe im Mock (#604), wo der Paritätstest nicht hinsieht: Sie bleibt beim Öffnen und im
 * Model Commit erhalten, geht durch Branch und Merge wie jedes Bauteil, und Suche, Liste und
 * CAD-Attribute kennen sie.
 */

const FOLDER = "C:/Projekte/Musterhaus";

const STAIR: NewStair = {
  baseStorey: "storey-ground",
  topStorey: "storey-001",
  walkingLine: [
    [1, 2],
    [5.2, 2],
  ],
  parameters: [],
};

/** The data of `answer`, which must be no error. */
async function data<T>(answer: Promise<Result<T, ErrorMessage>>): Promise<T> {
  const result = await answer;
  if (result.status === "error") {
    throw new Error(result.error.message);
  }
  return result.data;
}

/** The change `answer`, which must be accepted. */
async function accepted(answer: Promise<Result<ChangeResult, ErrorMessage>>): Promise<ChangeResult> {
  const result = await data(answer);
  expect(result.message ?? null).toBeNull();
  expect(result.status).toBe("accepted");
  return result;
}

/** A new project of two Storeys with `stair-001` from the ground up. */
async function withStair(): Promise<MockBackendClient> {
  const backend = new MockBackendClient({ folders: { [FOLDER]: { files: [] } } });
  await data(backend.createProject(FOLDER));
  await accepted(
    backend.changeStoreys([
      { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 2.8 },
      { id: null, name: "Obergeschoss", elevation: 2.8, height: 2.8 },
    ]),
  );
  await accepted(backend.createStair(STAIR));
  return backend;
}

/** The value `key` of the component `id`. */
async function valueOf(backend: MockBackendClient, id: string, key: string): Promise<unknown> {
  const values = await data(backend.objectParameters([id]));
  return values.find((value) => value.key === key)?.value;
}

test("a stair is still there after the project is opened again, and its ID is never given out twice", async () => {
  const backend = await withStair();
  await accepted(backend.changeObjectParameters(["stair-001"], [{ key: "width", value: 1.3 }]));

  await data(backend.openProject(FOLDER));

  expect(await valueOf(backend, "stair-001", "width")).toBe(1.3);
  await accepted(backend.deleteObjects(["stair-001"]));
  const again = await accepted(backend.createStair(STAIR));
  expect(again.entries.map(({ entityId }) => entityId)).toEqual(["stair-002"]);
});

test("the list, the criteria and the CAD Attributes know a stair", async () => {
  const backend = await withStair();

  expect(await data(backend.componentList())).toEqual([
    {
      id: "stair-001",
      objectType: "stair",
      name: "Treppe",
      storeyId: "storey-ground",
      aiAccess: "free",
    },
  ]);
  const hits = (field: string, value: string | number) =>
    data(backend.selectByCriteria([{ field, operator: "is", value }], null));
  expect(await hits("type", "stair")).toEqual(["stair-001"]);
  expect(await hits("height", 2.8)).toEqual(["stair-001"]);
  expect(await hits("height", 3)).toEqual([]);

  const layers = (await data(backend.cadAttributes())).find(({ kind }) => kind === "layer");
  expect(layers?.entries.filter(({ usages }) => usages > 0)).toHaveLength(1);
});

test("a stair on a locked Layer cannot be changed", async () => {
  const backend = await withStair();
  const layer = String(await valueOf(backend, "stair-001", "layerRef"));
  await accepted(
    backend.changeCadAttributes([
      { action: "change", id: layer, settings: [{ key: "locked", value: true }] },
    ]),
  );

  const result = await data(backend.moveObjects(["stair-001"], [1, 0]));

  expect(result.status).toBe("blocked");
  expect(result.message).toMatch(
    /^Die Bauteile wurden nicht verschoben: Die Treppe stair-001 liegt auf dem gesperrten Layer „.+“\.$/,
  );
});

test("a Storey a stair leads to cannot go", async () => {
  const backend = await withStair();

  const result = await data(
    backend.changeStoreys([
      { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 2.8 },
    ]),
  );

  expect(result.status).toBe("blocked");
  expect(result.message).toBe(
    "Die Geschosse wurden nicht geändert: topStorey references missing Storey storey-001.",
  );
});

test("a stair of another branch comes with the merge", async () => {
  const backend = await withStair();
  await data(backend.modelCommit("Treppe", ""));
  await data(backend.createBranch("variante", null));
  await accepted(backend.changeObjectParameters(["stair-001"], [{ key: "width", value: 1.4 }]));
  await accepted(backend.createStair({ ...STAIR, walkingLine: [[1, 6], [5.2, 6]] }));
  await data(backend.modelCommit("Breiter und eine zweite", ""));
  await data(backend.switchBranch("main", null));
  expect(await valueOf(backend, "stair-001", "width")).toBe(1);

  await data(backend.mergeStart("variante"));
  await data(backend.mergeTakeAllWithoutConflict());
  await data(backend.mergeFinish());

  expect(await valueOf(backend, "stair-001", "width")).toBe(1.4);
  expect((await data(backend.componentList())).map(({ id }) => id)).toEqual([
    "stair-001",
    "stair-002",
  ]);
});

test("the floor plan draws the axis of the handrail with the other lines (#608)", async () => {
  const backend = await withStair();
  const railsAt = async (y: number) => {
    const { lines } = (await data(backend.openProject(FOLDER))).scenes[0];
    return lines
      .filter(({ points }) => points.every((point) => Math.abs(point[1] - y) < 1e-6))
      .map(({ points, lineType }) => [points[0][0], points[points.length - 1][0], lineType]);
  };
  // 0.05 m and half of its 0.042 m inside the edges at y = 1.5 and 2.5.
  const [right, left] = [1.571, 2.429];
  expect(await railsAt(left)).toEqual([]);

  await accepted(
    backend.changeObjectParameters(["stair-001"], [{ key: "handrail.enabled", value: true }]),
  );
  for (const y of [right, left]) {
    const [before, beyond, ...others] = await railsAt(y);
    expect(others).toEqual([]);
    expect(before[0]).toBe(1);
    // The Line Type of the cut contour, like sides and risers (`scene/stair.rs`).
    expect(before[2]).toBe("line-type-001");
    expect(before[1]).toBeCloseTo(Number(beyond[0]), 9);
    expect(beyond[1]).toBeCloseTo(5.2, 9);
    expect(beyond[2]).toBe("builtin:hidden");
  }

  await accepted(
    backend.changeObjectParameters(["stair-001"], [{ key: "handrail.side", value: "left" }]),
  );
  expect(await railsAt(right)).toEqual([]);
  expect(await railsAt(left)).toHaveLength(2);
});

test("a handrail without room in the width or on the steps is refused like in the kernel (#608)", async () => {
  const backend = await withStair();
  const refused = async (parameters: Record<string, string | number | boolean>) => {
    const settings = Object.entries({ "handrail.enabled": true, ...parameters });
    const { message, status } = await data(
      backend.changeObjectParameters(
        ["stair-001"],
        settings.map(([key, value]) => ({ key, value })),
      ),
    );
    return status === "accepted" ? null : message;
  };

  expect(await refused({ "handrail.wallOffset": 0.458 })).toContain(
    "parameters.handrail.wallOffset must be less than the half width without the handrail of 0.458 m",
  );
  expect(await refused({ "handrail.side": "left", "handrail.wallOffset": 0.958 })).toContain(
    "parameters.handrail.wallOffset must be less than the width without the handrail of 0.958 m",
  );
  expect(await refused({ "handrail.height": 0.049 })).toContain(
    "parameters.handrail.height must be at least 0.05 m to clear the steps",
  );
  // The stringers reach 0.053762 m above the front edges of the steps.
  const stringers = { construction: "stringer", "handrail.wallOffset": 0.02 };
  expect(await refused({ ...stringers, "handrail.height": 0.1 })).toContain(
    "parameters.handrail.height must be at least 0.104 m to clear the stringers",
  );
  expect(await refused({ ...stringers, "handrail.height": 0.104 })).toBeNull();
});

test("the floor plan draws the stair up to the cut plane solid, beyond it dashed, with break line, arrow and dot (#609)", async () => {
  const backend = await withStair();

  const scene = async () => (await data(backend.openProject(FOLDER))).scenes[0];
  const { stairs, outlines, lines, cutPolygons, meshes } = await scene();
  expect(stairs).toMatchObject([{ entityId: "stair-001", walkingLine: [[1, 2], [5.2, 2]] }]);
  // One run, 1 m wide around its Walking Line.
  expect(outlines).toMatchObject([
    { entityId: "stair-001", kind: "cut", points: [[1, 1.5], [5.2, 1.5], [5.2, 2.5], [1, 2.5]] },
  ]);
  const [breakLine, ...others] = lines.filter(({ kind }) => kind === "contour");
  expect(others).toEqual([]);
  // Of 2.8 m the cut plane reaches 1.1 m: 6.29 of 16 risers, so 5.29 of the 15 treads of 0.28 m.
  const middle = (breakLine.points[2][0] + breakLine.points[3][0]) / 2;
  expect(middle).toBeCloseTo(1 + 0.28 * (1.1 / 0.175 - 1), 6);
  const dashed = lines.filter(({ lineType }) => lineType === "builtin:hidden");
  expect(Math.min(...dashed.flatMap(({ points }) => points.map(([x]) => x)))).toBeCloseTo(
    middle - 0.1,
    6,
  );
  expect(cutPolygons).toMatchObject([{ entityId: "stair-001", hatchPatternId: "builtin:solid" }]);
  expect(meshes.map(({ entityId }) => entityId)).toEqual(["stair-001"]);

  // The numbers of the 15 treads: 9 with one digit, 6 with two.
  const without = lines.length;
  await accepted(
    backend.changeObjectParameters(["stair-001"], [{ key: "plan.numbers", value: true }]),
  );
  expect((await scene()).lines).toHaveLength(without + 21);
});

test("„Lauflinie bearbeiten“ changes only the line, each operation one Undo Step (#610)", async () => {
  const backend = await withStair();
  const edit = (operation: WalkingLineOperation) =>
    backend.editWalkingLine({ stairId: "stair-001", operation });
  const line = (result: ChangeResult) => result.state.scenes[0].stairs?.[0].walkingLine;

  const inserted = await accepted(edit({ kind: "insertPoint", segment: 0, point: [3.5, 2] }));
  expect(line(inserted)).toEqual([[1, 2], [3.5, 2], [5.2, 2]]);
  expect(inserted.state.undo).toBe("Knick einfügen");
  const moved = await accepted(edit({ kind: "movePoint", index: 2, to: [3.5, 5] }));
  expect(line(moved)).toEqual([[1, 2], [3.5, 2], [3.5, 5]]);
  expect(moved.state.undo).toBe("Punkt der Lauflinie verschieben");
  const deleted = await accepted(edit({ kind: "deletePoint", index: 1 }));
  expect(line(deleted)).toEqual([[1, 2], [3.5, 5]]);
  expect(deleted.state.undo).toBe("Knick löschen");

  expect(await edit({ kind: "deletePoint", index: 0 })).toMatchObject({
    status: "error",
    error: { message: expect.stringContaining("at least 2 points must stay") },
  });
  const blocked = await data(edit({ kind: "movePoint", index: 1, to: [1, 2] }));
  expect(blocked.status).toBe("blocked");
  expect(blocked.message).toMatch(/^Der Punkt der Lauflinie wurde nicht verschoben: /);
  expect(line(blocked)).toEqual([[1, 2], [3.5, 5]]);
});
