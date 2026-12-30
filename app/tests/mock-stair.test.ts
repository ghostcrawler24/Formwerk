import { expect, test } from "vitest";

import type {
  ChangeResult,
  ErrorMessage,
  NewStair,
  Result,
  WalkingLineOperation,
} from "../src/backend/BackendClient";
import { MockBackendClient } from "../src/backend/MockBackendClient";
import { geometriesOf, heightsOf } from "./meshSupport";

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

test("the list has the quantities of a stair, the volume approximated (#613)", async () => {
  const backend = await withStair();
  const listed = async () =>
    (await data(backend.componentList())).find(({ id }) => id === "stair-001")?.quantities;
  // Like the core (project-kernel/tests/stair_module.rs), for the same stair.
  expect(await listed()).toMatchObject({
    count: 1,
    riserCount: 16,
    runLength: 4.2,
    treadArea: 4.2,
    landingArea: 0,
    height: 2.8,
  });
  // The core: 1.444931 m³.
  expect((await listed())?.volume).toBeCloseTo(1.44, 0);

  // Stringers 5 cm thick on both sides leave 90 cm of each tread.
  await accepted(backend.changeObjectParameters(["stair-001"], [{ key: "construction", value: "stringer" }]));
  expect((await listed())?.treadArea).toBeCloseTo(3.78, 6);
  // The core: 0.365056 m³.
  expect((await listed())?.volume).toBeCloseTo(0.37, 1);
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
      quantities: expect.objectContaining({ riserCount: 16 }),
    },
  ]);
  const hits = (field: string, value: string | number) =>
    data(backend.selectByCriteria([{ field, operator: "is", value }], null, null));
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

test("a stair only names its mesh, and the mesh store has the geometry with its edges (#620, #623)", async () => {
  const backend = await withStair();
  const mesh = async () => (await data(backend.projectState())).allStoreysScene.meshes[0];
  const before = await mesh();

  expect(before.entityId).toBe("stair-001");
  expect(before).not.toHaveProperty("positions");
  const [geometry] = await geometriesOf(backend, [before]);
  expect(geometry.edges.length).toBeGreaterThan(0);
  // The upper Storey is the last of the 16 risers, so the top tread lies one below it.
  expect(Math.max(...heightsOf(geometry))).toBeCloseTo(15 * 0.175, 6);

  await accepted(backend.changeAiAccess(["stair-001"], "locked"));
  expect((await mesh()).meshKey).toBe(before.meshKey);
  await accepted(backend.changeObjectParameters(["stair-001"], [{ key: "width", value: 1.3 }]));
  expect((await mesh()).meshKey).not.toBe(before.meshKey);
});

test("the Plan Key of a stair follows its Walking Line and the Storeys, and nothing the plan does not show (#624)", async () => {
  const backend = await withStair();
  const planKey = async () => {
    const [scene] = (await data(backend.projectState())).scenes;
    return scene.planKeys?.find(({ entityId }) => entityId === "stair-001")?.planKey;
  };
  const before = await planKey();
  expect(before).toMatch(/^[0-9a-f]{32}$/);

  await accepted(backend.changeAiAccess(["stair-001"], "locked"));
  expect(await planKey()).toBe(before);
  await accepted(backend.changeAiAccess(["stair-001"], "free"));

  const to: [number, number] = [5.5, 2];
  await accepted(
    backend.editWalkingLine({ stairId: "stair-001", operation: { kind: "movePoint", index: 1, to } }),
  );
  const longer = await planKey();
  expect(longer).not.toBe(before);

  await accepted(
    backend.changeStoreys([
      { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
      { id: "storey-001", name: "Obergeschoss", elevation: 3, height: 2.8 },
    ]),
  );
  expect(await planKey()).not.toBe(longer);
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

test("winders are drawn step by step, with break line, Walking Line and handrail round the turn (#611)", async () => {
  const backend = await withStair();
  await accepted(
    backend.createStair({
      ...STAIR,
      walkingLine: [
        [0, 6],
        [2.5, 6],
        [2.5, 8.5],
      ],
      parameters: [
        { key: "form", value: "winder" },
        { key: "handrail.enabled", value: true },
        { key: "plan.numbers", value: true },
      ],
    }),
  );
  const scene = (await data(backend.openProject(FOLDER))).scenes[0];
  const own = <T extends { entityId: string }>(all: readonly T[]) =>
    all.filter(({ entityId }) => entityId === "stair-002");

  // A click hits every one of the 15 steps.
  expect(own(scene.outlines)).toHaveLength(15);
  const lines = own(scene.lines);
  // The cut plane at 1.1 m lies on the sixth step: 2 sides, 2 rails and 6 risers before it.
  const views = lines.filter(({ kind }) => kind === "view");
  expect(views).toHaveLength(2 + 2 + 6);
  const [breakLine] = lines.filter(({ kind }) => kind === "contour");
  // 6 corners, and one at the Walking Line and at either rail.
  expect(breakLine.points).toHaveLength(9);
  expect(breakLine.points[0]).toEqual(views[0].points.at(-1));
  expect(breakLine.points.at(-1)).toEqual(views[1].points.at(-1));
  for (const line of views.slice(2, 4)) {
    expect(breakLine.points).toContainEqual(line.points.at(-1));
  }
  // Beyond it the right side goes round the outer corner.
  const hidden = lines.filter(({ lineType }) => lineType === "builtin:hidden");
  expect(hidden[0].points.slice(1)).toEqual([
    [3, 5.5],
    [3, 8.5],
  ]);

  expect(await valueOf(backend, "stair-002", "going")).toBe(0.333333333);
  const blocked = await data(
    backend.changeObjectParameters(["stair-002"], [{ key: "landing.thickness", value: 0.3 }]),
  ).catch((error: Error) => error.message);
  expect(JSON.stringify(blocked)).toContain("landing.thickness");
});

test("winders without room are refused with what they need (#611)", async () => {
  const backend = await withStair();
  const line: [number, number][] = [
    [0, 6],
    [0.7, 6],
    [0.7, 10],
  ];

  const result = await data(
    backend.createStair({
      ...STAIR,
      walkingLine: line,
      parameters: [{ key: "form", value: "winder" }],
    }),
  );

  expect(result.status).toBe("blocked");
  expect(result.message).toContain(
    "stair stair-002 placement.walkingLine must be at least 0.735 m long after point 1 for the winders at its turns",
  );
});

/** The outcome of a new spiral stair with `parameters`: its message, `null` if accepted. */
async function spiralWith(
  backend: MockBackendClient,
  parameters: Record<string, string | number | boolean>,
): Promise<string | null> {
  const settings = Object.entries({ form: "spiral", ...parameters });
  const { message, status } = await data(
    backend.createStair({
      ...STAIR,
      // The Antritt and the centre.
      walkingLine: [
        [3, 6],
        [3, 6.7],
      ],
      parameters: settings.map(([key, value]) => ({ key, value })),
    }),
  );
  return status === "accepted" ? null : (message ?? "");
}

test("a spiral stair is drawn round its column, and mirroring turns it the other way (#611)", async () => {
  const backend = await withStair();
  expect(await spiralWith(backend, {})).toBeNull();
  const scene = (await data(backend.openProject(FOLDER))).scenes[0];

  const own = scene.outlines.filter(({ entityId }) => entityId === "stair-002");
  // 15 steps and the column.
  expect(own).toHaveLength(16);
  const ring = own[15].points;
  const drawn = scene.lines.filter(({ points }) => points.length === ring.length + 1);
  expect(drawn.map(({ points }) => points)).toContainEqual([...ring, ring[0]]);
  const mesh = scene.meshes.find(({ entityId }) => entityId === "stair-002")!;
  const [geometry] = await geometriesOf(backend, [mesh]);
  expect(geometry.groups.map(({ name }) => name)).toContain("column");

  await accepted(
    backend.transformObjects({
      entityIds: ["stair-002"],
      transformation: {
        kind: "mirror",
        axis: [
          [0, 0],
          [0, 1],
        ],
      },
      copies: 0,
    }),
  );
  expect(await valueOf(backend, "stair-002", "spiral.turn")).toBe("right");
});

test("mirroring a spiral stair that does not say how it turns writes the other way (#611)", async () => {
  const first = await withStair();
  expect(await spiralWith(first, {})).toBeNull();
  const values = Object.fromEntries(
    (await data(first.objectParameters(["stair-002"])))
      .filter(({ key }) => key !== "spiral.turn")
      .map(({ key, value }) => [key, value]),
  );
  // The mock lays the stair out itself; an answer only names the meshes (#623).
  const answered = await data(first.openProject(FOLDER));
  const project = {
    ...answered,
    scenes: answered.scenes.map((scene) => ({ ...scene, meshes: [] })),
    allStoreysScene: { ...answered.allStoreysScene, meshes: [] },
  };
  const stair = {
    id: "stair-002",
    walkingLine: [
      [3, 6],
      [3, 6.7],
    ],
    values,
  } as const;
  const backend = new MockBackendClient({ folders: { [FOLDER]: { project, stairs: [stair] } } });
  await data(backend.openProject(FOLDER));

  await accepted(
    backend.transformObjects({
      entityIds: ["stair-002"],
      transformation: {
        kind: "mirror",
        axis: [
          [0, 0],
          [0, 1],
        ],
      },
      copies: 0,
    }),
  );

  expect(await valueOf(backend, "stair-002", "spiral.turn")).toBe("right");
});

test("a spiral stair keeps clear of its column and of its own next turn (#611)", async () => {
  const backend = await withStair();

  const rail = { "handrail.enabled": true };
  expect(await spiralWith(backend, { ...rail, "handrail.wallOffset": 0 })).toContain(
    "parameters.handrail.wallOffset must be at least 0.01 m to clear the column",
  );
  expect(
    await spiralWith(backend, { ...rail, "handrail.wallOffset": 0, "handrail.side": "right" }),
  ).toBeNull();
  // A riser of 0.175 m every 80 degrees: 0.788 m a turn.
  expect(await spiralWith(backend, { "spiral.angle": 1200 })).toBeNull();
  expect(await spiralWith(backend, { ...rail, "spiral.angle": 1200 })).toContain(
    "parameters.spiral.angle leaves 0.788 m of height for a full turn, but the stair itself takes up 1.473 m",
  );
  expect(await spiralWith(backend, { ...rail, "spiral.angle": 540 })).toBeNull();
});

test("a stair with a turn is no spiral stair until the turn is gone (#611)", async () => {
  const backend = await withStair();
  const edit = (operation: WalkingLineOperation) =>
    backend.editWalkingLine({ stairId: "stair-001", operation });
  await accepted(edit({ kind: "insertPoint", segment: 0, point: [3.5, 4] }));

  const form = [{ key: "form", value: "spiral" }];
  const blocked = await data(backend.changeObjectParameters(["stair-001"], form));
  expect(blocked.status).toBe("blocked");
  expect(blocked.message).toContain(
    "must have exactly two points, the Antritt and the centre, but has 3: remove its turns first",
  );

  await accepted(edit({ kind: "deletePoint", index: 1 }));
  await accepted(backend.changeObjectParameters(["stair-001"], form));
});
