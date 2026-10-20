import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { useAction, type Action } from "../src/layout/contract";
import { Shell } from "../src/layout/Shell";
import { Topbar } from "../src/workspace/Topbar";

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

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
const ON_WALL_001 = { clientX: 400, clientY: 522 };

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

function doubleClick(plan: HTMLElement, at: { clientX: number; clientY: number }): void {
  fireEvent.click(plan, at);
  fireEvent.click(plan, at);
  fireEvent.dblClick(plan, at);
}

/** Offers `actions` through the layout contract, in their order, and shows nothing. */
function Offering({ actions }: { actions: readonly Action[] }) {
  return actions.map((action) => <Offer key={action.id} action={action} />);
}

function Offer({ action }: { action: Action }) {
  useAction(action);
  return null;
}

test("the topbar shows the actions that name a menu in that menu and the others as buttons", () => {
  const ran: string[] = [];
  const action = (id: string, label: string, menu?: Action["menu"]): Action => ({
    id,
    label,
    menu,
    run: () => ran.push(id),
  });
  render(
    <Shell
      registrations={[
        {
          id: "topbar",
          title: "Topbar",
          place: "topbar",
          component: <Topbar projectName="Musterhaus" onCloseProject={() => {}} />,
        },
        {
          id: "offering",
          title: "Werkzeuge",
          place: "left",
          component: (
            <Offering
              actions={[
                action("tool-presets", "Werkzeug-Voreinstellungen", "settings"),
                action("wall", "Wand"),
                action("layers", "Layer", "attributes"),
                action("storeys", "Geschosse", "project"),
                action("pens", "Stifte", "attributes"),
              ]}
            />
          ),
        },
      ]}
    />,
  );
  const topbar = screen.getByRole("banner");

  // The menus in their fixed order, then the actions without a menu.
  const menus = within(topbar)
    .getAllByRole("button")
    .filter((button) => button.getAttribute("aria-haspopup") === "menu")
    .map((button) => button.textContent);
  expect(menus).toEqual(["Projekt", "Attribute", "Einstellungen"]);
  expect(within(topbar).getByRole("button", { name: "Wand" })).not.toHaveAttribute("aria-haspopup");
  expect(within(topbar).queryByRole("button", { name: "Layer" })).toBeNull();
  expect(screen.queryByRole("menu")).toBeNull();

  const attributes = within(topbar).getByRole("button", { name: "Attribute" });
  fireEvent.click(attributes);

  expect(attributes).toHaveAttribute("aria-expanded", "true");
  const menu = screen.getByRole("menu", { name: "Attribute" });
  expect(within(menu).getAllByRole("menuitem").map((item) => item.textContent)).toEqual([
    "Layer",
    "Stifte",
  ]);

  fireEvent.click(within(menu).getByRole("menuitem", { name: "Stifte" }));

  expect(ran).toEqual(["pens"]);
  expect(screen.queryByRole("menu")).toBeNull();

  fireEvent.click(within(topbar).getByRole("button", { name: "Projekt" }));
  fireEvent.keyDown(screen.getByRole("menu", { name: "Projekt" }), { key: "Escape" });

  expect(screen.queryByRole("menu")).toBeNull();
});

test("the menu „Projekt“ holds Projekt-Einstellungen and Geschosse", async () => {
  await openPlan(musterhausBackend());
  const topbar = screen.getByRole("banner");

  expect(within(topbar).queryByRole("button", { name: "Geschosse" })).toBeNull();
  fireEvent.click(within(topbar).getByRole("button", { name: "Projekt" }));

  expect(
    within(screen.getByRole("menu", { name: "Projekt" }))
      .getAllByRole("menuitem")
      .map((item) => item.textContent),
  ).toEqual(["Projekt-Einstellungen", "Geschosse"]);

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
  ).toEqual(["Projektinfo", "Einheiten", "Höhenbezug"]);
  expect(within(dialog).getByRole("textbox", { name: "Projektname" })).toHaveValue("Musterhaus");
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

  fireEvent.pointerMove(plan, { clientX: 400, clientY: 300 });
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
