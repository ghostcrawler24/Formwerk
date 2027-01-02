import { expect, test } from "vitest";

import type {
  ChangeResult,
  ErrorMessage,
  ParameterSetting,
  ProjectState,
  Result,
} from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { MOCK_ATTRIBUTES } from "../src/backend/mock/Attributes";
import { showView } from "./displaySupport";

/*
 * Die View Overrides (#591) at Seam C: they draw one component differently in one View and in no
 * other, after the Override-Regeln, and never change the component. The mock answers like the
 * core (Seam B, `view_overrides.rs`), whose words the refusals have.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const GROUND = "view-001";
const UPPER = "view-002";

const color = (value: string | null): ParameterSetting => ({ key: "color", value });

async function ok<T>(answer: Promise<Result<T, ErrorMessage>>): Promise<T> {
  const result = await answer;
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

async function accepted(answer: Promise<Result<ChangeResult, ErrorMessage>>): Promise<ChangeResult> {
  const result = await ok(answer);
  if (result.status !== "accepted") {
    throw new Error(JSON.stringify(result.message));
  }
  return result;
}

/**
 * Musterhaus open and committed: wall-001 with window-001 and wall-002 on the ground floor,
 * wall-003 on the upper one; a rule that draws wall-001 grey.
 */
async function musterhaus(): Promise<MockBackendClient> {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
    { id: "storey-001", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  project.views = [
    { id: GROUND, viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
    { id: UPPER, viewType: "floorPlan", name: "Obergeschoss", storeyId: "storey-001" },
  ];
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
    mockStoreyScene("storey-001", [
      { entityId: "wall-003", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  const backend = new MockBackendClient({
    folders: { [FOLDER]: { project } },
    attributes: {
      penSet: ["Standard", "Graustufen", "Entwurf"].map((name, index) => ({
        ...MOCK_ATTRIBUTES.penSet[0],
        id: `pen-set-00${index + 1}`,
        values: { ...MOCK_ATTRIBUTES.penSet[0].values, name },
      })),
      criteriaSet: [
        {
          id: "criteria-001",
          values: {
            name: "Eine Wand",
            criteria: [
              [
                { key: "field", value: "id" },
                { key: "operator", value: "is" },
                { key: "value", value: "wall-001" },
              ],
            ],
          },
        },
      ],
      overrideRule: [
        {
          id: "override-rule-001",
          values: {
            name: "Grau",
            criteriaSetRef: "criteria-001",
            color: "#999999",
            fill: "#eeeeee",
            visibility: "visible",
          },
        },
      ],
    },
  });
  await ok(backend.openProject(FOLDER));
  await accepted(
    backend.createWindow({
      hostRef: "wall-001",
      distance: 1.5,
      anchor: "center",
      exteriorSide: "left",
      parameters: [{ key: "width", value: 1 }],
    }),
  );
  await ok(backend.modelCommit("Start", ""));
  return backend;
}

const walls = (state: ProjectState) =>
  state.scenes.flatMap((scene) => scene.walls.map(({ entityId }) => entityId));
const openings = (state: ProjectState) =>
  state.scenes.flatMap((scene) => (scene.openings ?? []).map(({ entityId }) => entityId));

test("the fields are those of an Override-Regel that draw, each optional", async () => {
  const backend = await musterhaus();

  const fields = await ok(backend.viewOverrideParameters());

  expect(fields.map(({ key, label, optional }) => [key, label, optional])).toEqual([
    ["visibility", "Sichtbarkeit", true],
    ["pen", "Stift", true],
    ["color", "Farbe", true],
    ["fill", "Füllung", true],
    ["lineTypeRef", "Linientyp", true],
  ]);
  expect(fields[4].options.length).toBeGreaterThan(1);
});

test("a colour draws in its View only; setting, changing and removing are an Undo Step each", async () => {
  const backend = await musterhaus();

  const set = await accepted(backend.setViewOverride(GROUND, ["wall-001"], [color("#ff0000")]));
  expect(set.state.undo).toBe("Darstellung in View ändern");
  expect(set.state.viewOverrides).toEqual([
    { id: "override-001", viewId: GROUND, entityId: "wall-001", values: [color("#ff0000")] },
  ]);
  expect(set.entries).toEqual([
    {
      entityId: "override-001",
      operation: "created",
      recordPath: "views/view-001/overrides/override-001.json",
    },
  ]);
  expect(set.state.scenes[0].appearances).toEqual([{ entityId: "wall-001", color: "#ff0000" }]);
  expect(set.state.scenes[1].appearances).toBeUndefined();

  // Another field stays; the pen comes before the colour, as in the list of the fields.
  const changed = await accepted(
    backend.setViewOverride(GROUND, ["wall-001"], [
      { key: "fill", value: "#ffeeee" },
      { key: "pen", value: 2 },
    ]),
  );
  expect(changed.state.viewOverrides?.[0].values).toEqual([
    { key: "pen", value: 2 },
    color("#ff0000"),
    { key: "fill", value: "#ffeeee" },
  ]);
  expect(
    changed.state.scenes[0].lines
      .filter(({ entityId }) => entityId === "wall-001")
      .every(({ pen }) => pen === 2),
  ).toBe(true);

  const again = await accepted(backend.setViewOverride(GROUND, ["wall-001"], [color("#ff0000")]));
  expect(again.state.undoSteps).toHaveLength(changed.state.undoSteps.length);

  const reset = await accepted(backend.resetViewOverrides(GROUND, ["wall-001"]));
  expect(reset.state.undo).toBe("Darstellung in View zurücksetzen");
  expect(reset.state.viewOverrides ?? []).toEqual([]);
  expect(reset.state.scenes[0].appearances).toBeUndefined();

  const undone = await accepted(backend.undo());
  expect(undone.state.viewOverrides).toEqual(changed.state.viewOverrides);
  await accepted(backend.undo());
  expect((await accepted(backend.undo())).state.viewOverrides ?? []).toEqual([]);
  // The ID does not come back.
  const next = await accepted(backend.setViewOverride(UPPER, ["wall-003"], [color("#00ff00")]));
  expect(next.state.viewOverrides?.map(({ id }) => id)).toEqual(["override-002"]);
  expect(next.state.scenes.map(({ appearances }) => appearances)).toEqual([
    undefined,
    [{ entityId: "wall-003", color: "#00ff00" }],
  ]);
});

test("several components at once are one Undo Step; one without a field left is removed", async () => {
  const backend = await musterhaus();

  const set = await accepted(
    backend.setViewOverride(GROUND, ["wall-002", "wall-001", "wall-002"], [color("#ff0000")]),
  );
  expect(set.state.viewOverrides?.map(({ id, entityId }) => [id, entityId])).toEqual([
    ["override-001", "wall-002"],
    ["override-002", "wall-001"],
  ]);

  const emptied = await accepted(backend.setViewOverride(GROUND, ["wall-002"], [color(null)]));
  expect(emptied.state.viewOverrides?.map(({ entityId }) => entityId)).toEqual(["wall-001"]);
  // By the ID of the override itself, as for one whose component is missing.
  const reset = await accepted(backend.resetViewOverrides(GROUND, ["override-002"]));
  expect(reset.state.viewOverrides ?? []).toEqual([]);
});

test("a geometry field, an unknown View or component and another Storey are refused and write nothing", async () => {
  const backend = await musterhaus();
  const before = await ok(backend.projectState());
  const refused = async (answer: Promise<Result<ChangeResult, ErrorMessage>>) => {
    const result = await answer;
    return result.status === "error" ? result.error.message : result.data;
  };
  const red = [color("#ff0000")];

  expect(
    await refused(backend.setViewOverride(GROUND, ["wall-001"], [{ key: "offset", value: 0.1 }])),
  ).toBe(
    "invalid change: offset is no field of a View Override, which changes only how a component " +
      "is drawn, never its geometry",
  );
  expect(await refused(backend.setViewOverride(GROUND, ["wall-001"], [{ key: "color", value: 3 }]))).toBe(
    "invalid change: color takes a text",
  );
  expect(await refused(backend.setViewOverride("view-009", ["wall-001"], red))).toBe(
    "invalid change: view-009 is no View",
  );
  expect(await refused(backend.setViewOverride(GROUND, [], red))).toBe(
    "invalid change: a View Override needs at least one component",
  );
  expect(await refused(backend.setViewOverride(GROUND, ["wall-009"], red))).toBe(
    "invalid change: wall-009 is no 3D Object of the project",
  );
  expect(await refused(backend.setViewOverride(GROUND, ["wall-001", "wall-003"], red))).toBe(
    "invalid change: wall-003 is not on Storey storey-ground, which View view-001 shows",
  );
  expect(await refused(backend.resetViewOverrides(GROUND, []))).toBe(
    "invalid change: nothing to reset: no ID given",
  );
  expect(await refused(backend.resetViewOverrides(GROUND, ["wall-009"]))).toBe(
    "invalid change: wall-009 is neither a component nor a View Override of View view-001",
  );
  expect(
    await refused(backend.setViewOverride(GROUND, ["wall-001"], [color("rot")])),
  ).toMatchObject({
    status: "blocked",
    message:
      "Die Darstellung wurde nicht geändert: View Override override-001 color must be #rrggbb.",
  });

  expect(await ok(backend.projectState())).toEqual(before);
});

test("it goes before an Override-Regel field by field, and hides in the plan only, a wall with its window", async () => {
  const backend = await musterhaus();
  await ok(backend.changeSavedView(GROUND, [
      { setting: "overrideRules", ids: ["override-rule-001"] },
    ]));

  const drawn = await accepted(backend.setViewOverride(GROUND, ["wall-001"], [color("#ff0000")]));
  expect(drawn.state.scenes[0].appearances).toEqual([
    { entityId: "wall-001", color: "#ff0000", fill: "#eeeeee" },
  ]);

  const hidden = await accepted(
    backend.setViewOverride(GROUND, ["wall-001"], [{ key: "visibility", value: "hidden" }]),
  );
  expect(walls(hidden.state)).toEqual(["wall-002", "wall-003"]);
  expect(openings(hidden.state)).toEqual([]);
  const inModel = hidden.state.allStoreysScene.meshes.map(({ entityId }) => entityId);
  expect(inModel).toContain("wall-001");
  expect(
    await ok(
      backend.selectByCriteria(
        [{ field: "type", operator: "is", value: "wall" }],
        "storey-ground",
        null,
      ),
    ),
  ).toEqual(["wall-002"]);

  // Its own override brings the window back.
  const window = await accepted(
    backend.setViewOverride(GROUND, ["window-001"], [{ key: "visibility", value: "visible" }]),
  );
  expect(openings(window.state)).toEqual(["window-001"]);
});

test("the overrides go with their component in the same Undo Step", async () => {
  const backend = await musterhaus();
  await accepted(backend.setViewOverride(GROUND, ["wall-001", "window-001"], [color("#ff0000")]));
  await accepted(backend.setViewOverride(GROUND, ["wall-002"], [color("#00ff00")]));

  const deleted = await accepted(backend.deleteObjects(["wall-001"]));
  expect(deleted.state.viewOverrides?.map(({ entityId }) => entityId)).toEqual(["wall-002"]);
  const undone = await accepted(backend.undo());
  expect(undone.state.viewOverrides).toHaveLength(3);
  expect(walls(undone.state)).toContain("wall-001");
});

test("one of a component on another Storey rests with a warning and goes with its View", async () => {
  const backend = await musterhaus();
  await accepted(backend.setViewOverride(UPPER, ["wall-003"], [color("#ff0000")]));

  const moved = await accepted(backend.moveToStoreys(["wall-003"], ["storey-ground"], false));
  expect(moved.state.viewOverrides).toHaveLength(1);
  expect(moved.state.scenes.map(({ appearances }) => appearances)).toEqual([undefined, undefined]);
  expect(moved.state.diagnostics.map(({ severity, message }) => [severity, message])).toEqual([
    [
      "warning",
      "View Override override-001 changes nothing: wall-003 is on Storey storey-ground, but View " +
        "view-002 shows Storey storey-001",
    ],
  ]);

  const alone = await accepted(
    backend.changeStoreys([
      { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
    ]),
  );
  expect(alone.state.viewOverrides ?? []).toEqual([]);
  expect((await accepted(backend.undo())).state.viewOverrides).toHaveLength(1);
});

test("a Line Type an override uses cannot be deleted", async () => {
  const backend = await musterhaus();
  await accepted(
    backend.setViewOverride(GROUND, ["wall-001"], [{ key: "lineTypeRef", value: "line-type-002" }]),
  );

  const refused = await ok(
    backend.changeCadAttributes([{ action: "delete", id: "line-type-002" }]),
  );

  expect(refused.status).toBe("blocked");
  expect(refused.message).toContain(
    "View Override override-001 lineTypeRef references missing Line Type line-type-002",
  );
});

test("the Working Changes name the component and the field, and none the component itself", async () => {
  const backend = await musterhaus();
  await accepted(backend.setViewOverride(GROUND, ["wall-001"], [color("#ff0000")]));
  const { entries: created } = await ok(backend.workingChanges());
  expect(created).toMatchObject([
    { entityId: "override-001", entityKind: "viewOverride", name: "View Override wall-001", operation: "created" },
  ]);
  await ok(backend.modelCommit("Rot", ""));

  await accepted(backend.setViewOverride(GROUND, ["wall-001"], [color("#00ff00")]));

  const { entries } = await ok(backend.workingChanges());
  expect(entries).toMatchObject([
    {
      entityId: "override-001",
      operation: "updated",
      parameters: [
        {
          path: "parameters.color",
          label: "Farbe",
          before: { state: "set", value: "#ff0000" },
          after: { state: "set", value: "#00ff00" },
        },
      ],
    },
  ]);
  // The commit compared with is drawn by its own overrides.
  const compared = await ok(backend.compareScene("storey-ground", { kind: "lastCommit" }, null, null));
  expect(JSON.stringify(compared.changes)).toContain("override-001");
});

test("a merge takes an override with its Main ID, drops one whose component is gone and draws without any", async () => {
  const backend = await musterhaus();
  await ok(backend.createBranch("variante", null));
  await accepted(backend.setViewOverride(GROUND, ["wall-001"], [color("#ff0000")]));
  await accepted(backend.setViewOverride(GROUND, ["wall-002"], [color("#00ff00")]));
  await ok(backend.modelCommit("Farben", ""));
  await ok(backend.switchBranch("main", null));
  expect((await ok(backend.projectState())).viewOverrides ?? []).toEqual([]);
  await accepted(backend.deleteObjects(["wall-002"]));
  await ok(backend.modelCommit("Ohne wall-002", ""));

  await ok(backend.mergeStart("variante"));
  await ok(backend.mergeKeepAll());
  const merge = await ok(backend.mergeTakeAllWithoutConflict());
  // In the order of their Branch IDs, which are random.
  expect(merge.step2.map(({ name, kind }) => [name, kind]).sort()).toEqual([
    ["View Override wall-001", "created"],
    ["View Override wall-002", "created"],
  ]);
  expect(merge.result?.entries.map(({ name, operation }) => [name, operation])).toEqual([
    ["Wand", "deleted"],
    ["View Override wall-001", "created"],
  ]);
  const scenes = await ok(backend.mergeScene("storey-ground"));
  expect(scenes.result?.scene.appearances).toBeUndefined();

  const merged = await ok(backend.mergeFinish());
  expect(merged.viewOverrides).toEqual([
    { id: "override-001", viewId: GROUND, entityId: "wall-001", values: [color("#ff0000")] },
  ]);
  expect(merged.scenes[0].appearances).toEqual([{ entityId: "wall-001", color: "#ff0000" }]);
});

test("what shows through is drawn as the view above, without an override or a choice of the view below", async () => {
  const backend = await musterhaus();
  const view = {
    viewId: UPPER,
    name: "Oben",
    scale: 50,
    combinations: [{ kind: "penSet" as const, id: "pen-set-002" }],
  };
  await accepted(backend.createSavedView(view));
  const plain = await ok(backend.openSavedView("saved-view-001"));
  expect(plain.scenesBelow).toBeUndefined();
  expect(plain.viewScenes?.[0].sceneBelow?.penSetId).toBe("pen-set-002");
  const [ground] = plain.scenes;

  await accepted(backend.setViewOverride(GROUND, ["wall-001"], [color("#ff0000")]));
  const { state } = await accepted(
    backend.setViewOverride(GROUND, ["wall-002"], [{ key: "visibility", value: "hidden" }]),
  );
  expect(state.scenes[0].walls.map(({ entityId }) => entityId)).toEqual(["wall-001"]);
  expect(state.scenesBelow).toEqual([{ storeyId: "storey-001", scene: ground }]);
  const through = state.viewScenes?.[0].sceneBelow;
  expect(through?.walls.map(({ entityId }) => entityId)).toEqual(["wall-001", "wall-002"]);
  expect(through?.appearances).toBeUndefined();

  const { state: reset } = await accepted(
    backend.resetViewOverrides(GROUND, ["wall-001", "wall-002"]),
  );
  expect(reset.scenesBelow).toBeUndefined();
  const choose = (id: string, penSetId: string) =>
    ok(showView(backend, id, [{ setting: "combination", kind: "penSet", id: penSetId }]));
  const chosen = await choose(GROUND, "pen-set-003");
  expect(chosen.scenes[0].penSetId).toBe("pen-set-003");
  expect(chosen.scenesBelow).toEqual([{ storeyId: "storey-001", scene: ground }]);
  const both = await choose(UPPER, "pen-set-003");
  expect(both.scenesBelow).toBeUndefined();
});
