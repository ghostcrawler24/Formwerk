import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return project;
}

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/** Opens Musterhaus and the menu „Attribute“. */
async function openAttributesMenu(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  const banner = screen.getByRole("banner");
  fireEvent.click(await within(banner).findByRole("button", { name: "Attribute" }));
}

/** Opens the editor `name` of the menu „Attribute“; the editor once `first` is listed. */
async function openEditor(
  backend: MockBackendClient,
  name: string,
  first: RegExp,
): Promise<HTMLElement> {
  await openAttributesMenu(backend);
  fireEvent.click(screen.getByRole("menuitem", { name }));
  const dialog = await screen.findByRole("dialog", { name });
  await within(within(dialog).getByRole("listbox", { name: "Einträge" })).findByRole("option", {
    name: first,
  });
  return dialog;
}

test("the menu Attribute has an editor for each of the eight kinds", async () => {
  await openAttributesMenu(musterhausBackend());

  expect(screen.getAllByRole("menuitem").map((item) => item.textContent)).toEqual([
    "Layer",
    "Stifte",
    "Schraffur-Muster",
    "Baustoffe",
    "Oberflächen",
    "Aufbauten",
    "Linientypen",
    "Layer-Kombinationen",
    // The panel „Ebenen“ (#174), no editor.
    "Ebenen",
    // The panel „Oberflächen-Katalog“ (#189).
    "Oberflächen-Katalog",
  ]);
});

test("the layers of an assembly can be reordered, changed and added, with the total thickness and their cells that are no column", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const dialog = await openEditor(backend, "Aufbauten", /Außenwand verputzt/);

  expect(within(dialog).getByText("Gesamtdicke: 0.37 m")).toBeInTheDocument();
  const layers = within(dialog).getByRole("table", { name: "Schichten" });
  expect(within(layers).getAllByRole("row")).toHaveLength(4);
  expect(within(layers).getByRole("textbox", { name: "Dicke (m) in Zeile 2" })).toHaveValue("0.30");

  fireEvent.click(within(layers).getByRole("button", { name: "Zeile 1 nach unten" }));
  fireEvent.change(within(layers).getByRole("textbox", { name: "Dicke (m) in Zeile 3" }), {
    target: { value: "0.1" },
  });
  expect(within(dialog).getByText("Gesamtdicke: 0.42 m")).toBeInTheDocument();
  fireEvent.click(within(dialog).getByRole("button", { name: "Zeile hinzufügen" }));
  fireEvent.change(within(layers).getByRole("textbox", { name: "Dicke (m) in Zeile 4" }), {
    target: { value: "0.01" },
  });
  // The Schichtart of each layer is a choice (#179); a new layer starts as core.
  const kind = within(layers).getByRole("combobox", { name: "Schichtart in Zeile 4" });
  expect(within(kind).getAllByRole("option").map((option) => option.textContent)).toEqual([
    "Kern",
    "andere Schicht",
    "Endbearbeitung",
  ]);
  expect(kind).toHaveValue("core");
  fireEvent.change(kind, { target: { value: "finish" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Aufbauten" })).toBeNull());
  // A row read from the core goes back with its position `row`, the cell that is no column,
  // wherever it moved, so the core keeps its other fields; a new row has none (#168). The
  // pens and Line Types of the boundary and end lines stay empty (#180).
  const row = (material: string, thickness: number, kind: string, position?: number) => [
    { key: "materialRef", value: material },
    { key: "thickness", value: thickness },
    { key: "kind", value: kind },
    { key: "boundaryPen", value: null },
    { key: "boundaryLineTypeRef", value: null },
    { key: "endPen", value: null },
    { key: "endLineTypeRef", value: null },
    // The orientation of the cut hatch stays empty too (#195).
    { key: "hatchOrientation", value: null },
    ...(position === undefined ? [] : [{ key: "row", value: position }]),
  ];
  expect(change).toHaveBeenCalledWith([
    {
      action: "change",
      id: "assembly-001",
      settings: [
        {
          key: "layers",
          value: [
            row("material-002", 0.3, "core", 1),
            row("material-001", 0.015, "finish", 0),
            row("material-001", 0.1, "finish", 2),
            row("material-001", 0.01, "finish"),
          ],
        },
      ],
    },
  ]);
});

test("a pen whose width is no positive number greys out OK; its number cannot change (#185)", async () => {
  const dialog = await openEditor(musterhausBackend(), "Stifte", /Standard/);
  const pen = within(dialog).getByRole("group", { name: "Nummer 1" });
  const width = within(pen).getByRole("textbox", { name: "Dicke (mm)" });
  expect(width).toHaveValue("0.13");
  expect(within(pen).queryByRole("textbox", { name: "Nummer" })).toBeNull();

  fireEvent.change(width, { target: { value: "0" } });

  expect(width).toHaveAttribute("aria-invalid", "true");
  expect(within(dialog).getByRole("button", { name: "OK" })).toBeDisabled();
});

test("a building material gets another hatch pattern and priority, a surface a texture", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const dialog = await openEditor(backend, "Baustoffe", /Beton/);

  fireEvent.change(within(dialog).getByRole("combobox", { name: "Schnittschraffur" }), {
    target: { value: "hatch-001" },
  });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Verschneidungspriorität" }), {
    target: { value: "850" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(change).toHaveBeenCalledTimes(1));
  expect(change).toHaveBeenCalledWith([
    {
      action: "change",
      id: "material-001",
      settings: [
        { key: "cutHatchRef", value: "hatch-001" },
        { key: "priority", value: 850 },
      ],
    },
  ]);
});

test("the hatch pattern editor shows the line families only for lines", async () => {
  const dialog = await openEditor(musterhausBackend(), "Schraffur-Muster", /Vollfläche/);
  expect(within(dialog).queryByRole("table", { name: "Linienscharen" })).toBeNull();

  fireEvent.change(within(dialog).getByRole("combobox", { name: "Art" }), {
    target: { value: "lines" },
  });

  expect(within(dialog).getByRole("table", { name: "Linienscharen" })).toBeInTheDocument();
  expect(within(dialog).getByRole("button", { name: "OK" })).toBeEnabled();
});

test("a surface has a colour field and a supplied texture to choose", async () => {
  const dialog = await openEditor(musterhausBackend(), "Oberflächen", /Beton/);

  expect(within(dialog).getByLabelText("Farbe")).toHaveAttribute("type", "color");
  expect(within(dialog).getByLabelText("Farbe")).toHaveValue("#a6a6a6");
  const texture = within(dialog).getByRole("combobox", { name: "Textur" });
  expect(within(texture).getByRole("option", { name: "Ziegel" })).toBeInTheDocument();
});

test("a surface glows in a colour and strength, and takes its transparency from the texture only with a texture", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const dialog = await openEditor(backend, "Oberflächen", /Beton/);
  const texture = within(dialog).getByRole("combobox", { name: "Textur" });
  const alpha = () =>
    within(dialog).queryByRole("checkbox", { name: "Transparenz aus der Textur" });
  expect(alpha()).toBeInTheDocument();
  expect(alpha()).not.toBeChecked();

  fireEvent.change(texture, { target: { value: "" } });
  expect(alpha()).toBeNull();
  fireEvent.change(texture, { target: { value: "builtin:lochblech" } });
  fireEvent.click(alpha()!);
  fireEvent.change(within(dialog).getByLabelText("Leuchtfarbe"), {
    target: { value: "#ffcc00" },
  });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Leuchtstärke" }), {
    target: { value: "2.5" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(change).toHaveBeenCalledTimes(1));
  expect(change).toHaveBeenCalledWith([
    {
      action: "change",
      id: "surface-001",
      settings: [
        { key: "texture", value: "builtin:lochblech" },
        { key: "textureAlpha", value: true },
        { key: "emission.color", value: "#ffcc00" },
        { key: "emission.strength", value: 2.5 },
      ],
    },
  ]);
});

test("a hidden layer takes its walls out of the floor plan, and showing it again brings them back", async () => {
  await openAttributesMenu(musterhausBackend());
  fireEvent.click(screen.getByRole("menuitem", { name: "Layer" }));
  const cancel = within(await screen.findByRole("dialog", { name: "Layer" })).getByRole("button", {
    name: "Abbrechen",
  });
  fireEvent.click(cancel);
  const plan = screen.getByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]);

  /** „Sichtbar“ of the Layer „Wand“ set to `visible` in its editor, OK. */
  const setVisible = async (visible: boolean) => {
    fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Attribute" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "Layer" }));
    const dialog = await screen.findByRole("dialog", { name: "Layer" });
    const entries = within(dialog).getByRole("listbox", { name: "Einträge" });
    fireEvent.click(await within(entries).findByRole("option", { name: /Wand/ }));
    const checkbox = within(dialog).getByRole("checkbox", { name: "Sichtbar" });
    if ((checkbox as HTMLInputElement).checked !== visible) {
      fireEvent.click(checkbox);
    }
    fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Layer" })).toBeNull());
  };

  await setVisible(false);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));

  await setVisible(true);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
});

test("each pen has a description, edited beside the grid of pens (#184, #185)", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const dialog = await openEditor(backend, "Stifte", /Standard/);
  const pen = within(dialog).getByRole("group", { name: "Nummer 1" });
  const description = within(pen).getByRole("textbox", { name: "Beschreibung" });
  expect(description).toHaveValue("Kontur und Schraffur");

  fireEvent.change(description, { target: { value: "Schnitt fein" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(change).toHaveBeenCalledTimes(1));
  const [edits] = change.mock.calls[0];
  const [edit] = edits;
  expect(edit).toMatchObject({ action: "change", id: "pen-set-001" });
  const rows = edit.action === "change" ? edit.settings[0].value : null;
  expect(Array.isArray(rows) ? rows[0] : null).toEqual([
    { key: "number", value: 1 },
    { key: "color", value: "#000000" },
    { key: "width", value: 0.13 },
    { key: "description", value: "Schnitt fein" },
    { key: "row", value: 0 },
  ]);
});

test("Neu offers the supplied pen sets and starts a new one from the chosen set (#184)", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const dialog = await openEditor(backend, "Stifte", /Standard/);

  fireEvent.click(within(dialog).getByRole("button", { name: "Neu" }));
  const menu = await screen.findByRole("menu", { name: "Neu aus mitgeliefertem Set" });
  expect(within(menu).getAllByRole("menuitem").map((item) => item.textContent)).toEqual([
    "Standard",
    "Graustufen",
    "Entwurf",
  ]);
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Graustufen" }));

  const entries = within(dialog).getByRole("listbox", { name: "Einträge" });
  expect(within(entries).getByRole("option", { name: "Graustufen" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  expect(screen.queryByRole("menu", { name: "Neu aus mitgeliefertem Set" })).toBeNull();
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Stifte" })).toBeNull());
  const [[edits]] = change.mock.calls;
  expect(edits).toHaveLength(1);
  expect(edits[0]).toMatchObject({ action: "create", kind: "penSet" });
  const settings = edits[0].action === "create" ? edits[0].settings : [];
  expect(settings[0]).toEqual({ key: "name", value: "Graustufen" });
  const greyPens = settings[1]?.value;
  // The colours of the pens 1, 2 and 9 of the 255.
  expect(Array.isArray(greyPens) ? greyPens.length : null).toBe(255);
  expect(Array.isArray(greyPens) ? [0, 1, 8].map((index) => greyPens[index][1]) : null).toEqual([
    { key: "color", value: "#000000" },
    { key: "color", value: "#666666" },
    { key: "color", value: "#ffffff" },
  ]);
});

test("the last pen set cannot be deleted (#184)", async () => {
  const dialog = await openEditor(musterhausBackend(), "Stifte", /Standard/);
  const remove = within(dialog).getByRole("button", { name: "Löschen" });
  expect(remove).toBeDisabled();
  expect(remove).toHaveAttribute("title", "Ein Projekt braucht mindestens ein Stiftset");

  fireEvent.click(within(dialog).getByRole("button", { name: "Neu" }));
  fireEvent.click(await screen.findByRole("menuitem", { name: "Entwurf" }));
  expect(remove).toBeEnabled();
  const entries = within(dialog).getByRole("listbox", { name: "Einträge" });
  fireEvent.click(within(entries).getByRole("option", { name: "Standard" }));
  fireEvent.click(remove);

  expect(within(entries).getAllByRole("option").map((option) => option.textContent)).toEqual([
    "Entwurf",
  ]);
  expect(remove).toBeDisabled();
});
