import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { MOCK_ATTRIBUTES } from "../src/backend/mock/Attributes";
import { mockSlabMesh } from "../src/backend/mock/Scene";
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
