import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ChangeResult, ProjectState, StoreyEntry } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { branchViewId } from "../src/workspace/BranchViews";
import { floorPlanId, floorPlanViewId } from "../src/workspace/StoreySwitcher";
import { selectedCenterTab } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

const GROUND: StoreyEntry = { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 };
const UPPER: StoreyEntry = { id: "storey-001", name: "Obergeschoss", elevation: 3, height: 3 };

afterEach(() => {
  vi.restoreAllMocks();
});

/** The mock with a new project, whose View comes with it. */
async function newProject(): Promise<{ backend: MockBackendClient; state: ProjectState }> {
  const backend = new MockBackendClient({ folders: { [FOLDER]: { files: [] } } });
  const created = await backend.createProject(FOLDER);
  if (created.status !== "ok") {
    throw new Error(created.error.message);
  }
  return { backend, state: created.data };
}

/** The project state after the accepted change `answer`. */
async function accepted(answer: ReturnType<MockBackendClient["undo"]>): Promise<ChangeResult> {
  const result = await answer;
  if (result.status !== "ok" || result.data.status !== "accepted") {
    throw new Error(JSON.stringify(result));
  }
  return result.data;
}

test("the mock gives a Storey its floor plan View in the same Undo Step and takes it away with it", async () => {
  const { backend, state } = await newProject();
  const groundView = {
    id: "view-001",
    viewType: "floorPlan",
    name: "Erdgeschoss",
    storeyId: "storey-ground",
  };
  expect(state.views).toEqual([groundView]);

  const added = await accepted(backend.changeStoreys([GROUND, { ...UPPER, id: null }]));
  const upperView = {
    id: "view-002",
    viewType: "floorPlan",
    name: "Obergeschoss",
    storeyId: "storey-001",
  };
  expect(added.state.views).toEqual([groundView, upperView]);
  expect(added.entries).toContainEqual({
    entityId: "view-002",
    operation: "created",
    recordPath: "views/view-002/view.json",
  });
  expect(added.state.undoSteps).toHaveLength(1);

  const renamed = await accepted(backend.changeStoreys([GROUND, { ...UPPER, name: "1. OG" }]));
  expect(renamed.state.views).toEqual([groundView, { ...upperView, name: "1. OG" }]);

  const removed = await accepted(backend.changeStoreys([GROUND]));
  expect(removed.state.views).toEqual([groundView]);
  const back = await accepted(backend.undo());
  expect(back.state.views).toEqual([groundView, { ...upperView, name: "1. OG" }]);

  // The number of a deleted View is not given out again.
  await accepted(backend.changeStoreys([GROUND]));
  const again = await accepted(backend.changeStoreys([GROUND, { ...UPPER, id: null }]));
  expect(again.state.views?.map(({ id }) => id)).toEqual(["view-001", "view-003"]);
});

test("the tab of a floor plan has the ID of its View, without one that of the Storey", () => {
  const views = [
    { id: "view-007", viewType: "plan", name: "Alt", storeyId: "storey-ground" },
    { id: "view-002", viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
  ];
  expect(floorPlanViewId(views, "storey-ground")).toBe("view-002");
  expect(floorPlanViewId(views, "storey-001")).toBe("storey-001");
  expect(floorPlanViewId(undefined, "storey-ground")).toBe("storey-ground");

  expect(floorPlanId("view-002")).toBe("floor-plan:view-002");
  expect(branchViewId({ viewId: "view-002", storeyId: "storey-ground", branch: "variante" })).toBe(
    "floor-plan:view-002:variante",
  );
});

/** Opens `project` from the start screen, as far as the topbar with the menu „Projekt“. */
async function openProject(project: ProjectState): Promise<void> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await within(await screen.findByRole("banner")).findByRole("button", { name: "Projekt" });
}

/** Musterhaus with an Erdgeschoss and an Obergeschoss, with their Views or, as before, without. */
async function twoStoreys(withViews: boolean): Promise<ProjectState> {
  const { backend } = await newProject();
  const { state } = await accepted(backend.changeStoreys([GROUND, { ...UPPER, id: null }]));
  const project = mockProject(FOLDER, "Musterhaus");
  return {
    ...project,
    storeys: state.storeys,
    scenes: state.scenes,
    ...(withViews ? { views: state.views } : {}),
  };
}

test.each([
  ["with its View", true],
  ["of a project without Views", false],
])("the tab of a floor plan %s stays open and active when its Storey is renamed", async (_, withViews) => {
  await openProject(await twoStoreys(withViews));
  const switcher = screen.getByRole("navigation", { name: "Geschoss wechseln" });
  fireEvent.click(within(switcher).getByRole("button", { name: "Obergeschoss" }));
  expect(selectedCenterTab()).toHaveTextContent("Grundriss Obergeschoss");
  // Closing the other one shows that the tabs are not opened anew.
  fireEvent.click(screen.getByRole("button", { name: "Grundriss Erdgeschoss · main schließen" }));

  fireEvent.click(
    within(screen.getByRole("banner")).getByRole("button", { name: "Projekt" }),
  );
  fireEvent.click(screen.getByRole("menuitem", { name: "Geschosse" }));
  const dialog = screen.getByRole("dialog", { name: "Geschosse" });
  fireEvent.change(within(dialog).getByDisplayValue("Obergeschoss"), {
    target: { value: "1. OG" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(selectedCenterTab()).toHaveTextContent("Grundriss 1. OG"));
  expect(screen.queryByRole("tab", { name: /Grundriss Erdgeschoss/ })).not.toBeInTheDocument();
});
