import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { findToolButton } from "./shellButtons";

// Orientation of the cut hatch per layer of an Assembly (#195) at Seam C: the column of the
// Aufbau-Editor and the field of the wall, empty „Aus dem Aufbau“ at a wall with Assembly.

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001 on y = 0, 0.24 m thick, 4 m along x: at y ≈ 300 px in the plan. */
function musterhausBackend(): MockBackendClient {
  const project: ProjectState = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** The settings dialog of wall-001, opened with a double click, once its fields are there. */
async function wallSettings(plan: HTMLElement): Promise<HTMLElement> {
  const at = { clientX: 400, clientY: 300 };
  fireEvent.click(plan, at);
  fireEvent.click(plan, at);
  fireEvent.dblClick(plan, at);
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  await within(dialog).findByRole("textbox", { name: "Höhe (m)" });
  return dialog;
}

const optionsOf = (field: HTMLElement) =>
  within(field)
    .getAllByRole("option")
    .map((option) => option.textContent);

test("each layer of an assembly sets the orientation of its cut hatch, empty for global", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  await openPlan(backend);
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Attribute" }));
  fireEvent.click(await screen.findByRole("menuitem", { name: "Aufbauten" }));
  const dialog = await screen.findByRole("dialog", { name: "Aufbauten" });
  await within(within(dialog).getByRole("listbox", { name: "Einträge" })).findByRole("option", {
    name: /Außenwand verputzt/,
  });
  const layers = within(dialog).getByRole("table", { name: "Schichten" });
  const orientation = (row: number) =>
    within(layers).getByRole("combobox", {
      name: `Ausrichtung der Schnittschraffur in Zeile ${row}`,
    });
  expect(orientation(1)).toHaveValue("");
  expect(optionsOf(orientation(1))).toEqual(["–", "Global", "Am Element"]);

  fireEvent.change(orientation(2), { target: { value: "element" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Aufbauten" })).toBeNull());
  const [[edits]] = change.mock.calls as unknown as [[{ settings: { value: unknown }[] }[]]];
  const rows = edits[0]!.settings[0]!.value as { key: string; value: unknown }[][];
  expect(
    rows.map((row) => row.find((cell) => cell.key === "hatchOrientation")?.value),
  ).toEqual([null, "element", null]);
});

test("the field of the wall offers „Aus dem Aufbau“ for empty only at a wall with assembly", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  let dialog = await wallSettings(plan);
  const field = () =>
    within(dialog).getByRole("combobox", { name: "Ausrichtung der Schnittschraffur" });
  expect(field()).toHaveValue("global");
  expect(optionsOf(field())).toEqual(["Global", "Am Element"]);

  fireEvent.change(within(dialog).getByRole("combobox", { name: "Dicke oder Aufbau" }), {
    target: { value: "assembly" },
  });
  fireEvent.change(await within(dialog).findByRole("combobox", { name: "Aufbau" }), {
    target: { value: "assembly-001" },
  });
  expect(optionsOf(field())).toEqual(["Aus dem Aufbau", "Global", "Am Element"]);
  fireEvent.change(field(), { target: { value: "" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Einstellungen" })).toBeNull());
  expect(change).toHaveBeenCalledWith(
    ["wall-001"],
    expect.arrayContaining([{ key: "hatchOrientation", value: null }]),
  );

  dialog = await wallSettings(plan);
  expect(field()).toHaveValue("");
});
