import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  type MockBackendState,
} from "../src/backend/MockBackendClient";
import { MOCK_ATTRIBUTES } from "../src/backend/mock/Attributes";
import { viewportContent } from "../src/viewport";
import { chooseFromMenu, chooseMethod, findToolButton } from "./shellButtons";
import { clientPoint, type Metres } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

// The Storey has no walls, so the plan
// shows the project origin in its middle at 50 px per metre.

afterEach(() => {
  vi.restoreAllMocks();
});

/** The mock with the empty project Musterhaus, in the length unit `length`. */
function musterhausBackend(
  toolPresets?: MockBackendState["toolPresets"],
  length: "m" | "cm" = "m",
): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.units = { ...project.units, length, lengthDecimals: length === "cm" ? 1 : 2 };
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
    toolPresets,
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await wallTool();
  return plan;
}

function wallTool(): Promise<HTMLElement> {
  return findToolButton("Wand");
}

/** The dialog „Werkzeug-Voreinstellungen“, once its fields are there. */
async function presetsDialog(): Promise<HTMLElement> {
  const dialog = await screen.findByRole("dialog", { name: "Werkzeug-Voreinstellungen" });
  await within(dialog).findByRole("textbox", { name: /^Höhe/ });
  return dialog;
}

/** Draws a wall from (0, 0) to (4, 0) with the wall tool, which is on. */
function drawWall(plan: HTMLElement): void {
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.click(plan, clientPoint(plan, { x: 4, y: 0 }));
}

test("a double click on „Wand“ switches the tool on and opens its presets; OK saves the changed values, no Undo Step, and new walls take them", async () => {
  const backend = musterhausBackend();
  const saveToolPresets = vi.spyOn(backend, "saveToolPresets");
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  const button = await wallTool();

  fireEvent.click(button);
  fireEvent.click(button);
  fireEvent.dblClick(button);

  const dialog = await presetsDialog();
  expect(within(dialog).getByRole("textbox", { name: "Höhe (m)" })).toHaveValue("2.80");
  expect(within(dialog).getByRole("textbox", { name: "Dicke (m)" })).toHaveValue("0.24");
  expect(within(dialog).getByRole("combobox", { name: "Layer" })).toHaveValue("layer-001");
  // The description belongs to one wall, never to the presets (#283).
  expect(within(dialog).queryByRole("textbox", { name: "Beschreibung" })).toBeNull();
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Höhe (m)" }), {
    target: { value: "3,1" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(saveToolPresets).toHaveBeenCalledExactlyOnceWith("wall", [{ key: "height", value: 3.1 }]);
  expect(within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" })).toBeDisabled();
  expect(await wallTool()).toHaveAttribute("aria-pressed", "true");
  await waitFor(() =>
    expect(screen.getByRole("contentinfo")).toHaveTextContent("Dicke 0.24 m · Höhe 3.10 m"),
  );

  drawWall(plan);

  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0].parameters).toEqual(
    expect.arrayContaining([
      { key: "height", value: 3.1 },
      { key: "thickness", value: 0.24 },
      { key: "layerRef", value: "layer-001" },
    ]),
  );
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
});

test("a double click on „Wand“ opens its presets also when the toolbar moves down between the two clicks, as the infobox comes (#430): the second click, at the same place on the screen, lands on „Auswahl“", async () => {
  await openPlan(musterhausBackend());
  const wall = await wallTool();
  const selection = await findToolButton("Auswahl");

  // The system counts the clicks by time and place: the second is the second of two.
  fireEvent.click(wall, { detail: 1 });
  fireEvent.click(selection, { detail: 2 });
  fireEvent.dblClick(selection, { detail: 2 });

  await presetsDialog();
  expect(await wallTool()).toHaveAttribute("aria-pressed", "true");
});

test("two clicks on two tools at different places switch to the second, without a double click", async () => {
  await openPlan(musterhausBackend());
  fireEvent.click(await wallTool(), { detail: 1 });
  fireEvent.click(await findToolButton("Auswahl"), { detail: 1 });

  expect(await findToolButton("Auswahl")).toHaveAttribute("aria-pressed", "true");
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("„Einstellungen › Werkzeug-Voreinstellungen: Wand“ and Strg+T with the wall tool on open the same dialog; Abbrechen saves nothing", async () => {
  const backend = musterhausBackend();
  const saveToolPresets = vi.spyOn(backend, "saveToolPresets");
  await openPlan(backend);

  await chooseFromMenu("Einstellungen", "Werkzeug-Voreinstellungen: Wand");
  fireEvent.click(within(await presetsDialog()).getByRole("button", { name: "Abbrechen" }));
  expect(screen.queryByRole("dialog")).toBeNull();

  // With „Auswahl“ on and nothing selected, Strg+T has nothing to open: the tool has no
  // presets.
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  await new Promise((resolve) => setTimeout(resolve, 50));
  expect(screen.queryByRole("dialog")).toBeNull();

  fireEvent.keyDown(document.body, { key: "w" });
  const wall = await wallTool();
  await waitFor(() => expect(wall).toHaveAttribute("aria-pressed", "true"));
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = await presetsDialog();
  expect(within(dialog).getByRole("textbox", { name: "Höhe (m)" })).toHaveValue("2.80");
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));
  expect(saveToolPresets).not.toHaveBeenCalled();
});

test("the wall tool names its start values from the presets in the units of the project", async () => {
  const backend = musterhausBackend(
    { wall: { structure: "assembly", assemblyRef: "assembly-001", height: 2.5 } },
    "cm",
  );
  await openPlan(backend);

  fireEvent.click(await wallTool());

  await waitFor(() =>
    expect(screen.getByRole("contentinfo")).toHaveTextContent(
      "Wand: Aufbau Außenwand verputzt · Höhe 250.0 cm. Anfangspunkt klicken.",
    ),
  );
});

test("a preset takes a sum in the length unit of the project; an incomplete one saves nothing", async () => {
  const backend = musterhausBackend(undefined, "cm");
  const saveToolPresets = vi.spyOn(backend, "saveToolPresets");
  await openPlan(backend);
  const wall = await wallTool();
  fireEvent.click(wall);
  await waitFor(() => expect(wall).toHaveAttribute("aria-pressed", "true"));
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = await presetsDialog();
  const thickness = within(dialog).getByRole("textbox", { name: "Dicke (cm)" });

  fireEvent.change(thickness, { target: { value: "24 +" } });
  expect(thickness).toHaveAttribute("aria-invalid", "true");
  expect(within(dialog).getByRole("button", { name: "OK" })).toBeDisabled();
  fireEvent.change(thickness, { target: { value: "17,5 + 2 × 1,5" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(saveToolPresets).toHaveBeenCalledExactlyOnceWith("wall", [
    { key: "thickness", value: 0.205 },
  ]);
});

test("choosing „Oberes Geschoss“ in the presets sets „Versatz“ and „Versatz oben“ to 0, and OK saves them so (#323)", async () => {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    ...project.storeys,
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
    toolPresets: { wall: { baseOffset: -0.3 } },
  });
  const saveToolPresets = vi.spyOn(backend, "saveToolPresets");
  await openPlan(backend);
  fireEvent.click(await wallTool());
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = await presetsDialog();
  const storeys = within(dialog).getByRole("group", { name: "Geschosse" });
  const baseOffset = within(storeys).getByRole("textbox", { name: "Versatz (m)" });
  expect(baseOffset).toHaveValue("-0.30");

  fireEvent.change(within(storeys).getByRole("combobox", { name: "Oberes Geschoss" }), {
    target: { value: "storey-upper" },
  });

  expect(baseOffset).toHaveValue("0.00");
  expect(within(storeys).getByRole("textbox", { name: "Versatz oben (m)" })).toHaveValue("0.00");
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(saveToolPresets).toHaveBeenCalledExactlyOnceWith(
    "wall",
    expect.arrayContaining([
      { key: "topStorey", value: "storey-upper" },
      { key: "baseOffset", value: 0 },
    ]),
  );
});

test("a preset Assembly the project lacks still gives a wall, with the fallback as a short message", async () => {
  const backend = musterhausBackend({
    wall: { structure: "assembly", assemblyRef: "assembly-099" },
  });
  const plan = await openPlan(backend);
  fireEvent.click(await wallTool());

  drawWall(plan);

  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Den Aufbau „assembly-099“ der Voreinstellung gibt es im Projekt nicht; die Wand hat die Dicke 0,24 m ohne Baustoff.",
  );
});

test.each(["Fenster", "Tür"] as const)(
  "in a new project the presets of „%s“ have every required field filled, so OK is enabled before any change (#446)",
  async (tool) => {
    const backend = musterhausBackend();
    const saveToolPresets = vi.spyOn(backend, "saveToolPresets");
    await openPlan(backend);
    const button = await findToolButton(tool);
    fireEvent.click(button);
    await waitFor(() => expect(button).toHaveAttribute("aria-pressed", "true"));
    fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });

    const dialog = await presetsDialog();

    expect(within(dialog).getByRole("combobox", { name: "Anker der Höhe" })).toHaveValue("bottom");
    for (const name of ["Winkel innen", "Winkel außen", "Winkel Sturz", "Winkel Brüstung"]) {
      expect(within(dialog).getByRole("textbox", { name: new RegExp(`^${name}`) })).toHaveValue("0.0");
    }
    expect(within(dialog).getByRole("textbox", { name: /^Anschlag/ })).toHaveValue("0.00");
    expect(within(dialog).getByRole("button", { name: "OK" })).toBeEnabled();
    fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    // Nothing changed, so nothing is saved.
    expect(saveToolPresets).not.toHaveBeenCalled();
  },
);

test("a Line Type of the presets the project lacks still gives a wall and a slab, with the first solid one of the contour and the core's notice (#471)", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);

  const wall = await backend.createWall({
    baseStorey: "storey-ground",
    start: [0, 1],
    end: [4, 1],
    parameters: [
      { key: "cutContourLineTypeRef", value: "line-type-099" },
      { key: "boundaryLineTypeRef", value: "line-type-098" },
    ],
  });
  const slab = await backend.createSlab({
    baseStorey: "storey-ground",
    outline: [
      { point: [0, 0], bulge: 0 },
      { point: [4, 0], bulge: 0 },
      { point: [4, 3], bulge: 0 },
    ],
    parameters: [{ key: "cutContourLineTypeRef", value: "line-type-099" }],
  });

  expect(wall.status === "ok" && wall.data.notice).toBe(
    "Den Linientyp „line-type-099“ der Voreinstellung gibt es im Projekt nicht; die Kontur der Wand hat „Durchgezogen“. " +
      "Den Linientyp „line-type-098“ der Voreinstellung gibt es im Projekt nicht; die Schichtlinien der Wand haben den Linientyp ihres Aufbaus.",
  );
  expect(slab.status === "ok" && slab.data.notice).toBe(
    "Den Linientyp „line-type-099“ der Voreinstellung gibt es im Projekt nicht; die Kontur der Decke hat „Durchgezogen“.",
  );
});

/** The values of the component `id` in `backend`, by key. */
async function valuesOf(backend: MockBackendClient, id: string): Promise<Record<string, unknown>> {
  const result = await backend.objectParameters([id]);
  if (result.status === "error") {
    throw new Error(result.error.message);
  }
  return Object.fromEntries(result.data.map(({ key, value }) => [key, value]));
}

const OUTLINE = [
  { point: [0, 0] as [number, number], bulge: 0 },
  { point: [4, 0] as [number, number], bulge: 0 },
  { point: [4, 3] as [number, number], bulge: 0 },
];

test("a wall takes the Surfaces of its sides from the presets; one the project lacks gives none, with the core's notice (#478)", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);

  const wall = await backend.createWall({
    baseStorey: "storey-ground",
    start: [0, 1],
    end: [4, 1],
    parameters: [
      { key: "separateSides", value: true },
      { key: "sideSurfaces.left", value: "surface-002" },
      { key: "sideSurfaces.right", value: "surface-099" },
    ],
  });

  expect(wall.status === "ok" && wall.data.notice).toBe(
    "Die Oberfläche „surface-099“ der Voreinstellung gibt es im Projekt nicht; die Seite zeigt die Oberfläche des Baustoffs.",
  );
  expect(await valuesOf(backend, "wall-001")).toMatchObject({
    separateSides: true,
    "sideSurfaces.left": "surface-002",
    "sideSurfaces.right": null,
  });
});

test("a Layer and a Building Material of the presets the project lacks still give a slab, on the first Layer and without Building Material, with the core's notice (#478)", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);

  const slab = await backend.createSlab({
    baseStorey: "storey-ground",
    outline: OUTLINE,
    parameters: [
      { key: "structure", value: "thickness" },
      { key: "thickness", value: 0.3 },
      { key: "materialRef", value: "material-099" },
      { key: "layerRef", value: "layer-099" },
    ],
  });

  expect(slab.status === "ok" && slab.data.notice).toBe(
    "Den Baustoff „material-099“ der Voreinstellung gibt es im Projekt nicht; die Decke hat keinen Baustoff. " +
      "Den Layer „layer-099“ der Voreinstellung gibt es im Projekt nicht; die Decke liegt auf „Wand“.",
  );
  expect(await valuesOf(backend, "slab-001")).toMatchObject({
    thickness: 0.3,
    materialRef: null,
    layerRef: "layer-001",
  });
});

test("an Assembly of the presets that the project lacks or that is not for the component gives the thickness, with the core's notice (#478)", async () => {
  const project = mockProject(FOLDER, "Musterhaus");
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
    attributes: {
      assembly: MOCK_ATTRIBUTES.assembly.map(({ id, values }) => ({
        id,
        values: { ...values, "useWith.wall": false, "useWith.slab": false },
      })),
    },
  });
  await openPlan(backend);
  const parameters = (assembly: string) => [
    { key: "structure", value: "assembly" },
    { key: "thickness", value: 0.3 },
    { key: "materialRef", value: "material-001" },
    { key: "assemblyRef", value: assembly },
  ];

  const notices: unknown[] = [];
  for (const assembly of ["assembly-099", "assembly-001"]) {
    const slab = await backend.createSlab({
      baseStorey: "storey-ground",
      outline: OUTLINE,
      parameters: parameters(assembly),
    });
    notices.push(slab.status === "ok" && slab.data.notice);
  }
  const wall = await backend.createWall({
    baseStorey: "storey-ground",
    start: [0, 6],
    end: [4, 6],
    parameters: parameters("assembly-001"),
  });
  notices.push(wall.status === "ok" && wall.data.notice);

  expect(notices).toEqual([
    "Den Aufbau „assembly-099“ der Voreinstellung gibt es im Projekt nicht; die Decke hat die Dicke 0,25 m ohne Baustoff.",
    "Der Aufbau „assembly-001“ der Voreinstellung ist nicht für Decken; die Decke hat die Dicke 0,25 m ohne Baustoff.",
    "Der Aufbau „assembly-001“ der Voreinstellung ist nicht für Wände; die Wand hat die Dicke 0,30 m ohne Baustoff.",
  ]);
  const none = { structure: "thickness", materialRef: null, assemblyRef: null };
  expect(await valuesOf(backend, "slab-001")).toMatchObject({ ...none, thickness: 0.25 });
  expect(await valuesOf(backend, "slab-002")).toMatchObject({ ...none, thickness: 0.25 });
  expect(await valuesOf(backend, "wall-001")).toMatchObject({ ...none, thickness: 0.3 });
});

test("the menu „Einstellungen“ names the Werkzeug-Voreinstellungen of all drawing tools, in the order of the toolbar (#555)", async () => {
  await openPlan(musterhausBackend());

  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Einstellungen" }));

  const entries = within(screen.getByRole("menu", { name: "Einstellungen" }))
    .getAllByRole("menuitem", { name: /^Werkzeug-Voreinstellungen/ })
    .map((entry) => entry.textContent);
  expect(entries).toEqual([
    "Werkzeug-Voreinstellungen: Wand",
    "Werkzeug-Voreinstellungen: Decke",
    "Werkzeug-Voreinstellungen: Fenster",
    "Werkzeug-Voreinstellungen: Tür",
    "Werkzeug-Voreinstellungen: Treppe",
  ]);
});

test.each([
  { name: "Wand", tool: "wall", field: "Höhe (m)", key: "height" },
  { name: "Decke", tool: "slab", field: "Dicke (m)", key: "thickness" },
  { name: "Fenster", tool: "window", field: "Höhe (m)", key: "height" },
  { name: "Tür", tool: "door", field: "Höhe (m)", key: "height" },
])(
  "the menu entry of $name saves the presets of its tool, with „Auswahl“ still on (#555)",
  async ({ name, tool, field, key }) => {
    const backend = musterhausBackend();
    const saveToolPresets = vi.spyOn(backend, "saveToolPresets");
    await openPlan(backend);

    await chooseFromMenu("Einstellungen", `Werkzeug-Voreinstellungen: ${name}`);
    await changePreset(field, "1.75");

    expect(saveToolPresets).toHaveBeenCalledExactlyOnceWith(tool, [{ key, value: 1.75 }]);
    expect(await findToolButton("Auswahl")).toHaveAttribute("aria-pressed", "true");
  },
);

/** Types `text` into the field `name` of the open dialog of the presets and saves it with OK. */
async function changePreset(name: string, text: string): Promise<void> {
  const dialog = await screen.findByRole("dialog", { name: "Werkzeug-Voreinstellungen" });
  fireEvent.change(await within(dialog).findByRole("textbox", { name }), {
    target: { value: text },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
}

test.each([
  { name: "Decke", entityId: "slab-001", field: "Dicke (m)", at: { x: 2, y: 1.5 } },
  { name: "Fenster", entityId: "window-001", field: "Höhe (m)", at: { x: 2, y: 0.05 } },
  { name: "Tür", entityId: "door-001", field: "Höhe (m)", at: { x: 2, y: 0.05 } },
] as const)(
  "the presets of $name saved in the dialog count as picked up: only then the Spritze gives them to a component (#555)",
  async ({ name, entityId, field, at }) => {
    // Musterhaus with wall-001 from (0, 0) to (4, 0), and nothing saved in any presets.
    const centre = { x: 2, y: 0 };
    const project = mockProject(FOLDER, "Musterhaus");
    project.scenes = [
      mockStoreyScene("storey-ground", [
        { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      ]),
    ];
    const backend = new MockBackendClient({
      recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
      folders: { [FOLDER]: { project } },
    });
    const sprayToolPresets = vi.spyOn(backend, "sprayToolPresets");
    const plan = await openPlan(backend);
    const click = (point: Metres, keys: { altKey?: boolean; ctrlKey?: boolean } = {}) => {
      const pointer = clientPoint(plan, point, centre);
      fireEvent.pointerMove(plan, { ...pointer, ...keys, pointerId: 1 });
      fireEvent.click(plan, { ...pointer, ...keys });
    };
    fireEvent.click(await findToolButton(name));
    if (name === "Decke") {
      await chooseMethod("Rechteck");
      click({ x: 1, y: 1 });
      click({ x: 3, y: 2 });
    } else {
      await within(screen.getByRole("banner")).findByRole("group", { name: "Ankerpunkt" });
      click({ x: 2, y: 0 });
      click({ x: 2.3, y: 0.6 });
    }
    await waitFor(() => expect(viewportContent(plan)?.objectIds).toContain(entityId));

    fireEvent.click(await findToolButton("Auswahl"));
    click(at, { altKey: true, ctrlKey: true });
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(sprayToolPresets).not.toHaveBeenCalled();

    fireEvent.click(await findToolButton(name));
    fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
    await changePreset(field, "1.10");
    fireEvent.click(await findToolButton("Auswahl"));
    click(at, { altKey: true, ctrlKey: true });

    await waitFor(() => expect(sprayToolPresets).toHaveBeenCalledExactlyOnceWith(entityId));
  },
);
