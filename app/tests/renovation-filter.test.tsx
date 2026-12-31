import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";
// The entries the kernel supplies, which the mock has too.
import supplied from "../../crates/project-kernel/data/renovation-filters.json";
import { choiceAtPlan } from "./planSupport";
import { chooseFromMenu } from "./shellButtons";

/*
 * Der Umbau-Filter (#326) at Seam C: the choice „Umbau-Filter“ at the floor plan, in „Darstellung“ beside
 * „Stiftset“ with „Alle“, „Neu und Bestand“ and „Abbruch und Bestand“. A component the filter
 * hides is missing from the plan, and no selection there takes it; one without the field is new.
 * 3D has a choice of its own for the session (#593). The filters are entries of the project (#586): the menu „Attribute“ edits them
 * and the choice lists them.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001 (new), wall-002 (existing) and wall-003 (demolish) along x. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.views = [
    { id: "view-001", viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
  ];
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
      { entityId: "wall-003", start: { x: 0, y: 6 }, end: { x: 4, y: 6 } },
    ]),
  ];
  return project;
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await backend.changeObjectParameters(
    ["wall-002"],
    [{ key: "renovationStatus", value: "existing" }],
  );
  await backend.changeObjectParameters(
    ["wall-003"],
    [{ key: "renovationStatus", value: "demolish" }],
  );
  return plan;
}

function filterChoice(): HTMLElement {
  return choiceAtPlan("Umbau-Filter");
}

/** The choice in the head of 3D. */
function choiceIn3d(): HTMLElement {
  return within(screen.getByRole("main")).getByRole("combobox", { name: "Umbau-Filter" });
}

test("the list „Umbau-Filter“ stands beside „Stiftset“ with its three entries, standard „Alle“", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  await openPlan(backend);
  const choice = filterChoice();
  expect(within(choice).getAllByRole("option").map((option) => option.textContent)).toEqual([
    "Alle",
    "Neu und Bestand",
    "Abbruch und Bestand",
  ]);
  expect(choice).toHaveDisplayValue("Alle");
});

test("the plan and 3D each hide the components by their own filter, and nothing there selects them", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  const change = vi.spyOn(backend, "changeSavedView");
  const inModel = async () => {
    const state = await backend.projectState();
    return state.status === "ok" && state.data.allStoreysScene.meshes.map(({ entityId }) => entityId);
  };
  let plan = await openPlan(backend);

  fireEvent.change(filterChoice(), { target: { value: "renovation-filter-002" } });
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );
  expect(change).toHaveBeenLastCalledWith("view-001", [
    { setting: "combination", kind: "renovationFilter", id: "renovation-filter-002" },
  ]);
  expect(filterChoice()).toHaveDisplayValue("Neu und Bestand");
  const selected = await backend.selectByCriteria([], "storey-ground", null);
  expect(selected.status === "ok" && selected.data).toEqual(["wall-001", "wall-002"]);
  expect(await inModel()).toEqual(["wall-001", "wall-002", "wall-003"]);

  // 3D has its own.
  fireEvent.click(screen.getByRole("tab", { name: /^3D/ }));
  const model = await screen.findByRole("img", { name: "3D" });
  expect(choiceIn3d()).toHaveDisplayValue("Alle");
  fireEvent.change(choiceIn3d(), { target: { value: "renovation-filter-003" } });
  await waitFor(() =>
    expect(modelViewportContent(model)?.objectIds).toEqual(["wall-002", "wall-003"]),
  );
  expect(await inModel()).toEqual(["wall-002", "wall-003"]);
  const demolition = await backend.selectByCriteria([], null, null);
  expect(demolition.status === "ok" && demolition.data).toEqual(["wall-002", "wall-003"]);

  fireEvent.click(screen.getByRole("tab", { name: /^Grundriss Erdgeschoss/ }));
  plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(filterChoice()).toHaveDisplayValue("Neu und Bestand");
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]);

  fireEvent.change(filterChoice(), { target: { value: "renovation-filter-001" } });
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
});

test("3D fetches and draws another body of the wall in which its filter hides a window, and nothing else", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  await openPlan(backend);
  // Without the field it is new; with a sill it has a body of its own.
  const created = await backend.createWindow({
    hostRef: "wall-002",
    distance: 2,
    anchor: "center",
    exteriorSide: "right",
    parameters: [
      { key: "width", value: 1 },
      { key: "sillExterior", value: true },
    ],
  });
  expect(created).toMatchObject({ status: "ok", data: { status: "accepted" } });
  fireEvent.click(screen.getByRole("tab", { name: /^3D/ }));
  const model = await screen.findByRole("img", { name: "3D" });
  // The window came past the app, which gets it with the next answer.
  for (const filter of ["renovation-filter-002", "renovation-filter-001"]) {
    fireEvent.change(choiceIn3d(), { target: { value: filter } });
    await waitFor(() => expect(choiceIn3d()).toHaveValue(filter));
  }
  await waitFor(() =>
    expect(modelViewportContent(model)?.objectIds).toEqual([
      "wall-001",
      "wall-002",
      "wall-003",
      "window-001",
    ]),
  );
  const drawn = () => modelViewportContent(model)!.resources.geometries.map((of) => of.meshKey);
  const keys = async () => {
    const state = await backend.projectState();
    if (state.status !== "ok") {
      throw new Error(state.error.message);
    }
    const { meshes } = state.data.allStoreysScene;
    return Object.fromEntries(meshes.map(({ entityId, meshKey }) => [entityId, meshKey]));
  };
  const before = await keys();
  const meshes = vi.spyOn(backend, "meshes");

  fireEvent.change(choiceIn3d(), { target: { value: "renovation-filter-003" } });
  await waitFor(() =>
    expect(modelViewportContent(model)?.objectIds).toEqual(["wall-002", "wall-003"]),
  );
  const after = await keys();
  expect(after["wall-002"]).not.toBe(before["wall-002"]);
  expect(after["wall-003"]).toBe(before["wall-003"]);
  expect(meshes.mock.calls).toEqual([[[after["wall-002"]]]]);
  expect(drawn().sort()).toEqual([after["wall-002"], after["wall-003"]].sort());

  // Back again it is the body from before, which the store still has.
  fireEvent.change(choiceIn3d(), { target: { value: "renovation-filter-001" } });
  await waitFor(() => expect(drawn().sort()).toEqual(Object.values(before).sort()));
  expect(meshes).toHaveBeenCalledTimes(1);
});

test("after „Projekt schließen“ and opening it again, the filter is „Alle“ and shows every component", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  let plan = await openPlan(backend);
  fireEvent.change(filterChoice(), { target: { value: "renovation-filter-002" } });
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );

  await chooseFromMenu("Projekt", "Projekt schließen");
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });

  expect(filterChoice()).toHaveDisplayValue("Alle");
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
});

/** The names the choice „Umbau-Filter“ offers. */
function offered(): (string | null)[] {
  return within(filterChoice())
    .getAllByRole("option")
    .map((option) => option.textContent);
}

/** Opens the editor „Umbau-Filter“ of the menu „Attribute“, once its entries are listed. */
async function openEditor(): Promise<HTMLElement> {
  await chooseFromMenu("Attribute", "Umbau-Filter");
  const dialog = await screen.findByRole("dialog", { name: "Umbau-Filter" });
  await waitFor(() => entry(dialog, /Neu und Bestand/));
  return dialog;
}

/** An entry in the list of the editor `dialog`, apart from the hundreds of pens of its fields. */
function entry(dialog: HTMLElement, name: RegExp): HTMLElement {
  return within(within(dialog).getByRole("listbox", { name: "Einträge" })).getByRole("option", {
    name,
  });
}

async function confirm(dialog: HTMLElement): Promise<void> {
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Umbau-Filter" })).toBeNull());
}

test("an own filter of the editor stands in the choice, hides, and a change of it shows at once", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  const plan = await openPlan(backend);

  let dialog = await openEditor();
  fireEvent.click(within(dialog).getByRole("button", { name: "Neu" }));
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "Nur Bestand" },
  });
  expect(within(dialog).getByRole("checkbox", { name: "Bestand sichtbar" })).toBeChecked();
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Abbruch sichtbar" }));
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Neu sichtbar" }));
  await confirm(dialog);

  await waitFor(() =>
    expect(offered()).toEqual(["Alle", "Neu und Bestand", "Abbruch und Bestand", "Nur Bestand"]),
  );
  fireEvent.change(filterChoice(), { target: { value: "renovation-filter-004" } });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-002"]));
  const selected = await backend.selectByCriteria([], "storey-ground", null);
  expect(selected.status === "ok" && selected.data).toEqual(["wall-002"]);

  dialog = await openEditor();
  fireEvent.click(entry(dialog, /Nur Bestand/));
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Abbruch sichtbar" }));
  await confirm(dialog);

  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-002", "wall-003"]),
  );
});

test("the mock has the entries the backend supplies to a new project", async () => {
  const backend = new MockBackendClient({ folders: { [FOLDER]: { files: [] } } });
  await backend.createProject(FOLDER);

  const lists = await backend.cadAttributes();
  const list = lists.status === "ok" && lists.data.find(({ kind }) => kind === "renovationFilter");

  expect(list && list.entries.map(({ id, name }) => [id, name])).toEqual(
    supplied.map(({ name }, index) => [`renovation-filter-${String(index + 1).padStart(3, "0")}`, name]),
  );
  // Each supplied field, and nothing for those it leaves empty; „Gestrichelt“ by its ID.
  expect(
    list &&
      list.entries.map(({ values }) =>
        Object.fromEntries(
          values.filter(({ value }) => value !== null).map(({ key, value }) => [key, value]),
        ),
      ),
  ).toEqual(
    supplied.map(({ name, ...statuses }) => ({
      name,
      ...Object.fromEntries(
        Object.entries(statuses).flatMap(([status, fields]) =>
          Object.entries(fields).map(([field, value]) =>
            field === "lineType"
              ? [`${status}.lineTypeRef`, "line-type-002"]
              : [`${status}.${field}`, value],
          ),
        ),
      ),
    })),
  );
});
