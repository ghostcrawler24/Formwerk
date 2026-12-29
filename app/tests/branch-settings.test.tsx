import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import type { ObjectParameter, ParameterDefinition } from "../src/backend/BackendClient";
import type { MockBackendClient } from "../src/backend/MockBackendClient";
import { previewContent } from "../src/preview";
import { viewportContent } from "../src/viewport";
import {
  branchMenu,
  selectInPanel,
  twoWallsBackend,
  varianteHigherWithoutWall002,
  windowAndSlabBackend,
  withVariante,
} from "./branchSupport";
import { clientPoint, type Metres } from "./planSupport";

// Der Einstellungsdialog in der View auf einem anderen Model Branch (#472): Doppelklick, Strg+T
// und „Eigenschaften“ im Kontextmenü öffnen ihn im Grundriss mit den Werten des Branch, nur
// lesbar. Kein Weg aus ihm schreibt etwas.

/** On the body of wall-001, beside its axis. */
const ON_WALL_001: Metres = { x: 2, y: 0.04 };
/** On the body of wall-002 of {@link twoWallsBackend}. */
const ON_WALL_002: Metres = { x: 2, y: 3.04 };
/** In the opening of the door the tests put into wall-001 of {@link windowAndSlabBackend}. */
const IN_DOOR: Metres = { x: 4.2, y: 0.04 };
/** Inside slab-001 of {@link windowAndSlabBackend}. */
const IN_SLAB: Metres = { x: 12, y: 1.5 };

afterEach(() => {
  vi.restoreAllMocks();
});

/** The number of calls of `backend` that write from a settings dialog, from now on. */
function writesOf(backend: MockBackendClient): () => number {
  const calls = [
    vi.spyOn(backend, "changeObjectParameters").mockClear().mock,
    vi.spyOn(backend, "editSlabOutline").mockClear().mock,
    vi.spyOn(backend, "saveToolPresets").mockClear().mock,
    vi.spyOn(backend, "takeIntoType").mockClear().mock,
    vi.spyOn(backend, "resetToType").mockClear().mock,
    vi.spyOn(backend, "fitOpenings").mockClear().mock,
  ];
  return () => calls.reduce((sum, mock) => sum + mock.calls.length, 0);
}

/** Opens the view on variante; its floor plan once it shows `ids`. */
async function viewOnVariante(ids: readonly string[]): Promise<HTMLElement> {
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: "Grundriss Erdgeschoss · variante" });
  await waitFor(() => expect(viewportContent(view)?.objectIds).toEqual(expect.arrayContaining([...ids])));
  return view;
}

/** Where `at` lies on the screen in `view`, at what it shows now. */
function pointIn(view: HTMLElement, at: Metres) {
  return clientPoint(view, at, viewportContent(view)?.centre);
}

/** Double-clicks `at` in `view`, like the browser: two clicks, then the double click. */
function doubleClick(view: HTMLElement, at: Metres): void {
  const point = pointIn(view, at);
  fireEvent.click(view, point);
  fireEvent.click(view, point);
  fireEvent.dblClick(view, point);
}

function pressSettings(): void {
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
}

/** The settings dialog, once it has the field `label`. */
async function settingsDialog(label: string): Promise<HTMLElement> {
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  await waitFor(() => expect(dialog.querySelector(`[aria-label="${label}"]`)).not.toBeNull());
  return dialog;
}

/** Expects `dialog` only to look at: every field locked, the note, no button but „Schließen“. */
function expectOnlyToLookAt(dialog: HTMLElement): void {
  const fields = dialog.querySelectorAll<HTMLInputElement | HTMLSelectElement>("input, select");
  expect(fields.length).toBeGreaterThan(0);
  const open = [...fields].filter(
    (field) => !field.disabled && !(field instanceof HTMLInputElement && field.readOnly),
  );
  expect(open.map((field) => field.getAttribute("aria-label"))).toEqual([]);
  // `readonly` locks only fields to type in, no checkbox and no colour.
  for (const field of dialog.querySelectorAll<HTMLInputElement>("[type=checkbox], [type=color]")) {
    expect(field).toBeDisabled();
  }
  expect(within(dialog).getByRole("note")).toHaveTextContent("Nur lesbar: variante");
  const buttons = within(dialog)
    .getAllByRole<HTMLButtonElement>("button")
    .filter((button) => !button.disabled);
  expect(buttons.map((button) => button.textContent)).toEqual(["Schließen"]);
  expect(within(dialog).queryByRole("button", { name: "OK" })).toBeNull();
  expect(within(dialog).queryByRole("button", { name: "Abbrechen" })).toBeNull();
}

test("a double click, Strg+T and „Eigenschaften“ open the settings of a wall with its values on the branch, only to look at", async () => {
  const backend = twoWallsBackend();
  const values = vi.spyOn(backend, "branchObjectParameters");
  await varianteHigherWithoutWall002(backend);
  const writes = writesOf(backend);
  const view = await viewOnVariante(["wall-001"]);
  const ways: readonly (() => Promise<void> | void)[] = [
    () => doubleClick(view, ON_WALL_001),
    // The wall is still selected.
    pressSettings,
    async () => {
      fireEvent.contextMenu(view, { button: 2, ...pointIn(view, ON_WALL_001) });
      fireEvent.click(await screen.findByRole("menuitem", { name: "Eigenschaften" }));
    },
  ];

  for (const open of ways) {
    values.mockClear();
    await open();

    const dialog = await settingsDialog("Höhe (m)");
    // On variante wall-001 is 3 m high, on main 2.8 m.
    expect(within(dialog).getByRole("textbox", { name: "Höhe (m)" })).toHaveValue("3.00");
    expect(values).toHaveBeenCalledWith("variante", ["wall-001"]);
    expectOnlyToLookAt(dialog);

    fireEvent.click(within(dialog).getByRole("button", { name: "Schließen" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  }
  expect(writes()).toBe(0);
});

test("without a selection Strg+T opens nothing in the view on another branch", async () => {
  const backend = twoWallsBackend();
  await varianteHigherWithoutWall002(backend);
  await viewOnVariante(["wall-001"]);

  pressSettings();

  expect(screen.queryByRole("dialog")).toBeNull();
});

test("the settings of a wall that is only on the branch, and of several walls with „verschieden“", async () => {
  const backend = twoWallsBackend();
  await withVariante(backend, "Höher", async () => {
    const height = await backend.changeObjectParameters(["wall-001"], [{ key: "height", value: 3 }]);
    expect(height.status).toBe("ok");
  });
  expect((await backend.deleteObjects(["wall-002"])).status).toBe("ok");
  const view = await viewOnVariante(["wall-001", "wall-002"]);

  doubleClick(view, ON_WALL_002);

  let dialog = await settingsDialog("Höhe (m)");
  expect(within(dialog).getByRole("textbox", { name: "Höhe (m)" })).toHaveValue("2.80");
  expectOnlyToLookAt(dialog);
  fireEvent.click(within(dialog).getByRole("button", { name: "Schließen" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

  fireEvent.click(view, { ...pointIn(view, ON_WALL_001), shiftKey: true });
  await waitFor(() =>
    expect(viewportContent(view)?.highlightedIds).toEqual(
      expect.arrayContaining(["wall-001", "wall-002"]),
    ),
  );
  pressSettings();

  dialog = await settingsDialog("Höhe (m)");
  const height = within(dialog).getByRole("textbox", { name: "Höhe (m)" });
  expect(height).toHaveValue("");
  expect(height).toHaveAttribute("placeholder", "verschieden");
  expect(within(dialog).getByRole("textbox", { name: "Dicke (m)" })).toHaveValue("0.24");
  expectOnlyToLookAt(dialog);
});

test("the settings of a slab that is only on the branch, with its edge angles there", async () => {
  const backend = windowAndSlabBackend();
  await withVariante(backend, "Geneigt, dicker", async () => {
    const thickness = [{ key: "thickness", value: 0.3 }];
    expect((await backend.changeObjectParameters(["slab-001"], thickness)).status).toBe("ok");
    const leaning = await backend.editSlabOutline({
      slabId: "slab-001",
      ring: { kind: "outline" },
      operation: {
        kind: "setEdgeAngles",
        angles: [{ ring: { kind: "outline" }, edge: 1, angle: 20 }],
      },
    });
    expect(leaning.status === "ok" && leaning.data.status).toBe("accepted");
  });
  expect((await backend.deleteObjects(["slab-001"])).status).toBe("ok");
  const writes = writesOf(backend);
  const view = await viewOnVariante(["slab-001"]);

  doubleClick(view, IN_SLAB);

  const dialog = await settingsDialog("Funktion");
  expect(within(dialog).getByRole("textbox", { name: "Dicke (m)" })).toHaveValue("0.30");
  const edges = within(dialog).getByRole("group", { name: "Kanten" });
  expect(within(edges).getByRole("textbox", { name: "Kante 1 (°)" })).toHaveValue("");
  expect(within(edges).getByRole("textbox", { name: "Kante 2 (°)" })).toHaveValue("20");
  expect(within(dialog).getByRole("checkbox", { name: "Seiten einzeln" })).toBeDisabled();
  expectOnlyToLookAt(dialog);
  // Enter in a field sends the form of a dialog; here there is nothing to send.
  fireEvent.submit(dialog.querySelector("form")!);
  expect(writes()).toBe(0);
});

test("the settings of a window with the note that it reaches beyond its wall on the branch, without „In Wand einpassen“", async () => {
  const backend = windowAndSlabBackend();
  await withVariante(backend, "Breiter", async () => {
    // From 1 m along the wall 1.3 m to both sides: 0.3 m beyond its start.
    const width = [{ key: "width", value: 2.6 }];
    const wider = await backend.changeObjectParameters(["window-001"], width);
    expect(wider.status === "ok" && wider.data.status).toBe("accepted");
  });
  const writes = writesOf(backend);
  await viewOnVariante(["wall-001"]);
  await selectInPanel("window-001");

  pressSettings();

  const dialog = await settingsDialog("Breite (m)");
  expect(within(dialog).getByRole("textbox", { name: "Breite (m)" })).toHaveValue("2.60");
  expect(within(dialog).getByText("ragt aus der Wand heraus (Anfang)")).toBeInTheDocument();
  expect(within(dialog).queryByRole("button", { name: "In Wand einpassen" })).toBeNull();
  expectOnlyToLookAt(dialog);
  expect(writes()).toBe(0);
});

test("the settings of a door that is only on the branch, with its Door Type and direction of rotation there", async () => {
  const backend = windowAndSlabBackend();
  await withVariante(backend, "Haustür", async () => {
    const created = await backend.changeCadAttributes([
      {
        action: "create",
        kind: "doorType",
        settings: [
          { key: "code", value: "T09" },
          { key: "name", value: "Haustür" },
        ],
      },
    ]);
    expect(created.status === "ok" && created.data.status).toBe("accepted");
    const attributes = await backend.cadAttributes();
    const types =
      attributes.status === "ok" ? attributes.data.find(({ kind }) => kind === "doorType") : undefined;
    const door = await backend.createDoor({
      hostRef: "wall-001",
      distance: 4,
      anchor: "center",
      hingeSide: "left",
      swingSide: "right",
      parameters: [
        { key: "width", value: 1.1 },
        { key: "typeRef", value: types?.entries.find(({ name }) => name === "Haustür")?.id ?? "" },
      ],
    });
    expect(door.status === "ok" && door.data.status).toBe("accepted");
  });
  const writes = writesOf(backend);
  const view = await viewOnVariante(["wall-001"]);

  doubleClick(view, IN_DOOR);

  const dialog = await settingsDialog("Drehrichtung");
  expect(within(dialog).getByRole("textbox", { name: "Breite (m)" })).toHaveValue("1.10");
  expect(within(dialog).getByRole("combobox", { name: "Drehrichtung" })).toHaveDisplayValue("DIN links");
  expect(within(dialog).getByRole("combobox", { name: "Typ" })).toHaveDisplayValue("T09 Haustür");
  expectOnlyToLookAt(dialog);
  expect(writes()).toBe(0);
});

test("Layer, Assembly and Storey have the names of the branch, not those of the open project", async () => {
  const backend = twoWallsBackend();
  await withVariante(backend, "Andere Namen", async () => {
    const named = (id: string, name: string) => ({
      action: "change" as const,
      id,
      settings: [{ key: "name", value: name }],
    });
    const renamed = await backend.changeCadAttributes([
      named("layer-001", "Wände Variante"),
      named("assembly-002", "Innenwand Lehm"),
    ]);
    expect(renamed.status === "ok" && renamed.data.status).toBe("accepted");
    const storeys = await backend.changeStoreys([
      { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
      { id: null, name: "Dachgeschoss", elevation: 3, height: 3 },
    ]);
    expect(storeys.status === "ok" && storeys.data.status).toBe("accepted");
    const top = storeys.status === "ok" ? storeys.data.state.storeys[1].id : undefined;
    const set = await backend.changeObjectParameters(
      ["wall-001"],
      [
        { key: "structure", value: "assembly" },
        { key: "assemblyRef", value: "assembly-002" },
        { key: "topStorey", value: top ?? "" },
      ],
    );
    expect(set.status === "ok" && set.data.status).toBe("accepted");
  });
  const view = await viewOnVariante(["wall-001"]);

  doubleClick(view, ON_WALL_001);

  const dialog = await settingsDialog("Oberes Geschoss");
  for (const [field, name] of [
    ["Layer", "Wände Variante"],
    ["Aufbau", "Innenwand Lehm"],
    ["Oberes Geschoss", "Dachgeschoss"],
  ]) {
    expect(within(dialog).getByRole("combobox", { name: field })).toHaveDisplayValue(name);
  }
  expectOnlyToLookAt(dialog);
});

test("a value whose CAD Attribute is only on the branch has its name and preview there, and the preview folds out nothing", async () => {
  const backend = twoWallsBackend();
  let parquet = "";
  await withVariante(backend, "Parkett", async () => {
    const created = await backend.changeCadAttributes([
      {
        action: "create",
        kind: "surface",
        settings: [
          { key: "name", value: "Parkett" },
          { key: "color", value: "#a0703c" },
        ],
      },
    ]);
    expect(created.status === "ok" && created.data.status).toBe("accepted");
    const attributes = await backend.cadAttributes();
    const surfaces =
      attributes.status === "ok" ? attributes.data.find(({ kind }) => kind === "surface") : undefined;
    parquet = surfaces?.entries.find(({ name }) => name === "Parkett")?.id ?? "";
    expect(parquet).not.toBe("");
    const surface = [{ key: "surface", value: parquet }];
    const set = await backend.changeObjectParameters(["wall-001"], surface);
    expect(set.status === "ok" && set.data.status).toBe("accepted");
  });
  const view = await viewOnVariante(["wall-001"]);

  doubleClick(view, ON_WALL_001);

  const dialog = await settingsDialog("Alle Seiten");
  const surface = within(dialog).getByRole("combobox", { name: "Alle Seiten" });
  expect(surface).toHaveValue(parquet);
  expect(surface).toHaveDisplayValue("Parkett");
  const preview = within(dialog).getByRole("button", { name: "Alle Seiten mit Vorschau wählen" });
  await waitFor(() =>
    expect(previewContent(preview)).toEqual({
      kind: "surface",
      surfaceId: parquet,
      color: "#a0703c",
      texture: null,
    }),
  );
  expect(preview).toBeDisabled();
  fireEvent.click(preview);
  expect(within(dialog).queryByRole("listbox")).toBeNull();
  expectOnlyToLookAt(dialog);
});

test("every kind of field is locked: text, switch, colour, choices, tables and the grid of a table", async () => {
  const backend = twoWallsBackend();
  await varianteHigherWithoutWall002(backend);
  const view = await viewOnVariante(["wall-001"]);
  const field = (
    key: string,
    kind: ParameterDefinition["kind"],
    more: Partial<ParameterDefinition> = {},
  ): ParameterDefinition => ({
    key,
    label: key,
    group: "geometry",
    kind,
    attributeKind: null,
    options: [],
    optional: false,
    min: null,
    max: null,
    condition: null,
    columns: [],
    ...more,
  });
  const columns = [
    field("Name", "text"),
    field("Farbton", "color"),
    field("Aktiv", "switch", { detail: true }),
  ];
  const parameters = [
    field("Text", "text"),
    field("Zahl", "number"),
    field("Schalter", "switch"),
    field("Farbe", "color"),
    field("Auswahl", "choice", { options: [{ value: "a", label: "A" }] }),
    field("Stift", "pen"),
    field("Zeilen", "table", { columns }),
    field("Raster", "table", {
      columns: columns.map((column) => ({ ...column, detail: false })),
      grid: { label: "Name", color: "Farbton", title: "Name" },
    }),
  ];
  const rows = ["eins", "zwei"].map((name) => [
    { key: "Name", value: name },
    { key: "Farbton", value: "#112233" },
    { key: "Aktiv", value: true },
  ]);
  const values: ObjectParameter[] = [
    { key: "Text", value: "Wort", varied: false },
    { key: "Zahl", value: 7, varied: false },
    { key: "Schalter", value: true, varied: false },
    { key: "Farbe", value: "#445566", varied: false },
    { key: "Auswahl", value: "a", varied: false },
    { key: "Stift", value: 3, varied: false },
    { key: "Zeilen", value: rows, varied: false },
    { key: "Raster", value: rows, varied: false },
  ];
  vi.spyOn(backend, "branchParameterList").mockResolvedValue({ status: "ok", data: parameters });
  vi.spyOn(backend, "branchObjectParameters").mockResolvedValue({ status: "ok", data: values });

  doubleClick(view, ON_WALL_001);

  const dialog = await settingsDialog("Text");
  const open = [
    ...dialog.querySelectorAll<HTMLInputElement | HTMLSelectElement>("input, select"),
  ].filter(
    (input) =>
      !input.disabled &&
      !(input instanceof HTMLInputElement && input.type === "text" && input.readOnly),
  );
  expect(open.map((input) => input.getAttribute("aria-label"))).toEqual([]);
  expect(within(dialog).getByRole("textbox", { name: "Text" })).toHaveValue("Wort");
  expect(within(dialog).getByRole("combobox", { name: "Stift" })).toBeDisabled();
  for (const name of [
    "Zeile 1 nach unten",
    "Zeile 2 nach oben",
    "Zeile 1 entfernen",
    "Zeile hinzufügen",
  ]) {
    expect(within(dialog).getByRole("button", { name })).toBeDisabled();
  }
  // A row can still be chosen, to look at its details.
  fireEvent.click(within(dialog).getByRole("button", { name: "Zeile 2 wählen" }));
  expect(within(dialog).getByRole("group", { name: "Zeile 2" })).toBeInTheDocument();
  fireEvent.click(within(dialog).getByRole("button", { name: "zwei" }));
  expect(within(dialog).getByRole("group", { name: "Name zwei" })).toBeInTheDocument();
});
