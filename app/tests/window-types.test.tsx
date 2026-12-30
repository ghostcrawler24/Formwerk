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
import { previewContent } from "../src/preview";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Fenster- und Türtypen (#344): die Editoren *Attribute › Fenstertypen* und *Türtypen* aus der
// Parameterliste, ein neuer Typ mit dem nächsten Kürzel, und die Auswahl *Typ* mit Vorschau in
// der Infobox eines Fensters, das dann die Werte seines Typs übernimmt.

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
    locked: false,
    aiAccess: "free",
  };
}

/**
 * The mock with Musterhaus: wall-001 from (0, 0) to (6, 0) with window-001, and `state`, e.g.
 * the Window Type „F01 Holz-Metall“ with a frame 9 cm deep.
 */
function musterhausBackend(state: Omit<MockBackendState, "folders"> = {}): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
  ]);
  project.scenes = [{ ...scene, openings: [window001()] }];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-04T09:30:00Z" }],
    ...state,
    folders: { [FOLDER]: { project } },
  });
}

const WITH_A_TYPE: Omit<MockBackendState, "folders"> = {
  attributes: {
    windowType: [
      {
        id: "window-type-001",
        values: { code: "F01", name: "Holz-Metall", "frame.depth": 0.09, division: true },
      },
    ],
    doorType: [{ id: "door-type-001", values: { code: "T01", name: "Innentür" } }],
  },
};

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Fenster");
  return plan;
}

/** Opens the editor `name` of the menu „Attribute“. */
async function openEditor(name: string, backend: MockBackendClient): Promise<HTMLElement> {
  await openPlan(backend);
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Attribute" }));
  fireEvent.click(screen.getByRole("menuitem", { name }));
  return screen.findByRole("dialog", { name });
}

test("a new window type gets the next code, a name and the values of a window without its size", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const dialog = await openEditor("Fenstertypen", backend);
  const entries = within(dialog).getByRole("listbox", { name: "Einträge" });

  fireEvent.click(within(dialog).getByRole("button", { name: "Neu" }));

  expect(await within(entries).findByRole("option", { name: "F01 Neuer Fenstertyp" })).toBeVisible();
  expect(within(dialog).getByRole("textbox", { name: "Kürzel" })).toHaveValue("F01");
  expect(within(dialog).queryByRole("textbox", { name: "Breite (m)" })).toBeNull();
  expect(within(dialog).queryByRole("textbox", { name: "Brüstungshöhe (m)" })).toBeNull();
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "Holz-Metall" },
  });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Rahmentiefe (m)" }), {
    target: { value: "0.09" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(change).toHaveBeenCalledTimes(1));
  const [[edit]] = change.mock.calls[0];
  expect(edit).toMatchObject({ action: "create", kind: "windowType" });
  const settings = edit.action === "create" ? edit.settings : [];
  // The code is the core's to give: the next free one.
  expect(settings.some(({ key }) => key === "code")).toBe(false);
  expect(settings).toContainEqual({ key: "name", value: "Holz-Metall" });
  expect(settings).toContainEqual({ key: "frame.depth", value: 0.09 });
  const lists = await backend.cadAttributes();
  const types = lists.status === "ok" ? lists.data.find(({ kind }) => kind === "windowType") : null;
  expect(types?.entries.map(({ id, values }) => [id, values.find(({ key }) => key === "code")?.value])).toEqual([
    ["window-type-001", "F01"],
  ]);
});

test("the door types have their own editor with the values of a door", async () => {
  const dialog = await openEditor("Türtypen", musterhausBackend(WITH_A_TYPE));

  const entries = within(dialog).getByRole("listbox", { name: "Einträge" });
  expect(await within(entries).findByRole("option", { name: "T01 Innentür" })).toBeVisible();
  expect(within(dialog).getByRole("textbox", { name: "Blattdicke (m)" })).toHaveValue("0.04");
  expect(within(dialog).queryByRole("combobox", { name: "Bandseite" })).toBeNull();
});

test("a new door type gets the next code T0n, a name and the values of a door", async () => {
  const backend = musterhausBackend(WITH_A_TYPE);
  const change = vi.spyOn(backend, "changeCadAttributes");
  const dialog = await openEditor("Türtypen", backend);
  const entries = within(dialog).getByRole("listbox", { name: "Einträge" });
  await within(entries).findByRole("option", { name: "T01 Innentür" });

  fireEvent.click(within(dialog).getByRole("button", { name: "Neu" }));

  expect(await within(entries).findByRole("option", { name: "T02 Neuer Türtyp" })).toBeVisible();
  expect(within(dialog).getByRole("textbox", { name: "Kürzel" })).toHaveValue("T02");
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "Wohnungseingang" },
  });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Blattdicke (m)" }), {
    target: { value: "0.068" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(change).toHaveBeenCalledTimes(1));
  const [[edit]] = change.mock.calls[0];
  expect(edit).toMatchObject({ action: "create", kind: "doorType" });
  const settings = edit.action === "create" ? edit.settings : [];
  expect(settings).toContainEqual({ key: "name", value: "Wohnungseingang" });
  expect(settings).toContainEqual({ key: "leaf.thickness", value: 0.068 });
  const lists = await backend.cadAttributes();
  const types = lists.status === "ok" ? lists.data.find(({ kind }) => kind === "doorType") : null;
  expect(types?.entries.map(({ id, values }) => [id, values.find(({ key }) => key === "code")?.value])).toEqual([
    ["door-type-001", "T01"],
    ["door-type-002", "T02"],
  ]);
});

test("a window gets its type in the infobox, a choice with preview, and takes its values", async () => {
  const backend = musterhausBackend(WITH_A_TYPE);
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);

  fireEvent.pointerMove(plan, { ...clientPoint(plan, ON_WINDOW, CENTRE), pointerId: 1 });
  fireEvent.click(plan, clientPoint(plan, ON_WINDOW, CENTRE));

  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  const choice = await within(infobox).findByRole("combobox", { name: "Typ" });
  expect(choice).toHaveValue("");
  fireEvent.click(within(infobox).getByRole("button", { name: "Typ mit Vorschau wählen" }));
  const list = await screen.findByRole("listbox", { name: "Typ" });
  const option = within(list).getByRole("option", { name: "F01 Holz-Metall" });
  expect(previewContent(option)).toMatchObject({ kind: "windowType", columns: 1 });
  fireEvent.click(option);

  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["window-001"], [{ key: "typeRef", value: "window-type-001" }]),
  );
  const values = await backend.objectParameters(["window-001"]);
  const value = (key: string) =>
    values.status === "ok" ? values.data.find((parameter) => parameter.key === key)?.value : null;
  expect(value("typeRef")).toBe("window-type-001");
  expect(value("frame.depth")).toBe(0.09);
  expect(value("division")).toBe(true);
  expect(value("width")).toBe(1.2);
});

// Like `opening_details.rs` of the kernel (#638).
test("a Building Material only a part of a window or a type names is used and cannot be deleted", async () => {
  const backend = musterhausBackend(WITH_A_TYPE);
  await openPlan(backend);
  const usages = async () => {
    const lists = await backend.cadAttributes();
    const materials =
      lists.status === "ok" ? lists.data.find(({ kind }) => kind === "buildingMaterial") : null;
    return materials?.entries.find(({ id }) => id === "material-001")?.usages;
  };
  expect(await usages()).toBe(0);

  await backend.changeObjectParameters(
    ["window-001"],
    [
      { key: "frame.materialRef", value: "material-001" },
      { key: "glazing.materialRef", value: "material-001" },
    ],
  );
  expect(await usages()).toBe(1);
  await backend.changeCadAttributes([
    {
      action: "change",
      id: "door-type-001",
      settings: [{ key: "leaf.materialRef", value: "material-001" }],
    },
  ]);
  expect(await usages()).toBe(2);

  const deleted = await backend.changeCadAttributes([{ action: "delete", id: "material-001" }]);
  expect(deleted.status === "ok" && deleted.data.status).toBe("blocked");
  expect(deleted.status === "ok" && deleted.data.report.map(({ message }) => message)).toEqual(
    expect.arrayContaining([
      "window window-001 parameters.frame.materialRef references missing Building Material material-001",
      "Door Type door-type-001 values.leaf.materialRef references missing Building Material material-001",
    ]),
  );
});
