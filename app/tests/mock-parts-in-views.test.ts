import { expect, test } from "vitest";

import type {
  ChangeResult,
  ErrorMessage,
  ParameterSetting,
  ProjectState,
  Result,
} from "../src/backend/BackendClient";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";

/*
 * Was in einem Fenster sitzt (ADR 0022), folgt dessen Sichtbarkeit in jeder View (M24), im Mock wie
 * im Kern (`crates/application-orchestrator/tests/parts_in_views.rs`).
 */

const FOLDER = "C:/Projekte/Musterhaus";
const VIEW = "view-001";
const WITHOUT_NEW = "renovation-filter-003";
const CHAIN = ["freeform-001", "freeform-002", "part-001", "wall-001", "window-001"];

async function ok<T>(answer: Promise<Result<T, ErrorMessage>>): Promise<T> {
  const result = await answer;
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

async function accepted(answer: Promise<Result<ChangeResult, ErrorMessage>>): Promise<ProjectState> {
  const result = await ok(answer);
  expect(result.message).toBeNull();
  expect(result.status).toBe("accepted");
  return result.state;
}

/**
 * The existing wall-001 with the new window-001, in it its promoted frame part-001 and
 * freeform-001, and freeform-002 in that.
 */
async function chainBackend(): Promise<MockBackendClient> {
  const freeform = { objectType: "freeform", name: "Kasten" };
  const project = mockProject(FOLDER, "Musterhaus");
  project.views = [
    { id: VIEW, viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
  ];
  const backend = new MockBackendClient({
    folders: {
      [FOLDER]: {
        project,
        components: [
          { id: "freeform-001", hostId: "window-001", ...freeform },
          { id: "freeform-002", hostId: "freeform-001", ...freeform },
        ],
      },
    },
  });
  await ok(backend.openProject(FOLDER));
  await accepted(
    backend.createWall({
      baseStorey: "storey-ground",
      start: [0, 0],
      end: [6, 0],
      parameters: [
        { key: "height", value: 2.8 },
        { key: "thickness", value: 0.24 },
        { key: "renovationStatus", value: "existing" },
      ],
      connections: { start: [], end: [] },
    }),
  );
  await accepted(
    backend.createWindow({
      hostRef: "wall-001",
      distance: 1.5,
      anchor: "center",
      exteriorSide: "left",
      parameters: [{ key: "width", value: 1 }],
    }),
  );
  await accepted(backend.promotePart({ entityId: "window-001", part: "frame" }));
  return backend;
}

const visibility = (value: "visible" | "hidden"): ParameterSetting => ({ key: "visibility", value });

const inPlan = async (backend: MockBackendClient) =>
  (await ok(backend.selectByCriteria([], "storey-ground", null))).sort();
const in3d = async (backend: MockBackendClient) =>
  (await ok(backend.selectByCriteria([], null, null))).sort();

/** The floor plan with a rule that draws the components whose `field` is `value` with `look`. */
async function rule(
  backend: MockBackendClient,
  field: string,
  value: string,
  look: ParameterSetting,
): Promise<ProjectState> {
  const create = async (
    kind: "criteriaSet" | "overrideRule",
    settings: ParameterSetting[],
  ): Promise<string> => {
    await accepted(backend.changeCadAttributes([{ action: "create", kind, settings }], "Regel"));
    const lists = await ok(backend.cadAttributes());
    return lists.find((list) => list.kind === kind)!.entries.at(-1)!.id;
  };
  const set = await create("criteriaSet", [
    { key: "name", value },
    {
      key: "criteria",
      value: [
        [
          { key: "field", value: field },
          { key: "operator", value: "is" },
          { key: "value", value },
        ],
      ],
    },
  ]);
  const id = await create("overrideRule", [
    { key: "name", value },
    { key: "criteriaSetRef", value: set },
    look,
  ]);
  return ok(backend.changeSavedView(VIEW, [{ setting: "overrideRules", ids: [id] }]));
}

test("the filter of 3D hides a window with all that sits in it and brings it back", async () => {
  const backend = await chainBackend();
  expect(await in3d(backend)).toEqual(CHAIN);

  await ok(backend.chooseRenovationFilter(WITHOUT_NEW));
  expect(await in3d(backend)).toEqual(["wall-001"]);
  expect(await inPlan(backend)).toEqual(CHAIN);

  await ok(backend.chooseRenovationFilter("renovation-filter-001"));
  expect(await in3d(backend)).toEqual(CHAIN);
});

test("a View Override on the window hides all that sits in it, in the plan only", async () => {
  const backend = await chainBackend();

  await accepted(backend.setViewOverride(VIEW, ["window-001"], [visibility("hidden")]));
  expect(await inPlan(backend)).toEqual(["wall-001"]);
  expect(await in3d(backend)).toEqual(CHAIN);

  await accepted(backend.resetViewOverrides(VIEW, ["window-001"]));
  expect(await inPlan(backend)).toEqual(CHAIN);
});

test("a rule that shows a filtered window shows its part, which has no status of its own", async () => {
  const backend = await chainBackend();
  await ok(
    backend.changeSavedView(VIEW, [
      { setting: "combination", kind: "renovationFilter", id: WITHOUT_NEW },
    ]),
  );
  expect(await inPlan(backend)).toEqual(["wall-001"]);

  await rule(backend, "id", "window-001", visibility("visible"));

  expect(await inPlan(backend)).toEqual(["part-001", "wall-001", "window-001"]);
});

test("a rule that hits only a part leaves its window alone, one for the Block takes all", async () => {
  const backend = await chainBackend();
  const plain = (await ok(backend.projectState())).scenes[0]!;

  const coloured = await rule(backend, "part", "frame", { key: "color", value: "#cc0000" });
  expect(coloured.scenes[0]!.appearances).toEqual(plain.appearances);

  await rule(backend, "part", "frame", visibility("hidden"));
  expect(await inPlan(backend)).toEqual(CHAIN.filter((id) => id !== "part-001"));

  await rule(backend, "block", "wall-001", visibility("hidden"));
  expect(await inPlan(backend)).toEqual([]);
});

test("a hidden Layer hides the part of its window, a Freiform keeps its own", async () => {
  const backend = await chainBackend();
  await accepted(
    backend.changeCadAttributes(
      [
        {
          action: "create",
          kind: "layer",
          settings: [
            { key: "name", value: "Fenster" },
            { key: "visible", value: false },
          ],
        },
      ],
      "Layer",
    ),
  );
  const layers = (await ok(backend.cadAttributes())).find(({ kind }) => kind === "layer")!;
  await accepted(
    backend.changeObjectParameters(
      ["window-001"],
      [{ key: "layerRef", value: layers.entries.at(-1)!.id }],
    ),
  );

  expect(await in3d(backend)).toEqual(["freeform-001", "freeform-002", "wall-001"]);
});

test("a View Override goes with its component, at any depth, and with a part taken back", async () => {
  const targets = ({ viewOverrides }: ProjectState) =>
    (viewOverrides ?? []).map(({ entityId }) => entityId).sort();
  const backend = await chainBackend();
  const red = { key: "color", value: "#cc0000" };
  expect(targets(await accepted(backend.setViewOverride(VIEW, CHAIN, [red])))).toEqual(CHAIN);

  const back = await accepted(backend.demotePart("part-001"));
  expect(targets(back)).toEqual(CHAIN.filter((id) => id !== "part-001"));
  expect(targets(await accepted(backend.undo()))).toEqual(CHAIN);

  expect(targets(await accepted(backend.deleteObjects(["window-001"])))).toEqual(["wall-001"]);
  expect(targets(await accepted(backend.undo()))).toEqual(CHAIN);
});
