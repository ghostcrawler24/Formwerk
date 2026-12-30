import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, showOtherPanels } from "./shellButtons";

/*
 * Umbau-Status (#319) at Seam C: a field of every component, Bestand, Abbruch or Neu, in the
 * settings dialog and in the infobox of the wall, in the Werkzeug-Voreinstellungen of the
 * wall tool, and a criterion of *Suchen & Auswählen*.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001 on y = 0 and wall-002 on y = 3, each 4 m along x, 0.24 m thick. */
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

/** On the walls, about 0.7 m left of their middles (see `infobox.test.tsx`). */
const ON_WALL_001: Metres = { x: 1.325, y: 0 };
const CENTRE: Metres = { x: 2, y: 1.5 };

function at(plan: HTMLElement, point: Metres) {
  return clientPoint(plan, point, CENTRE);
}

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

function infobox(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
}

/** The labels of the options of `field`. */
function optionLabels(field: HTMLElement): (string | null)[] {
  return within(field)
    .getAllByRole("option")
    .map((option) => option.textContent);
}

test("the settings dialog of a wall offers the Umbau-Status in „Allgemein“, standard Neu, and OK sends a new one", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  const point = at(plan, ON_WALL_001);
  fireEvent.click(plan, point);
  fireEvent.click(plan, point);
  fireEvent.dblClick(plan, point);
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  const field = await within(dialog).findByRole("combobox", { name: "Umbau-Status" });

  expect(field).toHaveValue("new");
  expect(optionLabels(field)).toEqual(["Bestand", "Abbruch", "Neu"]);
  const general = within(dialog)
    .getAllByRole("group")
    .find((group) => group.querySelector("legend")?.textContent === "Allgemein");
  expect(general).toContainElement(field);

  fireEvent.change(field, { target: { value: "demolish" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledExactlyOnceWith(
    ["wall-001"],
    [{ key: "renovationStatus", value: "demolish" }],
  );
  const saved = await backend.objectParameters(["wall-001"]);
  expect(
    saved.status === "ok" && saved.data.find(({ key }) => key === "renovationStatus")?.value,
  ).toBe("demolish");
});

test("the infobox of the selected wall shows the Umbau-Status; a new one goes to the core as „Einstellungen ändern“ and Rückgängig takes it back", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_001));
  const field = await within(infobox()).findByRole("combobox", { name: "Umbau-Status" });
  expect(field).toHaveValue("new");

  fireEvent.change(field, { target: { value: "existing" } });

  await waitFor(() => expect(field).toHaveValue("existing"));
  expect(change).toHaveBeenCalledExactlyOnceWith(
    ["wall-001"],
    [{ key: "renovationStatus", value: "existing" }],
  );
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(field).toHaveValue("new"));
});

test("with „Wand“ on the infobox saves the Umbau-Status into the presets and the next wall takes it", async () => {
  const backend = musterhausBackend();
  const saveToolPresets = vi.spyOn(backend, "saveToolPresets");
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  fireEvent.click(await findToolButton("Wand"));
  const field = await within(infobox()).findByRole("combobox", { name: "Umbau-Status" });
  expect(field).toHaveValue("new");

  fireEvent.change(field, { target: { value: "demolish" } });

  await waitFor(() =>
    expect(saveToolPresets).toHaveBeenCalledExactlyOnceWith("wall", [
      { key: "renovationStatus", value: "demolish" },
    ]),
  );
  await waitFor(() => expect(field).toHaveValue("demolish"));

  fireEvent.click(plan, at(plan, { x: 0, y: 1.5 }));
  fireEvent.click(plan, at(plan, { x: 4, y: 1.5 }));

  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0].parameters).toEqual(
    expect.arrayContaining([{ key: "renovationStatus", value: "demolish" }]),
  );
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
  const saved = await backend.objectParameters(["wall-003"]);
  expect(
    saved.status === "ok" && saved.data.find(({ key }) => key === "renovationStatus")?.value,
  ).toBe("demolish");
});

test("*Suchen & Auswählen* offers the criterion Umbau-Status and selects the walls with that status", async () => {
  const backend = musterhausBackend();
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  const plan = await openPlan(backend);
  await backend.changeObjectParameters(
    ["wall-002"],
    [{ key: "renovationStatus", value: "demolish" }],
  );
  await showOtherPanels();
  const search = screen.getByRole("region", { name: "Suchen & Auswählen" });
  const [row] = within(search).getAllByRole("listitem");
  const fields = within(row).getByRole("combobox", { name: "Feld" });
  expect(optionLabels(fields)).toContain("Umbau-Status");

  fireEvent.change(fields, { target: { value: "renovationStatus" } });
  const value = within(row).getByRole("combobox", { name: "Wert" });
  expect(optionLabels(value)).toEqual(["Bestand", "Abbruch", "Neu"]);
  expect(value).toHaveDisplayValue("Bestand");
  fireEvent.change(value, { target: { value: "demolish" } });
  fireEvent.click(within(search).getByRole("button", { name: "Auswählen" }));

  expect(selectByCriteria).toHaveBeenCalledExactlyOnceWith(
    [{ field: "renovationStatus", operator: "is", value: "demolish" }],
    "storey-ground",
    null,
  );
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]));
  expect(within(search).getByRole("status")).toHaveTextContent("1 Treffer");
});
