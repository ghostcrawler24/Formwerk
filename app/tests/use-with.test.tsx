import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { findToolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

// „Verwenden mit“ of Hatch Patterns and Assemblies (#181): a switch per use in their editors,
// and the lists of the cut fill and of the Assembly of a wall offer only entries for it.

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of the walls, (2, 1.5). */
const PLAN_CENTRE = { x: 2, y: 1.5 };

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * Musterhaus with wall-001 on y = 0 and wall-002 on y = 3, each 4 m along x; the plan shows
 * wall-001 at y ≈ 522 px.
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  return project;
}

const ON_WALL_001 = { x: 2, y: 0.0015 };

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/** Opens Musterhaus; its floor plan. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** Opens the editor `name` of the menu „Attribute“ on its entry `entry`. */
async function openEditor(name: string, entry: RegExp): Promise<HTMLElement> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Attribute" }));
  fireEvent.click(screen.getByRole("menuitem", { name }));
  const dialog = await screen.findByRole("dialog", { name });
  const entries = within(dialog).getByRole("listbox", { name: "Einträge" });
  fireEvent.click(await within(entries).findByRole("option", { name: entry }));
  return dialog;
}

/** Clicks OK in `dialog` and waits until it has closed. */
async function confirm(dialog: HTMLElement, name: string): Promise<void> {
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog", { name })).toBeNull());
}

/** The labels of the options of the list `name` in `dialog`, without the empty one. */
function offered(dialog: HTMLElement, name: string): string[] {
  return within(within(dialog).getByRole("combobox", { name }))
    .getAllByRole("option")
    .map((option) => option.textContent ?? "")
    .filter((label) => label !== "" && label !== "–");
}

test("a hatch pattern switches off a use, and the cut fill of a building material no longer offers it", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  await openPlan(backend);
  let dialog = await openEditor("Baustoffe", /Beton/);
  expect(offered(dialog, "Schnittschraffur")).toEqual(["Vollfläche schwarz", "Schraffur 45°"]);
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));

  dialog = await openEditor("Schraffur-Muster", /Vollfläche schwarz/);
  const uses = ["Zeichnungsschraffur", "Schnittschraffur", "Deckschraffur"].map((use) =>
    within(dialog).getByRole("checkbox", { name: `Verwenden mit ${use}` }),
  );
  for (const use of uses) {
    expect(use).toBeChecked();
  }
  fireEvent.click(uses[1]);
  await confirm(dialog, "Schraffur-Muster");

  expect(change).toHaveBeenCalledWith([
    { action: "change", id: "hatch-001", settings: [{ key: "useWith.cut", value: false }] },
  ]);
  dialog = await openEditor("Baustoffe", /Beton/);
  expect(offered(dialog, "Schnittschraffur")).toEqual(["Schraffur 45°"]);
});

test("a hatch pattern still used as a cut fill cannot stop being one", async () => {
  await openPlan(musterhausBackend());
  const dialog = await openEditor("Schraffur-Muster", /Schraffur 45°/);

  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Verwenden mit Schnittschraffur" }));
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    "Die Attribute wurden nicht geändert: Building Material material-001 cutHatchRef hatch-002 is no Hatch Pattern used with cut",
  );
});

test("an assembly not for walls is not offered in the settings of a wall", async () => {
  const plan = await openPlan(musterhausBackend());
  const dialog = await openEditor("Aufbauten", /Innenwand/);
  const wall = within(dialog).getByRole("checkbox", { name: "Verwenden mit Wand" });
  expect(wall).toBeChecked();
  expect(within(dialog).getByRole("checkbox", { name: "Verwenden mit Decke" })).toBeChecked();
  expect(within(dialog).getByRole("checkbox", { name: "Verwenden mit Dach" })).toBeChecked();
  fireEvent.click(wall);
  await confirm(dialog, "Aufbauten");

  fireEvent.click(plan, clientPoint(plan, ON_WALL_001, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, ON_WALL_001, PLAN_CENTRE));
  fireEvent.dblClick(plan, clientPoint(plan, ON_WALL_001, PLAN_CENTRE));
  const settings = await screen.findByRole("dialog", { name: "Einstellungen" });
  fireEvent.change(
    await within(settings).findByRole("combobox", { name: "Dicke oder Aufbau" }),
    { target: { value: "assembly" } },
  );

  expect(offered(settings, "Aufbau")).toEqual(["Außenwand verputzt"]);
});
