import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { CadAttributeEdit, ParameterSetting, ProjectState } from "../src/backend/BackendClient";
import { BackendGuard } from "../src/backend/BackendGuard";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import type { MockAttributeEntry } from "../src/backend/mock/Attributes";
import { viewportContent } from "../src/viewport";
import { projectSource } from "../src/workspace/SettingsSource";
import { openViewDisplay } from "./planSupport";
import { chooseFromMenu } from "./shellButtons";
import { showInModel, showView } from "./displaySupport";

/*
 * Die Override-Regeln (#590) at Seam C: the menu „Attribute“ edits them, each a Criteria Set with
 * a look, and the choice „Override-Regeln“ at the floor plan switches several on in an order, in
 * which the lower one wins. They change the drawing only: never a component, and 3D not at all.
 * The mock answers like the core (Seam B, `override_rules.rs`; the Golden File
 * `parity/override-regeln.json`).
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001 and wall-002 along x and the CAD Attributes `attributes`. */
function musterhausBackend(
  attributes: NonNullable<ConstructorParameters<typeof MockBackendClient>[0]>["attributes"] = {},
): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.views = [
    { id: "view-001", viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
  ];
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
    attributes,
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  return screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
}

const text = (key: string, value: string): ParameterSetting => ({ key, value });

/** The criteria of a set: the one that `field` is `value`. */
const criteria = (field: string, value: string): ParameterSetting[][] => [
  [text("field", field), text("operator", "is"), text("value", value)],
];

/** Sets for all walls (criteria-001) and for wall-001 (criteria-002), without rules. */
const SETS = [
  { id: "criteria-001", values: { name: "Wände", criteria: criteria("type", "wall") } },
  { id: "criteria-002", values: { name: "Eine Wand", criteria: criteria("id", "wall-001") } },
];

/** All walls grey (rule 001), wall-001 black and filled (rule 002). */
const RULES: readonly MockAttributeEntry[] = [
  {
    id: "override-rule-001",
    values: { name: "Alle grau", criteriaSetRef: "criteria-001", color: "#999999" },
  },
  {
    id: "override-rule-002",
    values: {
      name: "Eine schwarz",
      criteriaSetRef: "criteria-002",
      color: "#000000",
      fill: "#222222",
    },
  },
];

/** The new state after `edits`, which the core accepts. */
async function changed(
  backend: MockBackendClient,
  edits: CadAttributeEdit[],
): Promise<ProjectState> {
  const result = await backend.changeCadAttributes(edits);
  if (result.status !== "ok" || result.data.status !== "accepted") {
    throw new Error(JSON.stringify(result));
  }
  return result.data.state;
}

async function chosen(backend: MockBackendClient, ruleIds: string[]): Promise<ProjectState> {
  const result = await showView(backend, "view-001", [
    { setting: "overrideRules", ids: ruleIds },
  ]);
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

/** A backend with the project open, without the App, and {@link SETS} and {@link RULES}. */
async function withRules(): Promise<MockBackendClient> {
  const backend = musterhausBackend({ criteriaSet: SETS, overrideRule: RULES });
  await backend.openProject(FOLDER);
  return backend;
}

/** The colours of the lines of the component `entityId` in the plan, each once. */
function colours(plan: HTMLElement, entityId: string): string[] {
  const lines = viewportContent(plan)?.plan?.lines ?? [];
  return [...new Set(lines.filter((line) => line.entityId === entityId).map((line) => line.color))];
}

/** The choice „Override-Regeln“ at the floor plan, in „Darstellung“, opened. */
function openChoice(): HTMLElement {
  return within(openViewDisplay()).getByRole("group", { name: "Override-Regeln" });
}

/** The rules of the choice from top to bottom, those switched on with a tick. */
function listed(choice: HTMLElement): string[] {
  return within(choice)
    .getAllByRole<HTMLInputElement>("checkbox")
    .map((box) => `${box.checked ? "✓ " : ""}${box.closest("label")?.textContent ?? ""}`);
}

test("the editor makes a rule of a Criteria Set and a look, and the plan draws it once it is on", async () => {
  const backend = musterhausBackend({ criteriaSet: SETS });
  const plan = await openPlan(backend);
  const own = colours(plan, "wall-001");

  await chooseFromMenu("Attribute", "Override-Regeln");
  const dialog = await screen.findByRole("dialog", { name: "Override-Regeln" });
  fireEvent.click(await within(dialog).findByRole("button", { name: "Neu" }));
  expect(within(dialog).getByRole("textbox", { name: "Name" })).toHaveValue("Neue Override-Regel");
  expect(within(dialog).getByRole("combobox", { name: "Kriterien-Set" })).toHaveDisplayValue(
    "Wände",
  );
  for (const field of ["Sichtbarkeit", "Stift", "Linientyp"]) {
    expect(within(dialog).getByRole("combobox", { name: field })).toHaveValue("");
  }
  for (const field of ["Farbe", "Füllung"]) {
    expect(
      within(dialog).getByRole("checkbox", { name: `${field} festlegen` }),
    ).not.toBeChecked();
  }

  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "Eine Wand rot" },
  });
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Kriterien-Set" }), {
    target: { value: "criteria-002" },
  });
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Farbe festlegen" }));
  fireEvent.change(within(dialog).getByLabelText("Farbe", { selector: "input[type=color]" }), {
    target: { value: "#ff0000" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Override-Regeln" })).toBeNull());
  // A rule draws only once it is on.
  expect(colours(plan, "wall-001")).toEqual(own);

  const choice = openChoice();
  expect(choice.closest(".popup")).not.toBeNull();
  expect(listed(choice)).toEqual(["Eine Wand rot"]);
  fireEvent.click(within(choice).getByRole("checkbox", { name: "Eine Wand rot" }));
  await waitFor(() => expect(colours(plan, "wall-001")).toEqual(["#ff0000"]));
  expect(colours(plan, "wall-002")).toEqual(own);
});

test("the choice orders the rules that are on, and the lower one wins", async () => {
  const backend = musterhausBackend({ criteriaSet: SETS, overrideRule: RULES });
  const plan = await openPlan(backend);
  const choose = vi.spyOn(backend, "changeSavedView");
  const choice = openChoice();
  expect(listed(choice)).toEqual(["Alle grau", "Eine schwarz"]);

  fireEvent.click(within(choice).getByRole("checkbox", { name: "Alle grau" }));
  fireEvent.click(within(choice).getByRole("checkbox", { name: "Eine schwarz" }));
  expect(choose).toHaveBeenLastCalledWith("view-001", [
    { setting: "overrideRules", ids: ["override-rule-001", "override-rule-002"] },
  ]);
  await waitFor(() => expect(colours(plan, "wall-001")).toEqual(["#000000"]));
  expect(colours(plan, "wall-002")).toEqual(["#999999"]);
  expect(listed(choice)).toEqual(["✓ Alle grau", "✓ Eine schwarz"]);

  expect(within(choice).getByRole("button", { name: "Alle grau nach oben" })).toBeDisabled();
  expect(within(choice).getByRole("button", { name: "Eine schwarz nach unten" })).toBeDisabled();
  fireEvent.click(within(choice).getByRole("button", { name: "Alle grau nach unten" }));
  expect(choose).toHaveBeenLastCalledWith("view-001", [
    { setting: "overrideRules", ids: ["override-rule-002", "override-rule-001"] },
  ]);
  await waitFor(() => expect(colours(plan, "wall-001")).toEqual(["#999999"]));
  expect(listed(choice)).toEqual(["✓ Eine schwarz", "✓ Alle grau"]);

  // One that is off has no place in the order.
  fireEvent.click(within(choice).getByRole("checkbox", { name: "Eine schwarz" }));
  await waitFor(() => expect(listed(choice)).toEqual(["✓ Alle grau", "Eine schwarz"]));
  expect(within(choice).queryByRole("button", { name: "Eine schwarz nach oben" })).toBeNull();

  fireEvent.keyDown(choice, { key: "Escape" });
  expect(choice).not.toBeInTheDocument();
});

test("without rules the choice says where to make one", async () => {
  await openPlan(musterhausBackend());

  expect(openChoice()).toHaveTextContent("Attribute");
  expect(screen.queryByRole("checkbox", { name: /Regel/ })).toBeNull();
});

test("two rules on the same wall: the later one wins field by field, no component changes", async () => {
  const backend = await withRules();
  await backend.modelCommit("Regeln", "");

  const last = await chosen(backend, ["override-rule-001", "override-rule-002"]);
  expect(last.views?.[0].shown?.overrideRules).toEqual(["override-rule-001", "override-rule-002"]);
  expect(last.scenes[0].appearances).toEqual([
    { entityId: "wall-001", color: "#000000", fill: "#222222" },
    { entityId: "wall-002", color: "#999999" },
  ]);

  // The fill stays: the grey rule says nothing of it. A second mention is passed over.
  const first = await chosen(backend, [
    "override-rule-002",
    "override-rule-001",
    "override-rule-002",
  ]);
  expect(first.views?.[0].shown?.overrideRules).toEqual(["override-rule-002", "override-rule-001"]);
  expect(first.scenes[0].appearances).toEqual([
    { entityId: "wall-001", color: "#999999", fill: "#222222" },
    { entityId: "wall-002", color: "#999999" },
  ]);

  const changes = await backend.workingChanges();
  expect(changes.status === "ok" && changes.data.entries).toEqual([]);
  // An ID that is no rule is refused, and the rules stay.
  expect(
    await backend.changeSavedView("view-001", [
      { setting: "overrideRules", ids: ["override-rule-099"] },
    ]),
  ).toEqual({
    status: "error",
    error: { message: "invalid change: override-rule-099 is no Override Rule" },
  });
  const none = await chosen(backend, []);
  expect(none.scenes[0].appearances).toBeUndefined();
  expect(none.views?.[0].shown).toBeUndefined();
});

test("a pen of a rule brings its colour; a changed Criteria Set works at once", async () => {
  const backend = await withRules();
  await changed(backend, [
    {
      action: "change",
      id: "override-rule-002",
      settings: [
        { key: "color", value: null },
        { key: "pen", value: 2 },
        text("lineTypeRef", "line-type-002"),
      ],
    },
  ]);
  const drawn = await chosen(backend, ["override-rule-001", "override-rule-002"]);
  const [scene] = drawn.scenes;
  expect(scene.appearances).toEqual([
    { entityId: "wall-001", fill: "#222222" },
    { entityId: "wall-002", color: "#999999" },
  ]);
  const lines = scene.lines.filter(({ entityId }) => entityId === "wall-001");
  expect(lines.length).toBeGreaterThan(0);
  expect(lines.every(({ pen, lineType }) => pen === 2 && lineType === "line-type-002")).toBe(true);

  const after = await changed(backend, [
    {
      action: "change",
      id: "criteria-002",
      settings: [{ key: "criteria", value: criteria("id", "wall-002") }],
    },
  ]);
  expect(after.scenes[0].appearances).toEqual([
    { entityId: "wall-001", color: "#999999" },
    { entityId: "wall-002", fill: "#222222" },
  ]);
});

test("a rule hides in the plan only, and shows what the Umbau-Filter hides", async () => {
  const backend = await withRules();
  await changed(backend, [
    { action: "change", id: "override-rule-002", settings: [text("visibility", "hidden")] },
  ]);
  const walls = (state: ProjectState) => state.scenes[0].walls.map(({ entityId }) => entityId);
  const inModel = (state: ProjectState) => [
    ...new Set(state.allStoreysScene.meshes.map(({ entityId }) => entityId)),
  ];

  const hidden = await chosen(backend, ["override-rule-002"]);
  expect(walls(hidden)).toEqual(["wall-002"]);
  expect(inModel(hidden)).toEqual(["wall-001", "wall-002"]);
  const walled = [{ field: "type", operator: "is", value: "wall" }];
  expect(await backend.selectByCriteria(walled, "storey-ground", null)).toEqual({
    status: "ok",
    data: ["wall-002"],
  });
  // In 3D it is seen, so a search there finds it.
  expect(await backend.selectByCriteria(walled, null, null)).toEqual({
    status: "ok",
    data: ["wall-001", "wall-002"],
  });

  // wall-001 is demolished, and the filter „Neu und Bestand“ hides it; the rule brings it back.
  await backend.changeObjectParameters(["wall-001"], [text("renovationStatus", "demolish")]);
  await changed(backend, [
    { action: "change", id: "override-rule-002", settings: [text("visibility", "visible")] },
  ]);
  const filters = hidden.renovationFilters ?? [];
  const keepsNew = filters.find(({ name }) => name === "Neu und Bestand")?.id ?? "";
  await backend.changeSavedView("view-001", [
    { setting: "combination", kind: "renovationFilter", id: keepsNew },
  ]);
  const filtered = await showInModel(backend, keepsNew);
  const state = filtered.status === "ok" ? filtered.data : hidden;
  expect(walls(state)).toEqual(["wall-001", "wall-002"]);
  expect(inModel(state)).toEqual(["wall-002"]);
  expect(walls(await chosen(backend, []))).toEqual(["wall-002"]);
});

test("a missing Criteria Set is a warning and hits nothing; a used Line Type stays", async () => {
  const backend = await withRules();
  await chosen(backend, ["override-rule-002"]);

  const state = await changed(backend, [{ action: "delete", id: "criteria-002" }]);
  expect(state.scenes[0].appearances).toBeUndefined();
  expect(state.diagnostics).toEqual([
    {
      severity: "warning",
      entityId: "override-rule-002",
      recordPath: "cad/override-rules.json",
      message:
        "Override Rule override-rule-002 criteriaSetRef references missing Criteria Set " +
        "criteria-002, so it hits no component",
    },
  ]);

  await changed(backend, [
    { action: "change", id: "override-rule-001", settings: [text("lineTypeRef", "line-type-002")] },
  ]);
  const refused = await backend.changeCadAttributes([{ action: "delete", id: "line-type-002" }]);
  expect(refused.status === "ok" && refused.data.message).toContain(
    "Override Rule override-rule-001 lineTypeRef references missing Line Type line-type-002",
  );
});

test("the settings of a slab that a rule hides in the plan still have its edges", async () => {
  const backend = await withRules();
  await changed(backend, [
    {
      action: "change",
      id: "criteria-002",
      settings: [{ key: "criteria", value: criteria("type", "slab") }],
    },
    { action: "change", id: "override-rule-002", settings: [text("visibility", "hidden")] },
  ]);
  const presets = await backend.toolPresets("slab");
  await backend.createSlab({
    baseStorey: "storey-ground",
    outline: [
      { point: [0, 0], bulge: 0 },
      { point: [4, 0], bulge: 0 },
      { point: [4, 3], bulge: 0 },
      { point: [0, 3], bulge: 0 },
    ],
    parameters: presets.status === "ok" ? presets.data : [],
  });

  const state = await chosen(backend, ["override-rule-002"]);

  expect(state.scenes[0].slabs).toEqual([]);
  const { client } = new BackendGuard(backend);
  const source = projectSource(client, () => client.componentList());
  const slabs = (await source.scenes()).flatMap((scene) => scene.slabs ?? []);
  expect(slabs.map(({ entityId }) => entityId)).toEqual(["slab-001"]);
});
