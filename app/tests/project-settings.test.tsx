import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { toolButton } from "./shellButtons";
import { type Metres, choiceAtPlan, clientPoint } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of the walls, (2, 1.5). */
const PLAN_CENTRE = { x: 2, y: 1.5 };

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * Musterhaus with wall-001 on y = 0, 0.24 m thick and 2.80 m high, and wall-002 on y = 3,
 * each 4 m along x.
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

/** The plan shows wall-001 at y ≈ 522 px. */
const ON_WALL_001 = { x: 2, y: 0.0015 };

function musterhausBackend(project = musterhaus()): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await within(screen.getByRole("banner")).findByRole("button", { name: "Projekt" });
  return plan;
}

/** Opens the menu `menu` of the topbar and chooses `item`. */
function choose(menu: string, item: string): void {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: menu }));
  fireEvent.click(screen.getByRole("menuitem", { name: item }));
}

/** The dialog „Projekt-Einstellungen“, once its fields are there. */
async function projectSettingsDialog(): Promise<HTMLElement> {
  const dialog = await screen.findByRole("dialog", { name: "Projekt-Einstellungen" });
  await within(dialog).findByRole("combobox", { name: "Länge" });
  return dialog;
}

function doubleClick(plan: HTMLElement, at: Metres): void {
  const point = clientPoint(plan, at, PLAN_CENTRE);
  fireEvent.click(plan, point);
  fireEvent.click(plan, point);
  fireEvent.dblClick(plan, point);
}

test("the topbar shows the actions that name a menu in that menu and the others as buttons", async () => {
  await openPlan(musterhausBackend());
  const topbar = screen.getByRole("banner");

  // The menus in their fixed order; the tools, which name no menu, stay buttons.
  const menus = within(within(topbar).getByRole("navigation", { name: "Menüs" }))
    .getAllByRole("button")
    .filter((button) => button.getAttribute("aria-haspopup") === "menu")
    .map((button) => button.textContent);
  expect(menus).toEqual(["Projekt", "Bearbeiten", "Attribute", "Einstellungen"]);
  expect(toolButton("Wand")).not.toHaveAttribute("aria-haspopup");
  expect(within(topbar).queryByRole("button", { name: "Layer" })).toBeNull();
  expect(screen.queryByRole("menu")).toBeNull();

  const attributes = within(topbar).getByRole("button", { name: "Attribute" });
  fireEvent.click(attributes);

  expect(attributes).toHaveAttribute("aria-expanded", "true");
  const menu = screen.getByRole("menu", { name: "Attribute" });
  expect(within(menu).getAllByRole("menuitem").map((item) => item.textContent)).toEqual([
    "Layer",
    "Stifte",
    "Schraffur-Muster",
    "Baustoffe",
    "Oberflächen",
    "Aufbauten",
    "Linientypen",
    "Layer-Kombinationen",
    "Fenstertypen",
    "Türtypen",
    "Umbau-Filter",
    "Modellansichtsoptionen",
    "Override-Regeln",
    "Ebenen",
    "Oberflächen-Katalog",
  ]);

  fireEvent.click(within(menu).getByRole("menuitem", { name: "Stifte" }));

  expect(await screen.findByRole("dialog", { name: "Stifte" })).toBeInTheDocument();
  expect(screen.queryByRole("menu")).toBeNull();
  fireEvent.click(
    within(screen.getByRole("dialog", { name: "Stifte" })).getByRole("button", {
      name: "Abbrechen",
    }),
  );

  fireEvent.click(within(topbar).getByRole("button", { name: "Projekt" }));
  fireEvent.keyDown(screen.getByRole("menu", { name: "Projekt" }), { key: "Escape" });

  expect(screen.queryByRole("menu")).toBeNull();
});

test("the menu „Projekt“ holds Projekt-Einstellungen, Geschosse, Von GitHub öffnen…, the two commands of the Saved View and Projekt schließen (#206, #407, #581)", async () => {
  await openPlan(musterhausBackend());
  const topbar = screen.getByRole("banner");

  expect(within(topbar).queryByRole("button", { name: "Geschosse" })).toBeNull();
  fireEvent.click(within(topbar).getByRole("button", { name: "Projekt" }));

  expect(
    within(screen.getByRole("menu", { name: "Projekt" }))
      .getAllByRole("menuitem")
      .map((item) => item.textContent),
  ).toEqual(["Projekt-Einstellungen", "Geschosse", "Von GitHub öffnen…", "Saved View speichern", "Saved View zurücksetzen", "Projekt schließen"]);

  fireEvent.click(screen.getByRole("menuitem", { name: "Geschosse" }));

  expect(screen.getByRole("dialog", { name: "Geschosse" })).toBeInTheDocument();
});

test("Projekt-Einstellungen shows info, units and elevation and sends only what was changed", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeProjectSettings");
  await openPlan(backend);

  choose("Projekt", "Projekt-Einstellungen");
  const dialog = await projectSettingsDialog();

  expect(
    within(dialog)
      .getAllByRole("group")
      .map((group) => group.querySelector("legend")?.textContent),
  ).toEqual(["Projektinfo", "Einheiten", "Höhenbezug", "Gefälle", "Allgemein"]);
  expect(within(dialog).getByRole("textbox", { name: "Projektname" })).toHaveValue("Musterhaus");
  // #314: the least slope of a flat roof, 1.5 % by default.
  expect(
    within(dialog).getByRole("textbox", { name: "Mindestgefälle Flachdach (%)" }),
  ).toHaveValue("1.5");
  expect(within(dialog).getByRole("textbox", { name: "Bauherr" })).toHaveValue("");
  expect(within(dialog).getByRole("combobox", { name: "Länge" })).toHaveValue("m");
  expect(
    within(dialog).getByRole("textbox", { name: "Bezugshöhe ±0.00 über Meer (m)" }),
  ).toHaveValue("0.00");

  fireEvent.change(within(dialog).getByRole("combobox", { name: "Länge" }), {
    target: { value: "cm" },
  });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Bauherr" }), {
    target: { value: "Familie Muster" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledTimes(1);
  expect(change).toHaveBeenCalledWith([
    { key: "projectInfo.client", value: "Familie Muster" },
    { key: "units.length", value: "cm" },
  ]);
  expect(
    within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
  ).toHaveAttribute("title", expect.stringContaining("Projekt-Einstellungen ändern"));

  choose("Projekt", "Projekt-Einstellungen");
  const again = await projectSettingsDialog();

  expect(within(again).getByRole("combobox", { name: "Länge" })).toHaveValue("cm");
  expect(within(again).getByRole("textbox", { name: "Bauherr" })).toHaveValue("Familie Muster");
});

test("blocked Projekt-Einstellungen stay open with the core's message", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  choose("Projekt", "Projekt-Einstellungen");
  const dialog = await projectSettingsDialog();
  vi.spyOn(backend, "changeProjectSettings").mockResolvedValue({
    status: "ok",
    data: {
      status: "blocked",
      report: [],
      message: "Die Projekt-Einstellungen wurden nicht geändert: so nicht.",
      state: musterhaus(),
      entries: [],
    },
  });

  fireEvent.change(within(dialog).getByRole("textbox", { name: "Adresse" }), {
    target: { value: "Gasse 1" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    "Die Projekt-Einstellungen wurden nicht geändert: so nicht.",
  );
  expect(screen.getByRole("dialog", { name: "Projekt-Einstellungen" })).toBe(dialog);
});

test("lengths in the settings dialog and the coordinates of the status bar follow the length unit", async () => {
  const backend = musterhausBackend({
    ...musterhaus(),
    units: { ...musterhaus().units, length: "cm", lengthDecimals: 1 },
  });
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);

  fireEvent.pointerMove(plan, clientPoint(plan, { x: 2, y: 1.5 }, PLAN_CENTRE));
  expect(screen.getByRole("contentinfo")).toHaveTextContent(/x \d+\.\d cm · y -?\d+\.\d cm/);

  doubleClick(plan, ON_WALL_001);
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  const height = await within(dialog).findByRole("textbox", { name: "Höhe (cm)" });

  expect(height).toHaveValue("280.0");
  expect(within(dialog).getByRole("textbox", { name: "Dicke (cm)" })).toHaveValue("24.0");

  fireEvent.change(within(dialog).getByRole("textbox", { name: "Dicke (cm)" }), {
    target: { value: "36,5" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(["wall-001"], [{ key: "thickness", value: 0.365 }]);
});

test("a length the dialog shows rounded is not sent unless it is changed", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  doubleClick(plan, ON_WALL_001);
  let dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  fireEvent.change(await within(dialog).findByRole("textbox", { name: "Dicke (m)" }), {
    target: { value: "0.365" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  change.mockClear();

  doubleClick(plan, ON_WALL_001);
  dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  const thickness = await within(dialog).findByRole("textbox", { name: "Dicke (m)" });
  expect(thickness).toHaveValue("0.37");
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Bezugsseite" }), {
    target: { value: "left" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(["wall-001"], [{ key: "referenceSide", value: "left" }]);
});

test("a sum in Projekt-Einstellungen is rounded to millimetres: „100/3“ as Bezugshöhe sends 33.333 m", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeProjectSettings");
  await openPlan(backend);
  choose("Projekt", "Projekt-Einstellungen");
  const dialog = await projectSettingsDialog();

  fireEvent.change(
    within(dialog).getByRole("textbox", { name: "Bezugshöhe ±0.00 über Meer (m)" }),
    { target: { value: "100/3" } },
  );
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledExactlyOnceWith([
    { key: "referenceElevation", value: 33.333 },
  ]);
});

test("what is typed stays when the project changes meanwhile", async () => {
  await openPlan(musterhausBackend());
  choose("Projekt", "Projekt-Einstellungen");
  const dialog = await projectSettingsDialog();
  const client = () => within(dialog).getByRole("textbox", { name: "Bauherr" });
  fireEvent.change(client(), { target: { value: "Familie Muster" } });

  fireEvent.change(choiceAtPlan("Umbau-Filter"), { target: { value: "renovation-filter-002" } });
  await waitFor(() => expect(choiceAtPlan("Umbau-Filter")).toHaveDisplayValue("Neu und Bestand"));
  await act(async () => {});

  expect(client()).toHaveValue("Familie Muster");
});
