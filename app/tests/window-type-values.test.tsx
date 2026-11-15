import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { SceneOpening } from "../src/backend/BackendClient";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  type MockBackendState,
} from "../src/backend/MockBackendClient";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Typwerte überschreiben (#345): Einstellungsdialog und Infobox markieren die Werte, die ein
// Fenster mit Typ überschreibt, mit „In Typ übernehmen“ und „Auf Typ zurücksetzen“ am Feld;
// „Als Typ speichern“ in der Pet Palette macht einen neuen Typ aus dem Fenster.

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The middle of the view: the middle of wall-001. */
const CENTRE: Metres = { x: 3, y: 0 };

/** In the hole of window-001, beside the axis of the wall. */
const ON_WINDOW: Metres = { x: 1, y: 0.05 };

afterEach(() => {
  vi.restoreAllMocks();
});

/** window-001 of wall-001, 1.2 m wide, centred 1 m along it, from 0.90 m up to 2.15 m. */
function window001(): SceneOpening {
  return {
    entityId: "window-001",
    hostId: "wall-001",
    kind: "window",
    centerDistance: 1,
    width: 1.2,
    bottom: 0.9,
    top: 2.15,
    ends: [
      [0.4, 0],
      [1.6, 0],
    ],
    exteriorSide: "left",
    warning: false,
    locked: false,
    aiAccess: "free",
  };
}

/** The Window Type „F01 Holz-Metall“ with a frame 9 cm deep. */
const WITH_A_TYPE: Omit<MockBackendState, "folders"> = {
  attributes: {
    windowType: [
      { id: "window-type-001", values: { code: "F01", name: "Holz-Metall", "frame.depth": 0.09 } },
    ],
  },
};

/** The mock with Musterhaus: wall-001 from (0, 0) to (6, 0) with window-001, and F01. */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
  ]);
  project.scenes = [{ ...scene, openings: [window001()] }];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-04T09:30:00Z" }],
    ...WITH_A_TYPE,
    folders: { [FOLDER]: { project } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Fenster");
  return plan;
}

/** window-001 with the type F01 and a frame 11 cm deep of its own. */
async function overrideDepth(backend: MockBackendClient): Promise<void> {
  await backend.changeObjectParameters(["window-001"], [{ key: "typeRef", value: "window-type-001" }]);
  await backend.changeObjectParameters(["window-001"], [{ key: "frame.depth", value: 0.11 }]);
}

function click(plan: HTMLElement, at: Metres): void {
  const point = clientPoint(plan, at, CENTRE);
  fireEvent.pointerMove(plan, { ...point, pointerId: 1 });
  fireEvent.click(plan, point);
}

async function windowSettings(plan: HTMLElement): Promise<HTMLElement> {
  const point = clientPoint(plan, ON_WINDOW, CENTRE);
  click(plan, ON_WINDOW);
  fireEvent.dblClick(plan, point);
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  await within(dialog).findByRole("textbox", { name: "Breite (m)" });
  return dialog;
}

/** The value `key` of window-001 as the backend has it now. */
async function valueOf(backend: MockBackendClient, key: string) {
  const values = await backend.objectParameters(["window-001"]);
  return values.status === "ok" ? values.data.find((value) => value.key === key) : undefined;
}

test("the settings dialog marks a value the window overrides; „Auf Typ zurücksetzen“ at the field gives it the value of the type", async () => {
  const backend = musterhausBackend();
  const reset = vi.spyOn(backend, "resetToType");
  const plan = await openPlan(backend);
  await overrideDepth(backend);
  const dialog = await windowSettings(plan);

  const depth = within(dialog).getByRole("group", { name: "Rahmentiefe (m): überschrieben" });
  expect(within(depth).getByRole("textbox", { name: "Rahmentiefe (m)" })).toHaveValue("0.11");
  expect(within(dialog).queryByRole("group", { name: /Glasdicke.*überschrieben/ })).toBeNull();

  fireEvent.click(within(depth).getByRole("button", { name: "Auf Typ zurücksetzen" }));

  await waitFor(() =>
    expect(reset).toHaveBeenCalledExactlyOnceWith({ entityId: "window-001", key: "frame.depth" }),
  );
  await waitFor(() =>
    expect(within(dialog).getByRole("textbox", { name: "Rahmentiefe (m)" })).toHaveValue("0.09"),
  );
  expect(within(dialog).queryByRole("group", { name: /Rahmentiefe.*überschrieben/ })).toBeNull();
  expect((await valueOf(backend, "frame.depth"))?.origin).toBe("type");
});

test("„In Typ übernehmen“ at the field gives the type the value of the window", async () => {
  const backend = musterhausBackend();
  const take = vi.spyOn(backend, "takeIntoType");
  const plan = await openPlan(backend);
  await overrideDepth(backend);
  const dialog = await windowSettings(plan);

  const depth = within(dialog).getByRole("group", { name: "Rahmentiefe (m): überschrieben" });
  fireEvent.click(within(depth).getByRole("button", { name: "In Typ übernehmen" }));

  await waitFor(() =>
    expect(take).toHaveBeenCalledExactlyOnceWith({ entityId: "window-001", key: "frame.depth" }),
  );
  await waitFor(() =>
    expect(within(dialog).queryByRole("group", { name: /Rahmentiefe.*überschrieben/ })).toBeNull(),
  );
  expect(within(dialog).getByRole("textbox", { name: "Rahmentiefe (m)" })).toHaveValue("0.11");
  const lists = await backend.cadAttributes();
  const types = lists.status === "ok" ? lists.data.find(({ kind }) => kind === "windowType") : undefined;
  expect(types?.entries[0].values.find(({ key }) => key === "frame.depth")?.value).toBe(0.11);
});

test("the infobox marks an overridden value, with „Auf Typ zurücksetzen“ beside it", async () => {
  const backend = musterhausBackend();
  const reset = vi.spyOn(backend, "resetToType");
  const plan = await openPlan(backend);
  await overrideDepth(backend);

  click(plan, ON_WINDOW);

  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  const depth = await within(infobox).findByRole("group", { name: "Rahmentiefe: überschrieben" });
  expect(within(depth).getByRole("button", { name: "In Typ übernehmen" })).toBeVisible();
  fireEvent.click(within(depth).getByRole("button", { name: "Auf Typ zurücksetzen" }));

  await waitFor(() =>
    expect(reset).toHaveBeenCalledExactlyOnceWith({ entityId: "window-001", key: "frame.depth" }),
  );
  await waitFor(() =>
    expect(within(infobox).queryByRole("group", { name: /Rahmentiefe.*überschrieben/ })).toBeNull(),
  );
});

test("„Als Typ speichern“ in the Pet Palette of a window makes a type with the next code and the name typed", async () => {
  const backend = musterhausBackend();
  const save = vi.spyOn(backend, "saveAsType");
  const plan = await openPlan(backend);
  click(plan, ON_WINDOW);
  click(plan, ON_WINDOW);
  const palette = screen.getByRole("toolbar", { name: "Pet Palette" });

  fireEvent.click(within(palette).getByRole("button", { name: "Als Typ speichern" }));
  const dialog = await screen.findByRole("dialog", { name: "Als Typ speichern" });
  const name = within(dialog).getByRole("textbox", { name: "Name" });
  expect(name).toHaveValue("Neuer Fenstertyp");
  fireEvent.change(name, { target: { value: "Alu" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() =>
    expect(save).toHaveBeenCalledExactlyOnceWith({ entityId: "window-001", name: "Alu" }),
  );
  const lists = await backend.cadAttributes();
  const types = lists.status === "ok" ? lists.data.find(({ kind }) => kind === "windowType") : undefined;
  expect(types?.entries.map(({ id, name }) => [id, name])).toEqual([
    ["window-type-001", "Holz-Metall"],
    ["window-type-002", "Alu"],
  ]);
  expect(types?.entries[1].values.find(({ key }) => key === "code")?.value).toBe("F02");
  expect((await valueOf(backend, "typeRef"))?.value).toBe("window-type-002");
});
