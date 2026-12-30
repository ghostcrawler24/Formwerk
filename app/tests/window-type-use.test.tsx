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
import { viewportContent } from "../src/viewport";
import { findToolButton, showOtherPanels } from "./shellButtons";

// Fenster- und Türtypen im Gebrauch (#346): ein benutzter Typ lässt sich im Editor nach
// Rückfrage löschen und seine Fenster behalten die Werte; ein neues Projekt bringt den
// Standardsatz mit, ein bestehendes nicht; in *Suchen & Auswählen* wählt das Kriterium
// *Fenstertyp* bzw. *Türtyp* alle Fenster bzw. Türen eines Typs.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** An opening of wall-001, 1 m wide, centred `centre` m along it, from 0.9 m up to 2.1 m. */
function opening(entityId: string, kind: "window" | "door", centre: number): SceneOpening {
  return {
    entityId,
    hostId: "wall-001",
    kind,
    centerDistance: centre,
    width: 1,
    bottom: kind === "door" ? 0 : 0.9,
    top: kind === "door" ? 2.1 : 2.1,
    ends: [
      [centre - 0.5, 0],
      [centre + 0.5, 0],
    ],
    exteriorSide: "left",
    locked: false,
    aiAccess: "free",
  };
}

/**
 * The mock with Musterhaus: wall-001 from (0, 0) to (8, 0) with the windows window-001 to
 * window-003 and the door door-001, and the Window Type „F01 Holz-Metall“ (frame 9 cm deep)
 * and the Door Type „T01 Innentür“. window-001 and window-002 name F01, door-001 names T01.
 */
async function musterhausBackend(state: Omit<MockBackendState, "folders"> = {}) {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 8, y: 0 } },
  ]);
  project.scenes = [
    {
      ...scene,
      openings: [
        opening("window-001", "window", 1),
        opening("window-002", "window", 3),
        opening("window-003", "window", 5),
        opening("door-001", "door", 7),
      ],
    },
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-04T09:30:00Z" }],
    attributes: {
      windowType: [
        {
          id: "window-type-001",
          values: { code: "F01", name: "Holz-Metall", "frame.depth": 0.09 },
        },
      ],
      doorType: [{ id: "door-type-001", values: { code: "T01", name: "Innentür" } }],
    },
    ...state,
    folders: { [FOLDER]: { project } },
  });
}

/** Gives the openings of the open project their types, as the Infobox does. */
async function useTypes(backend: MockBackendClient) {
  for (const [id, type] of [
    ["window-001", "window-type-001"],
    ["window-002", "window-type-001"],
    ["door-001", "door-type-001"],
  ]) {
    await backend.changeObjectParameters([id], [{ key: "typeRef", value: type }]);
  }
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Fenster");
  return plan;
}

async function openEditor(
  name: string,
  backend: MockBackendClient,
  prepare: () => Promise<void> = () => Promise.resolve(),
): Promise<HTMLElement> {
  await openPlan(backend);
  await prepare();
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Attribute" }));
  fireEvent.click(screen.getByRole("menuitem", { name }));
  return screen.findByRole("dialog", { name });
}

test("a building material counts once per window, door and type that names it for a part (#613)", async () => {
  const backend = await musterhausBackend();
  await backend.openProject(FOLDER);
  const change = async (id: string, values: Record<string, string>) => {
    const settings = Object.entries(values).map(([key, value]) => ({ key, value }));
    const result = await backend.changeObjectParameters([id], settings);
    expect(result).toMatchObject({ status: "ok", data: { status: "accepted" } });
  };
  const usages = async (id: string) => {
    const lists = await backend.cadAttributes();
    if (lists.status === "error") {
      throw new Error(lists.error.message);
    }
    return lists.data
      .find(({ kind }) => kind === "buildingMaterial")
      ?.entries.find((entry) => entry.id === id)?.usages;
  };
  const before = await usages("material-002");

  // Two parts of one window count once.
  await change("window-003", {
    "frame.materialRef": "material-002",
    "glazing.materialRef": "material-002",
  });
  expect(await usages("material-002")).toBe((before ?? 0) + 1);

  await change("door-001", { "leaf.materialRef": "material-002" });
  expect(await usages("material-002")).toBe((before ?? 0) + 2);

  // With its type the door loses what it had of its own; the type counts, not the windows that
  // take the material from it.
  await useTypes(backend);
  expect(await usages("material-002")).toBe((before ?? 0) + 1);
  const typed = await backend.changeCadAttributes([
    {
      action: "change",
      id: "window-type-001",
      settings: [{ key: "frame.materialRef", value: "material-002" }],
    },
  ]);
  expect(typed).toMatchObject({ status: "ok", data: { status: "accepted" } });
  expect(await usages("material-002")).toBe((before ?? 0) + 2);
});

test("a used window type can be deleted after a question, and its windows keep its values", async () => {
  const backend = await musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const dialog = await openEditor("Fenstertypen", backend, () => useTypes(backend));
  const entries = within(dialog).getByRole("listbox", { name: "Einträge" });
  fireEvent.click(await within(entries).findByRole("option", { name: /F01 Holz-Metall/ }));

  const remove = within(dialog).getByRole("button", { name: "Löschen" });
  expect(remove).toBeEnabled();
  fireEvent.click(remove);

  const question = within(dialog).getByRole("group", { name: "Löschen bestätigen" });
  expect(question).toHaveTextContent("F01 Holz-Metall");
  expect(question).toHaveTextContent("2 Fenstern");
  // „Abbrechen“ keeps the type.
  fireEvent.click(within(question).getByRole("button", { name: "Abbrechen" }));
  expect(within(dialog).queryByRole("group", { name: "Löschen bestätigen" })).toBeNull();
  expect(within(entries).getByRole("option", { name: /F01 Holz-Metall/ })).toBeVisible();

  fireEvent.click(within(dialog).getByRole("button", { name: "Löschen" }));
  fireEvent.click(
    within(within(dialog).getByRole("group", { name: "Löschen bestätigen" })).getByRole("button", {
      name: "Löschen",
    }),
  );
  expect(within(entries).queryByRole("option", { name: /F01/ })).toBeNull();
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() =>
    expect(change).toHaveBeenCalledExactlyOnceWith([{ action: "delete", id: "window-type-001" }]),
  );
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Fenstertypen" })).toBeNull());
  const values = await backend.objectParameters(["window-002"]);
  const value = (key: string) =>
    values.status === "ok" ? values.data.find((parameter) => parameter.key === key)?.value : null;
  expect(value("typeRef")).toBeNull();
  expect(value("frame.depth")).toBe(0.09);
  // The door has its own type and keeps it.
  const door = await backend.objectParameters(["door-001"]);
  expect(
    door.status === "ok" && door.data.find((parameter) => parameter.key === "typeRef")?.value,
  ).toBe("door-type-001");
});

test("an unused type is deleted without a question", async () => {
  const backend = await musterhausBackend();
  const dialog = await openEditor("Türtypen", backend);

  fireEvent.click(within(dialog).getByRole("button", { name: "Löschen" }));

  expect(within(dialog).queryByRole("group", { name: "Löschen bestätigen" })).toBeNull();
  expect(within(dialog).queryByRole("option", { name: /T01/ })).toBeNull();
});

test("a new project brings the window types F01 to F03 and the door types T01 to T03, an existing one does not", async () => {
  const backend = new MockBackendClient({
    recentProjects: [],
    folders: { "C:\\Neu": { files: [] }, [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
  });

  await backend.createProject("C:\\Neu");
  const lists = await backend.cadAttributes();
  const codes = (kind: string) =>
    lists.status === "ok"
      ? lists.data
          .find((list) => list.kind === kind)
          ?.entries.map((entry) => entry.values.find(({ key }) => key === "code")?.value)
      : null;
  expect(codes("windowType")).toEqual(["F01", "F02", "F03"]);
  expect(codes("doorType")).toEqual(["T01", "T02", "T03"]);
  const names = lists.status === "ok" ? lists.data.find((list) => list.kind === "windowType") : null;
  expect(names?.entries.map((entry) => entry.values.find(({ key }) => key === "name")?.value)).toEqual([
    "Holz-Metall 1-flüglig",
    "Holz-Metall 2-flüglig",
    "Festverglasung",
  ]);

  await backend.openProject(FOLDER);
  const existing = await backend.cadAttributes();
  expect(
    existing.status === "ok" &&
      existing.data.find((list) => list.kind === "windowType")?.entries.length,
  ).toBe(0);
});

/** Adds a row with „Kriterium hinzufügen“ and sets its field, operator and value. */
function addRow(field: string, operator: string, value: string): void {
  const search = screen.getByRole("region", { name: "Suchen & Auswählen" });
  fireEvent.click(within(search).getByRole("button", { name: "Kriterium hinzufügen" }));
  const rows = within(search).getAllByRole("listitem");
  const row = rows[rows.length - 1];
  fireEvent.change(within(row).getByRole("combobox", { name: "Feld" }), { target: { value: field } });
  fireEvent.change(within(row).getByRole("combobox", { name: "Vergleich" }), {
    target: { value: operator },
  });
  fireEvent.change(within(row).getByRole("combobox", { name: "Wert" }), { target: { value } });
}

test("the criterion Fenstertyp selects all windows of a type and Türtyp all doors of one", async () => {
  const backend = await musterhausBackend();
  const select = vi.spyOn(backend, "selectByCriteria");
  const plan = await openPlan(backend);
  await useTypes(backend);
  await showOtherPanels();
  const search = screen.getByRole("region", { name: "Suchen & Auswählen" });
  // Only the new row: „Typ ist Wand“ goes.
  fireEvent.click(within(search).getByRole("button", { name: "Kriterium entfernen" }));

  addRow("windowType", "is", "window-type-001");
  const row = within(search).getAllByRole("listitem")[0];
  expect(within(row).getByRole("combobox", { name: "Wert" })).toHaveDisplayValue("F01 Holz-Metall");
  fireEvent.click(within(search).getByRole("button", { name: "Auswählen" }));

  await waitFor(() =>
    expect(select).toHaveBeenCalledWith(
      [{ field: "windowType", operator: "is", value: "window-type-001" }],
      "storey-ground",
      null,
    ),
  );
  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual(["window-001", "window-002"]),
  );
  expect(within(search).getByRole("status")).toHaveTextContent("2 Treffer");

  fireEvent.click(within(search).getByRole("button", { name: "Kriterium entfernen" }));
  addRow("doorType", "is", "door-type-001");
  fireEvent.click(within(search).getByRole("button", { name: "Auswählen" }));

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["door-001"]));
});
