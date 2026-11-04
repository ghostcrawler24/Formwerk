import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { chooseFromMenu } from "./shellButtons";

/*
 * Der Umbau-Filter (#326) at Seam C: the choice „Umbau-Filter“ at the floor plan beside
 * „Stiftset“ with „Alle“, „Neu und Bestand“ and „Abbruch und Bestand“. A component the filter
 * hides is missing from the plan and from 3D, and no selection takes it; one without the
 * field is new.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001 (new), wall-002 (existing) and wall-003 (demolish) along x. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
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

test("a change of the filter hides the components in the plan and in 3D, and nothing selects them", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  const choose = vi.spyOn(backend, "chooseRenovationFilter");
  const plan = await openPlan(backend);

  fireEvent.change(filterChoice(), { target: { value: "newAndExisting" } });
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );
  expect(choose).toHaveBeenLastCalledWith("newAndExisting");
  expect(filterChoice()).toHaveDisplayValue("Neu und Bestand");
  const state = await choose.mock.results[0]?.value;
  expect(state.data.allStoreysScene.meshes.map((mesh: { entityId: string }) => mesh.entityId))
    .toEqual(["wall-001", "wall-002"]);
  const selected = await backend.selectByCriteria([], null);
  expect(selected.status === "ok" && selected.data).toEqual(["wall-001", "wall-002"]);

  fireEvent.change(filterChoice(), { target: { value: "demolitionAndExisting" } });
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-002", "wall-003"]),
  );
  const demolition = await backend.selectByCriteria([], null);
  expect(demolition.status === "ok" && demolition.data).toEqual(["wall-002", "wall-003"]);

  fireEvent.change(filterChoice(), { target: { value: "all" } });
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
});

test("after „Projekt schließen“ and opening it again, the filter is „Alle“ and shows every component", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  let plan = await openPlan(backend);
  fireEvent.change(filterChoice(), { target: { value: "newAndExisting" } });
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
