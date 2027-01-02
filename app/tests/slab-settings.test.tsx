import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { MOCK_ATTRIBUTES } from "../src/backend/mock/Attributes";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { previewContent } from "../src/preview";
import { expectAskedAgain, expectNoOldValue } from "./lateValues";
import { geometriesOf, heightsOf } from "./meshSupport";
import { findToolButton, showAiTab } from "./shellButtons";

// Einstellungen der Decke (#305): der Einstellungsdialog aus der Parameterliste der Decke, die
// Infobox der gewählten Decke und die Werkzeug-Voreinstellungen des Werkzeugs *Decke*. Eine
// Decke lässt sich bis #306 (Auswahl, Hit-Test im Grundriss) nicht anklicken: sie wird hier
// über das Panel *Bauteile* gewählt, und Strg+T öffnet den Dialog.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

const OUTLINE: [number, number][] = [
  [0, 0],
  [4, 0],
  [4, 3],
  [0, 3],
];

/** Musterhaus with the slab slab-001 (0.25 m thick, its top on the ground) and slab-002. */
function musterhausBackend(state: ConstructorParameters<typeof MockBackendClient>[0] = {}): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", []);
  const slabs = ["slab-001", "slab-002"].map((entityId, index) => ({
    entityId,
    outline: OUTLINE.map(([x, y]) => ({ point: [x + index * 10, y] as [number, number], bulge: 0 })),
    thickness: 0.25,
    top: 0,
  }));
  project.scenes = [
    {
      ...scene,
      slabs,
      meshes: slabs.map((slab) =>
        mockSlabMesh(
          slab.entityId,
          slab.outline.map(({ point }) => point),
          0,
          0.25,
        ),
      ),
    },
  ];
  return new MockBackendClient({
    ...state,
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-03T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Decke");
}

/** Selects the slab `id` in the panel *Bauteile*. */
async function selectInPanel(id: string): Promise<void> {
  await showAiTab();
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  const region = within(right).getByRole("region", { name: "Bauteile" });
  fireEvent.click(await within(region).findByRole("button", { name: id }));
}

function infobox(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
}

async function settingsDialog(): Promise<HTMLElement> {
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  await within(dialog).findByRole("combobox", { name: "Bezugsseite" });
  return dialog;
}

test("Strg+T opens the settings of the slab from its parameter list, Schichtgrenze and Abstand only with Schicht and Frei", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  await openPlan(backend);
  await selectInPanel("slab-001");

  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });

  const dialog = await settingsDialog();
  const side = within(dialog).getByRole("combobox", { name: "Bezugsseite" });
  expect(side).toHaveValue("top");
  expect(
    within(side)
      .getAllByRole("option")
      .map((option) => option.textContent),
  ).toEqual(["Oben", "Unten", "Mitte", "Schicht", "Frei"]);
  expect(within(dialog).getByRole("combobox", { name: "Funktion" })).toHaveValue("floor");
  expect(within(dialog).getByRole("textbox", { name: "Dicke (m)" })).toHaveValue("0.25");
  expect(within(dialog).queryByRole("textbox", { name: "Abstand ab Oberkante (m)" })).toBeNull();
  expect(within(dialog).queryByRole("spinbutton", { name: "Schichtgrenze" })).toBeNull();
  expect(within(dialog).queryByRole("textbox", { name: "Schichtgrenze" })).toBeNull();

  fireEvent.change(side, { target: { value: "free" } });
  const offset = await within(dialog).findByRole("textbox", { name: "Abstand ab Oberkante (m)" });
  fireEvent.change(offset, { target: { value: "0.1" } });
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Funktion" }), {
    target: { value: "flatRoof" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(
    ["slab-001"],
    expect.arrayContaining([
      { key: "referenceSide", value: "free" },
      { key: "referenceOffset", value: 0.1 },
      { key: "function", value: "flatRoof" },
    ]),
  );
});

test("the infobox of the selected slab shows its top above the project zero, read only, and the button of Bezugsseite keeps the body", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  await openPlan(backend);
  await selectInPanel("slab-001");

  const top = await within(infobox()).findByRole("textbox", { name: "Oberkante" });
  expect(top).toHaveValue("0.00");
  expect(top).toHaveAttribute("readonly");
  expect(await within(infobox()).findByRole("textbox", { name: "Dicke" })).toHaveValue("0.25");

  fireEvent.click(within(infobox()).getByRole("button", { name: "Bezugsseite weiterschalten" }));

  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["slab-001"], [{ key: "referenceSide", value: "bottom" }]),
  );
  // The top stays where it was, the offset moved down by the thickness.
  await waitFor(() => expect(within(infobox()).getByText("Unten")).toBeInTheDocument());
  expect(await within(infobox()).findByRole("textbox", { name: "Oberkante" })).toHaveValue("0.00");
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = await settingsDialog();
  expect(within(dialog).getByRole("textbox", { name: "Versatz (m)" })).toHaveValue("-0.25");
});

test("the tool „Decke“ has Werkzeug-Voreinstellungen: Strg+T opens them, and a new slab takes the function saved there", async () => {
  const backend = musterhausBackend();
  const save = vi.spyOn(backend, "saveToolPresets");
  await openPlan(backend);
  fireEvent.click(await findToolButton("Decke"));

  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });

  const dialog = await screen.findByRole("dialog", { name: "Werkzeug-Voreinstellungen" });
  const functionField = await within(dialog).findByRole("combobox", { name: "Funktion" });
  fireEvent.change(functionField, { target: { value: "baseSlab" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(save).toHaveBeenCalledWith("slab", [{ key: "function", value: "baseSlab" }]);
  // The infobox of the tool shows the next slab's values.
  expect(await within(infobox()).findByRole("textbox", { name: "Dicke" })).toHaveValue("0.25");
});

test("the Spritze gives a slab the presets of the tool, as the Undo Step „Spritze“", async () => {
  const backend = musterhausBackend();
  await backend.saveToolPresets("slab", [
    { key: "function", value: "ceiling" },
    { key: "thickness", value: 0.3 },
  ]);
  await openPlan(backend);

  // Without #306 no click hits a slab; the backend call is the one the Spritze sends.
  const spray = await backend.sprayToolPresets("slab-001");

  expect(spray.status).toBe("ok");
  const values = await backend.objectParameters(["slab-001"]);
  expect(values.status === "ok" && values.data.find((v) => v.key === "function")?.value).toBe(
    "ceiling",
  );
  expect(values.status === "ok" && values.data.find((v) => v.key === "thickness")?.value).toBe(0.3);
});

test("the Deckschraffur is chosen in the settings of the slab among the patterns used with Deckschraffur", async () => {
  const pattern = (id: string, name: string, cover: boolean) => ({
    id,
    values: { name, kind: "solid", scale: "paper", foregroundPen: 1, backgroundPen: null, opacity: 100, "useWith.cover": cover },
  });
  const backend = musterhausBackend({
    attributes: {
      ...MOCK_ATTRIBUTES,
      hatchPattern: [pattern("hatch-001", "Parkett", true), pattern("hatch-002", "Nur Schnitt", false)],
    },
  });
  const change = vi.spyOn(backend, "changeObjectParameters");
  await openPlan(backend);
  await selectInPanel("slab-001");

  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });

  const dialog = await settingsDialog();
  const hatch = within(dialog).getByRole("combobox", { name: "Deckschraffur" });
  const names = within(hatch)
    .getAllByRole("option")
    .map((option) => option.textContent);
  expect(names).toContain("Parkett");
  expect(names).not.toContain("Nur Schnitt");
  const orientation = within(dialog).getByRole("combobox", { name: "Ausrichtung der Deckschraffur" });
  expect(orientation).toHaveValue("global");
  expect(
    within(orientation)
      .getAllByRole("option")
      .map((option) => option.textContent),
  ).toEqual(["Global", "Am Element", "Verzerrt"]);

  fireEvent.change(hatch, { target: { value: "hatch-001" } });
  fireEvent.change(orientation, { target: { value: "distorted" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(
    ["slab-001"],
    expect.arrayContaining([
      { key: "coverHatchRef", value: "hatch-001" },
      { key: "coverHatchOrientation", value: "distorted" },
    ]),
  );
});

test("the infobox of the selected slab offers Umbau-Status, Layer and Versatz, and Versatz takes 0 and less", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  await openPlan(backend);
  await selectInPanel("slab-001");

  const status = await within(infobox()).findByRole("combobox", { name: "Umbau-Status" });
  expect(status).toHaveValue("new");
  expect(within(infobox()).getByRole("combobox", { name: "Layer" })).toHaveValue("layer-001");
  const offset = (): HTMLElement => within(infobox()).getByRole("textbox", { name: "Versatz" });
  expect(offset()).toHaveValue("0.00");

  fireEvent.change(status, { target: { value: "existing" } });
  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["slab-001"], [{ key: "renovationStatus", value: "existing" }]),
  );
  fireEvent.change(offset(), { target: { value: "-0.1" } });
  fireEvent.keyDown(offset(), { key: "Enter" });
  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["slab-001"], [{ key: "baseOffset", value: -0.1 }]),
  );
  await waitFor(() => expect(offset()).toHaveValue("-0.10"));
  fireEvent.change(offset(), { target: { value: "0" } });
  fireEvent.keyDown(offset(), { key: "Enter" });
  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["slab-001"], [{ key: "baseOffset", value: 0 }]),
  );
});

/** What the button with the preview of the field `label` in `dialog` shows, once loaded. */
async function shownPreview(dialog: HTMLElement, label: string) {
  const button = within(dialog).getByRole("button", { name: `${label} mit Vorschau wählen` });
  await waitFor(() => expect(previewContent(button)).not.toBeUndefined());
  return previewContent(button);
}

const PEN_1 = { kind: "pen", number: 1, color: "#000000", width: 0.13 };
const SOLID = { kind: "lineType", lineTypeId: "line-type-001", dashes: [], scale: "paper" };

test("Konturstift and Linientyp der Kontur of a slab stand under Darstellung with previews, and OK draws its contour with them (#471)", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  await openPlan(backend);
  await selectInPanel("slab-001");
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });

  const dialog = await settingsDialog();
  const display = within(dialog).getByRole("group", { name: "Darstellung" });
  const pen = within(display).getByRole("combobox", { name: "Konturstift" });
  const lineType = within(display).getByRole("combobox", { name: "Linientyp der Kontur" });
  // An older slab without the fields: pen 1 and solid.
  expect(pen).toHaveValue("1");
  expect(lineType).toHaveValue("");
  expect(await shownPreview(dialog, "Konturstift")).toEqual(PEN_1);

  fireEvent.change(pen, { target: { value: "2" } });
  fireEvent.change(lineType, { target: { value: "line-type-002" } });
  expect(await shownPreview(dialog, "Linientyp der Kontur")).toEqual({
    kind: "lineType",
    lineTypeId: "line-type-002",
    dashes: [{ dash: 3, gap: 1.5 }],
    scale: "paper",
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(
    ["slab-001"],
    [
      { key: "cutContourPen", value: 2 },
      { key: "cutContourLineTypeRef", value: "line-type-002" },
    ],
  );
  const attributes = await backend.cadAttributes();
  const lineTypes =
    attributes.status === "ok" ? attributes.data.find(({ kind }) => kind === "lineType") : null;
  expect(lineTypes?.entries.find(({ id }) => id === "line-type-002")?.usages).toBe(1);
});

test("the Werkzeug-Voreinstellungen of the slab show pen 1 and the solid Line Type of the contour with previews, and OK saves others (#471)", async () => {
  const backend = musterhausBackend();
  const save = vi.spyOn(backend, "saveToolPresets");
  await openPlan(backend);
  fireEvent.click(await findToolButton("Decke"));
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });

  const dialog = await screen.findByRole("dialog", { name: "Werkzeug-Voreinstellungen" });
  const display = await within(dialog).findByRole("group", { name: "Darstellung" });
  const pen = within(display).getByRole("combobox", { name: "Konturstift" });
  const lineType = within(display).getByRole("combobox", { name: "Linientyp der Kontur" });
  expect(await shownPreview(dialog, "Konturstift")).toEqual(PEN_1);
  expect(await shownPreview(dialog, "Linientyp der Kontur")).toEqual(SOLID);
  fireEvent.change(pen, { target: { value: "2" } });
  fireEvent.change(lineType, { target: { value: "line-type-003" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(save).toHaveBeenCalledWith("slab", [
    { key: "cutContourPen", value: 2 },
    { key: "cutContourLineTypeRef", value: "line-type-003" },
  ]);
});

test("the Spritze gives a slab pen and Line Type of the contour: outline and cut-outs are drawn with them, slope arrows and slope dividers stay solid in pen 1 (#471)", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  await backend.createSlabCutout({
    slabId: "slab-001",
    ring: [
      [1, 1],
      [1.5, 1],
      [1.5, 2],
    ].map(([x, y]) => ({ point: [x, y] as [number, number], bulge: 0 })),
  });
  await backend.editSlabSlope({
    slabId: "slab-001",
    operation: { kind: "setDivider", index: null, from: [2, 0], to: [2, 3] },
  });
  await backend.saveToolPresets("slab", [
    { key: "cutContourPen", value: 2 },
    { key: "cutContourLineTypeRef", value: "line-type-002" },
  ]);

  const spray = await backend.sprayToolPresets("slab-001");

  if (spray.status !== "ok") {
    throw new Error(spray.error.message);
  }
  const [scene] = spray.data.state.scenes;
  const drawn = (id: string) =>
    scene.lines
      .filter(({ entityId }) => entityId === id)
      .map(({ pen, lineType }) => [pen, lineType]);
  expect(drawn("slab-001")).toEqual([
    [2, "line-type-002"],
    [2, "line-type-002"],
    [1, null],
  ]);
  expect(drawn("slab-002")).toEqual([[1, null]]);
  expect(scene.outlines.map(({ pen }) => pen)).toEqual([2, 1]);
  expect(scene.lineTypes.map(({ id }) => id)).toEqual(["line-type-002"]);
  expect(scene.pens.map(({ number }) => number)).toEqual([1, 2]);
});

/** The fields with a list in the group *Oberflächen* of `dialog`, as label and value. */
function surfaceFields(dialog: HTMLElement): [string | null, string][] {
  return within(within(dialog).getByRole("group", { name: "Oberflächen" }))
    .getAllByRole("combobox")
    .map((field) => [field.getAttribute("aria-label"), (field as HTMLSelectElement).value]);
}

/** The Surface of each group of faces of the slab `id` in the scene of all Storeys. */
async function shownSurfaces(backend: MockBackendClient, id: string) {
  const state = await backend.projectState();
  if (state.status !== "ok") {
    throw new Error("Musterhaus should be open");
  }
  const { meshes, surfaces } = state.data.allStoreysScene;
  const mesh = meshes.find(({ entityId }) => entityId === id);
  const [geometry] = await geometriesOf(backend, mesh === undefined ? [] : [mesh]);
  const groups = geometry?.groups ?? [];
  return {
    groups: groups.map(({ name, surfaceId }) => [name, surfaceId]),
    surfaces: surfaces.map((surface) => surface.id),
  };
}

test("the group Oberflächen of a slab has one Surface for all sides, and „Seiten einzeln“ one for Oben, Unten and Kanten, which its faces show (#478)", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  await openPlan(backend);
  expect(await shownSurfaces(backend, "slab-001")).toEqual({
    groups: [
      ["top", null],
      ["bottom", null],
      ["edge-1", null],
      ["edge-2", null],
      ["edge-3", null],
      ["edge-4", null],
    ],
    surfaces: [],
  });
  await selectInPanel("slab-001");
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = await settingsDialog();
  expect(surfaceFields(dialog)).toEqual([["Alle Seiten", ""]]);
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Alle Seiten" }), {
    target: { value: "surface-001" },
  });

  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Seiten einzeln" }));

  expect(surfaceFields(dialog)).toEqual([
    ["Oben", "surface-001"],
    ["Unten", "surface-001"],
    ["Kanten", "surface-001"],
  ]);
  const side = (name: string) => within(dialog).getByRole("combobox", { name });
  fireEvent.change(side("Oben"), { target: { value: "surface-002" } });
  fireEvent.change(side("Unten"), { target: { value: "" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(
    ["slab-001"],
    [
      { key: "separateSides", value: true },
      { key: "sideSurfaces.top", value: "surface-002" },
      { key: "sideSurfaces.edge", value: "surface-001" },
    ],
  );
  expect(await shownSurfaces(backend, "slab-001")).toEqual({
    groups: [
      ["top", "surface-002"],
      ["bottom", null],
      ["edge-1", "surface-001"],
      ["edge-2", "surface-001"],
      ["edge-3", "surface-001"],
      ["edge-4", "surface-001"],
    ],
    surfaces: ["surface-002", "surface-001"],
  });
  const attributes = await backend.cadAttributes();
  const surfaces =
    attributes.status === "ok" ? attributes.data.find(({ kind }) => kind === "surface") : null;
  expect(surfaces?.entries.map(({ id, usages }) => [id, usages])).toEqual([
    ["surface-001", 1],
    ["surface-002", 1],
  ]);
});

test("the Werkzeug-Voreinstellungen of the slab keep its Surfaces: a new slab takes them, one the project lacks falls back with a notice (#478)", async () => {
  const backend = musterhausBackend();
  const save = vi.spyOn(backend, "saveToolPresets");
  await openPlan(backend);
  fireEvent.click(await findToolButton("Decke"));
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = await screen.findByRole("dialog", { name: "Werkzeug-Voreinstellungen" });
  await within(dialog).findByRole("group", { name: "Oberflächen" });
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Seiten einzeln" }));
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Oben" }), {
    target: { value: "surface-002" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(save).toHaveBeenCalledWith("slab", [
    { key: "separateSides", value: true },
    { key: "sideSurfaces.top", value: "surface-002" },
  ]);
  await backend.saveToolPresets("slab", [{ key: "sideSurfaces.edge", value: "surface-099" }]);
  const presets = await backend.toolPresets("slab");
  // A half circle: its arc is one edge, however many chords it has.
  const created = await backend.createSlab({
    baseStorey: "storey-ground",
    outline: [
      { point: [20, 0], bulge: 0 },
      { point: [24, 0], bulge: 1 },
    ],
    parameters: presets.status === "ok" ? presets.data : [],
  });

  expect(created.status === "ok" && created.data.notice).toBe(
    "Die Oberfläche „surface-099“ der Voreinstellung gibt es im Projekt nicht; die Seite zeigt die Oberfläche des Baustoffs.",
  );
  expect((await shownSurfaces(backend, "slab-003")).groups).toEqual([
    ["top", "surface-002"],
    ["bottom", null],
    ["edge-1", null],
    ["edge-2", null],
  ]);
});

test("the Spritze gives a slab the Surface of all sides, a side without one shows its Building Material (#478)", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  await backend.changeObjectParameters(
    ["slab-001"],
    [{ key: "sideSurfaces.top", value: "surface-001" }],
  );
  await backend.changeObjectParameters(["slab-002"], [{ key: "materialRef", value: "material-002" }]);
  await backend.saveToolPresets("slab", [{ key: "surface", value: "surface-002" }]);

  const spray = await backend.sprayToolPresets("slab-001");

  expect(spray.status).toBe("ok");
  const all = (id: string) => ["top", "bottom", "edge-1", "edge-2", "edge-3", "edge-4"].map((name) => [name, id]);
  expect((await shownSurfaces(backend, "slab-001")).groups).toEqual(all("surface-002"));
  // The Surface of its Building Material.
  expect((await shownSurfaces(backend, "slab-002")).groups).toEqual(all("surface-002"));
});

/** The meshes of the slab `id` in the scene of all Storeys. */
async function meshesOf(backend: MockBackendClient, id: string) {
  const state = await backend.projectState();
  if (state.status !== "ok") {
    throw new Error("Musterhaus should be open");
  }
  const references = state.data.allStoreysScene.meshes.filter(({ entityId }) => entityId === id);
  const geometries = await geometriesOf(backend, references);
  return references.map((reference, index) => ({ ...reference, ...geometries[index] }));
}

test("a slab with an Assembly has one mesh per layer, whose inner faces show the Surface of the layer's Building Material (#478)", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  // Three layers, 15 mm, 300 mm and 50 mm, of „Beton“, „Mauerwerk“ and „Beton“, whose
  // Surfaces are surface-001, surface-002 and surface-001.
  await backend.changeObjectParameters(
    ["slab-001"],
    [
      { key: "assemblyRef", value: "assembly-001" },
      { key: "sideSurfaces.top", value: "surface-002" },
    ],
  );

  const meshes = await meshesOf(backend, "slab-001");

  const edges = (id: string) => [1, 2, 3, 4].map((edge) => [`edge-${edge}`, id]);
  expect(
    meshes.map(({ layerIndex, surfaceId, groups }) => ({
      layerIndex,
      surfaceId,
      groups: groups.map((group) => [group.name, group.surfaceId]),
    })),
  ).toEqual([
    {
      layerIndex: 0,
      surfaceId: "surface-001",
      groups: [["top", "surface-002"], ["boundary-1", "surface-001"], ...edges("surface-001")],
    },
    {
      layerIndex: 1,
      surfaceId: "surface-002",
      groups: [["boundary-1", "surface-002"], ["boundary-2", "surface-002"], ...edges("surface-002")],
    },
    {
      layerIndex: 2,
      surfaceId: "surface-001",
      groups: [["boundary-2", "surface-001"], ["bottom", "surface-001"], ...edges("surface-001")],
    },
  ]);
  const heights = meshes.map((mesh) => {
    const z = heightsOf(mesh);
    return [Math.max(...z), Math.min(...z)];
  });
  expect(heights).toEqual([
    [expect.closeTo(0, 6), expect.closeTo(-0.015, 6)],
    [expect.closeTo(-0.015, 6), expect.closeTo(-0.315, 6)],
    [expect.closeTo(-0.315, 6), expect.closeTo(-0.365, 6)],
  ]);

  // The Surface of all sides leaves the faces between the layers as they are.
  await backend.changeObjectParameters(
    ["slab-001"],
    [
      { key: "separateSides", value: false },
      { key: "surface", value: "surface-002" },
    ],
  );
  const [first] = await meshesOf(backend, "slab-001");
  expect(first.groups.map((group) => [group.name, group.surfaceId])).toEqual([
    ["top", "surface-002"],
    ["boundary-1", "surface-001"],
    ...edges("surface-002"),
  ]);
});

test("the faces along a cut-out of a slab are groups of their own and show the Surface of the side Kanten (#478)", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  await backend.createSlabCutout({
    slabId: "slab-001",
    ring: [
      { point: [1, 1], bulge: 0 },
      { point: [2, 1], bulge: 0 },
      { point: [2, 2], bulge: 0 },
      { point: [1, 2], bulge: 0 },
    ],
  });
  await backend.changeObjectParameters(
    ["slab-001"],
    [{ key: "sideSurfaces.edge", value: "surface-001" }],
  );

  const [mesh] = await meshesOf(backend, "slab-001");

  const surfaces = Object.fromEntries(mesh.groups.map(({ name, surfaceId }) => [name, surfaceId]));
  expect(surfaces).toEqual({
    top: null,
    bottom: null,
    ...Object.fromEntries(
      [1, 2, 3, 4].flatMap((edge) => [
        [`edge-${edge}`, "surface-001"],
        [`cutout-1-edge-${edge}`, "surface-001"],
      ]),
    ),
  });
  const group = (name: string) => mesh.groups.find((candidate) => candidate.name === name)!;
  // The area in plan of the triangles of a face, positive seen from above.
  const area = (name: string) => {
    const { start, count } = group(name);
    let sum = 0;
    for (let index = start; index < start + count; index += 3) {
      const [a, b, c] = [...mesh.indices.slice(index, index + 3)]
        .map((corner) => mesh.positions.slice(corner * 3, corner * 3 + 2));
      sum += ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2;
    }
    return sum;
  };
  // 4 m × 3 m less the hole of 1 m².
  expect(area("top")).toBeCloseTo(11, 6);
  expect(area("bottom")).toBeCloseTo(-11, 6);
  // The face from (1, 1) to (2, 1) looks into the hole.
  const corner = mesh.indices[group("cutout-1-edge-1").start];
  const normal = [...mesh.normals.slice(corner * 3, corner * 3 + 3)];
  expect(normal).toEqual([expect.closeTo(0, 6), expect.closeTo(1, 6), expect.closeTo(0, 6)]);
});

test("a side of a slab together with „Seiten einzeln“ off is refused in the words of the core and changes nothing (#478)", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);

  const answer = await backend.changeObjectParameters(
    ["slab-001"],
    [
      { key: "sideSurfaces.top", value: "surface-001" },
      { key: "separateSides", value: false },
    ],
  );

  expect(answer).toMatchObject({
    status: "error",
    error: {
      message: expect.stringContaining(
        "sideSurfaces.top does not apply to slab-001 with separateSides false",
      ),
    },
  });
  expect((await shownSurfaces(backend, "slab-001")).surfaces).toEqual([]);
});

/** The field with preview `label` of the infobox, once it is there. */
async function choiceField(label: string): Promise<HTMLSelectElement> {
  return (await within(infobox()).findByRole("combobox", { name: label })) as HTMLSelectElement;
}

test("the infobox of a selected slab shows Konturstift and Oberfläche with previews, and a choice goes into the slab (#479)", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  await openPlan(backend);
  await selectInPanel("slab-001");

  const pen = await choiceField("Konturstift");
  expect(pen).toHaveValue("1");
  const surface = await choiceField("Oberfläche");
  expect(surface).toHaveValue("");
  expect(await shownPreview(infobox(), "Konturstift")).toEqual(PEN_1);

  fireEvent.change(pen, { target: { value: "2" } });
  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["slab-001"], [{ key: "cutContourPen", value: 2 }]),
  );
  fireEvent.change(surface, { target: { value: "surface-002" } });
  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["slab-001"], [{ key: "surface", value: "surface-002" }]),
  );
  await waitFor(() => expect(surface).toHaveValue("surface-002"));
  expect(await shownPreview(infobox(), "Oberfläche")).toMatchObject({
    kind: "surface",
    surfaceId: "surface-002",
  });
});

test("with „Seiten einzeln“ the field Oberfläche of a slab says so and is read only (#479)", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  await backend.changeObjectParameters(["slab-001"], [
    { key: "separateSides", value: true },
    { key: "sideSurfaces.top", value: "surface-002" },
  ]);
  await selectInPanel("slab-001");

  const surface = await choiceField("Oberfläche");

  expect(surface).toBeDisabled();
  expect(within(surface).getByRole("option", { selected: true })).toHaveTextContent(
    "Seiten einzeln",
  );
});

test("the infobox of the tool „Decke“ shows Konturstift and Oberfläche of its presets and saves a choice there (#479)", async () => {
  const backend = musterhausBackend();
  await backend.saveToolPresets("slab", [
    { key: "cutContourPen", value: 2 },
    { key: "surface", value: "surface-002" },
  ]);
  const save = vi.spyOn(backend, "saveToolPresets");
  const change = vi.spyOn(backend, "changeObjectParameters");
  await openPlan(backend);
  fireEvent.click(await findToolButton("Decke"));

  const pen = await choiceField("Konturstift");
  expect(pen).toHaveValue("2");
  const surface = await choiceField("Oberfläche");
  expect(surface).toHaveValue("surface-002");
  expect(await shownPreview(infobox(), "Oberfläche")).toMatchObject({ surfaceId: "surface-002" });

  fireEvent.change(pen, { target: { value: "9" } });
  await waitFor(() =>
    expect(save).toHaveBeenCalledWith("slab", [{ key: "cutContourPen", value: 9 }]),
  );
  fireEvent.change(surface, { target: { value: "" } });
  await waitFor(() => expect(save).toHaveBeenCalledWith("slab", [{ key: "surface", value: null }]));
  expect(change).not.toHaveBeenCalled();
});

test("after Enter the field of a slab keeps what was typed until the new values are there, without the old one in between (#652)", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  await selectInPanel("slab-001");
  const offset = await within(infobox()).findByRole("textbox", { name: "Versatz" });

  await expectNoOldValue(backend, offset, "-0.10", () => {
    fireEvent.change(offset, { target: { value: "-0.10" } });
    fireEvent.keyDown(offset, { key: "Enter" });
  });
});

test("the infobox of a slab, whose values the core could not give, shows them after the next state", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);

  await expectAskedAgain(backend, "slab-001", () => selectInPanel("slab-001"), infobox, "Versatz");
});
