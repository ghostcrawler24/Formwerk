import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { previewContent, type AttributePreview, type PreviewHatch } from "../src/preview";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// The previews in the lists to choose from (#186): what each shows, as data.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001 on y = 0 and wall-002 on y = 3, each 4 m along x; the plan shows wall-001 at y ≈ 522 px. */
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

/** On wall-001, away from its snap points. */
const ON_WALL_001: Metres = { x: 1.325, y: 0 };

/** The middle of the view in {@link musterhaus}: the middle of the walls. */
const CENTRE: Metres = { x: 2, y: 1.5 };

/** Where `point` lies on the screen in the plan of {@link musterhaus}. */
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

/** Opens the settings of wall-001 with a double click; the dialog once its fields are there. */
async function wallSettings(plan: HTMLElement): Promise<HTMLElement> {
  fireEvent.click(plan, at(plan, ON_WALL_001));
  fireEvent.click(plan, at(plan, ON_WALL_001));
  fireEvent.dblClick(plan, at(plan, ON_WALL_001));
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  await within(dialog).findByRole("textbox", { name: "Höhe (m)" });
  return dialog;
}

/** Opens the editor `name` of the menu „Attribute“; the editor once `first` is listed. */
async function openEditor(name: string, first: RegExp): Promise<HTMLElement> {
  await openPlan(musterhausBackend());
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Attribute" }));
  fireEvent.click(screen.getByRole("menuitem", { name }));
  const dialog = await screen.findByRole("dialog", { name });
  await within(within(dialog).getByRole("listbox", { name: "Einträge" })).findByRole("option", {
    name: first,
  });
  return dialog;
}

/** The button of the field `label` in `within` that shows the preview and opens the list. */
function previewButton(container: HTMLElement, label: string): HTMLElement {
  return within(container).getByRole("button", { name: `${label} mit Vorschau wählen` });
}

/** What the button of the field `label` previews, once the attributes are loaded. */
async function shownPreview(
  container: HTMLElement,
  label: string,
): Promise<AttributePreview | null | undefined> {
  const button = previewButton(container, label);
  await waitFor(() => expect(previewContent(button)).not.toBeUndefined());
  return previewContent(button);
}

/** Opens the list with previews of the field `label`; the list. */
function openList(container: HTMLElement, label: string): HTMLElement {
  fireEvent.click(previewButton(container, label));
  return within(container).getByRole("listbox", { name: label });
}

/** Each option of `list` with what its preview shows. */
function listed(list: HTMLElement): [string | null, AttributePreview | null | undefined][] {
  return within(list)
    .getAllByRole("option")
    .map((option) => [option.textContent, previewContent(option)]);
}

/** The mock's hatch pattern hatch-002 (45°, 2 mm on paper) with pen 1 over pen 9. */
const HATCH_45: PreviewHatch = {
  hatchPatternId: "hatch-002",
  kind: "lines",
  lines: [{ angle: 45, spacing: 2, offset: 0 }],
  scale: "paper",
  foreground: "#000000",
  background: "#ffffff",
  opacity: 100,
};

/** The section of an Assembly of the mock: its layers of Beton and Mauerwerk. */
function assemblySection(id: string, layers: readonly [string, number][]): AttributePreview {
  return {
    kind: "assembly",
    assemblyId: id,
    layers: layers.map(([materialId, thickness]) => ({ materialId, thickness, hatch: HATCH_45 })),
  };
}

const OUTER_WALL = assemblySection("assembly-001", [
  ["material-001", 0.015],
  ["material-002", 0.3],
  ["material-001", 0.05],
]);
const INNER_WALL = assemblySection("assembly-002", [
  ["material-001", 0.015],
  ["material-002", 0.115],
  ["material-001", 0.015],
]);

test("the field „Aufbau“ of the settings dialog previews the chosen Assembly as a section of its layers with their hatches; its list previews each, and a click takes one as before", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const dialog = await wallSettings(await openPlan(backend));
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Dicke oder Aufbau" }), {
    target: { value: "assembly" },
  });
  const assembly = within(dialog).getByRole("combobox", { name: "Aufbau" });
  fireEvent.change(assembly, { target: { value: "assembly-001" } });

  expect(await shownPreview(dialog, "Aufbau")).toEqual(OUTER_WALL);

  const list = openList(dialog, "Aufbau");
  expect(listed(list)).toEqual([
    ["Außenwand verputzt", OUTER_WALL],
    ["Innenwand", INNER_WALL],
  ]);
  expect(within(list).getByRole("option", { name: "Außenwand verputzt" })).toHaveAttribute(
    "aria-selected",
    "true",
  );

  fireEvent.click(within(list).getByRole("option", { name: "Innenwand" }));

  expect(assembly).toHaveValue("assembly-002");
  expect(within(dialog).queryByRole("listbox", { name: "Aufbau" })).toBeNull();
  expect(previewContent(previewButton(dialog, "Aufbau"))).toEqual(INNER_WALL);
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(
    ["wall-001"],
    [
      { key: "structure", value: "assembly" },
      { key: "assemblyRef", value: "assembly-002" },
    ],
  );
});

test("the list of a Line Type previews a piece of each line, takes one by the keyboard, keeps „–“ choosable where none is allowed, and Escape closes it without a change", async () => {
  const dialog = await wallSettings(await openPlan(musterhausBackend()));
  const lineType = within(dialog).getByRole("combobox", { name: "Linientyp der Kontur" });
  expect(lineType).toHaveValue("");
  expect(await shownPreview(dialog, "Linientyp der Kontur")).toBeNull();

  const list = openList(dialog, "Linientyp der Kontur");
  expect(document.activeElement).toBe(list);
  const line = (id: string, dashes: [number, number][]): AttributePreview => ({
    kind: "lineType",
    lineTypeId: id,
    dashes: dashes.map(([dash, gap]) => ({ dash, gap })),
    scale: "paper",
  });
  expect(listed(list)).toEqual([
    ["–", null],
    ["Durchgezogen", line("line-type-001", [])],
    ["Gestrichelt", line("line-type-002", [[3, 1.5]])],
    ["Fein gestrichelt", line("line-type-003", [[1, 1]])],
    [
      "Strichpunkt",
      line("line-type-004", [
        [6, 1.5],
        [0.5, 1.5],
      ]),
    ],
  ]);

  fireEvent.keyDown(list, { key: "ArrowDown" });
  fireEvent.keyDown(list, { key: "ArrowDown" });
  fireEvent.keyDown(list, { key: "Enter" });

  expect(lineType).toHaveValue("line-type-002");
  expect(within(dialog).queryByRole("listbox")).toBeNull();
  expect(previewContent(previewButton(dialog, "Linientyp der Kontur"))).toEqual(
    line("line-type-002", [[3, 1.5]]),
  );
  expect(document.activeElement).toBe(previewButton(dialog, "Linientyp der Kontur"));

  const again = openList(dialog, "Linientyp der Kontur");
  fireEvent.keyDown(again, { key: "End" });
  fireEvent.keyDown(again, { key: "Escape" });
  expect(lineType).toHaveValue("line-type-002");
  expect(within(dialog).queryByRole("listbox")).toBeNull();
  expect(screen.getByRole("dialog", { name: "Einstellungen" })).toBeInTheDocument();

  const last = openList(dialog, "Linientyp der Kontur");
  fireEvent.keyDown(last, { key: "Home" });
  fireEvent.keyDown(last, { key: " " });
  expect(lineType).toHaveValue("");
});

test("the pen of the contour is a choice of the pens 1–255, each previewed with the colour and width of the first Pen Set", async () => {
  const dialog = await wallSettings(await openPlan(musterhausBackend()));
  const pen = within(dialog).getByRole("combobox", { name: "Konturstift" });
  expect(pen).toHaveValue("1");
  expect(await shownPreview(dialog, "Konturstift")).toEqual({
    kind: "pen",
    number: 1,
    color: "#000000",
    width: 0.13,
  });
  const numbers = within(pen)
    .getAllByRole("option")
    .map((option) => (option as HTMLOptionElement).value);
  expect(numbers).toEqual([
    "",
    ...Array.from({ length: 255 }, (_, index) => String(index + 1)),
  ]);

  const list = openList(dialog, "Konturstift");
  const options = listed(list);
  expect(options.slice(0, 3)).toEqual([
    ["–", null],
    ["1 Kontur und Schraffur", { kind: "pen", number: 1, color: "#000000", width: 0.13 }],
    ["2 Linie mittel", { kind: "pen", number: 2, color: "#000000", width: 0.25 }],
  ]);
  // The mock's Pen Set has all 255 pens (#185).
  expect(options[3]).toEqual(["3", { kind: "pen", number: 3, color: "#000000", width: 0.25 }]);
  expect(options[9]).toEqual([
    "9 Hintergrund",
    { kind: "pen", number: 9, color: "#ffffff", width: 0.1 },
  ]);
  fireEvent.click(within(list).getByRole("option", { name: "9 Hintergrund" }));
  expect(pen).toHaveValue("9");
});

test("the Building Material editor previews the cut hatch with its pens, the Surface as a sphere with colour and texture, and each pen with colour and width; „–“ stays choosable for the background pen", async () => {
  const dialog = await openEditor("Baustoffe", /Beton/);

  expect(await shownPreview(dialog, "Schnittschraffur")).toEqual({
    kind: "hatchPattern",
    hatch: HATCH_45,
  });
  expect(listed(openList(dialog, "Schnittschraffur"))).toEqual([
    [
      "Vollfläche schwarz",
      {
        kind: "hatchPattern",
        hatch: {
          hatchPatternId: "hatch-001",
          kind: "solid",
          lines: [],
          scale: "paper",
          foreground: "#000000",
          background: null,
          opacity: 100,
        },
      },
    ],
    ["Schraffur 45°", { kind: "hatchPattern", hatch: HATCH_45 }],
  ]);
  fireEvent.keyDown(within(dialog).getByRole("listbox", { name: "Schnittschraffur" }), {
    key: "Escape",
  });

  expect(await shownPreview(dialog, "Oberfläche")).toEqual({
    kind: "surface",
    surfaceId: "surface-001",
    color: "#a6a6a6",
    texture: "builtin:beton",
  });
  const surfaces = openList(dialog, "Oberfläche");
  expect(listed(surfaces)).toEqual([
    ["Beton", { kind: "surface", surfaceId: "surface-001", color: "#a6a6a6", texture: "builtin:beton" }],
    [
      "Mauerwerk",
      { kind: "surface", surfaceId: "surface-002", color: "#b5651d", texture: "builtin:ziegel" },
    ],
  ]);
  fireEvent.click(within(surfaces).getByRole("option", { name: "Mauerwerk" }));
  expect(within(dialog).getByRole("combobox", { name: "Oberfläche" })).toHaveValue("surface-002");

  expect(await shownPreview(dialog, "Vordergrundstift")).toEqual({
    kind: "pen",
    number: 1,
    color: "#000000",
    width: 0.13,
  });
  expect(await shownPreview(dialog, "Hintergrundstift")).toEqual({
    kind: "pen",
    number: 9,
    color: "#ffffff",
    width: 0.1,
  });
  const background = openList(dialog, "Hintergrundstift");
  expect(listed(background)[0]).toEqual(["–", null]);
  fireEvent.click(within(background).getByRole("option", { name: "–" }));
  expect(within(dialog).getByRole("combobox", { name: "Hintergrundstift" })).toHaveValue("");
  expect(previewContent(previewButton(dialog, "Hintergrundstift"))).toBeNull();
});

test("the Werkzeug-Voreinstellungen preview the Building Material of the next wall with its cut hatch and the colour of its Surface", async () => {
  await openPlan(musterhausBackend());
  const button = await findToolButton("Wand");
  fireEvent.click(button);
  fireEvent.click(button);
  fireEvent.dblClick(button);
  const dialog = await screen.findByRole("dialog", { name: "Werkzeug-Voreinstellungen" });
  const material = await within(dialog).findByRole("combobox", { name: "Baustoff" });
  fireEvent.change(material, { target: { value: "material-002" } });

  expect(await shownPreview(dialog, "Baustoff")).toEqual({
    kind: "buildingMaterial",
    materialId: "material-002",
    hatch: HATCH_45,
    surfaceColor: "#b5651d",
  });
  expect(listed(openList(dialog, "Baustoff"))).toEqual([
    ["–", null],
    [
      "Beton",
      { kind: "buildingMaterial", materialId: "material-001", hatch: HATCH_45, surfaceColor: "#a6a6a6" },
    ],
    [
      "Mauerwerk",
      { kind: "buildingMaterial", materialId: "material-002", hatch: HATCH_45, surfaceColor: "#b5651d" },
    ],
  ]);
});

test("the field „Aufbau“ of the infobox previews the Assemblies like the settings dialog, and a choice in its list goes to the core as before", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_001));
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  fireEvent.change(await within(dialog).findByRole("combobox", { name: "Dicke oder Aufbau" }), {
    target: { value: "assembly" },
  });
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Aufbau" }), {
    target: { value: "assembly-001" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  await within(infobox).findByRole("combobox", { name: "Aufbau" });
  const change = vi.spyOn(backend, "changeObjectParameters");

  expect(await shownPreview(infobox, "Aufbau")).toEqual(OUTER_WALL);
  const list = openList(infobox, "Aufbau");
  expect(listed(list)).toEqual([
    ["Außenwand verputzt", OUTER_WALL],
    ["Innenwand", INNER_WALL],
  ]);
  fireEvent.keyDown(list, { key: "ArrowDown" });
  fireEvent.keyDown(list, { key: "Enter" });

  await waitFor(() =>
    expect(within(infobox).getByRole("combobox", { name: "Aufbau" })).toHaveValue("assembly-002"),
  );
  expect(change).toHaveBeenCalledWith(["wall-001"], [{ key: "assemblyRef", value: "assembly-002" }]);
  await waitFor(async () => expect(await shownPreview(infobox, "Aufbau")).toEqual(INNER_WALL));
});
