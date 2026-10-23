import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import {
  MockBackendClient,
  mockProject,
  type MockAttributeEntry,
  type MockBackendState,
} from "../src/backend/MockBackendClient";
import { findToolButton } from "./shellButtons";

/*
 * Aktive Ebene (#177) at Seam C: the switch „Neue Bauteile auf die aktive Ebene“ in the group
 * Ebenen of „Arbeitsumgebung“; while it is on, the panel „Ebenen“ marks the active Layer, a
 * click on the marking of another Layer makes that one active, every new wall of every
 * method gets it as `layerRef` and the infobox of the wall tool shows it. None of it goes
 * to the backend: it holds for the session only.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px. The Storey has no walls, so the plan
  // shows the project origin in its middle at 50 px per metre.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/** „Wand“ at the top, „Stützen“ in „Tragwerk“, the hidden „Möbel“ in „Möblierung“. */
const LAYERS: MockAttributeEntry[] = [
  { id: "layer-001", values: { name: "Wand", visible: true } },
  { id: "layer-002", values: { name: "Stützen", visible: true, folder: "Tragwerk" } },
  { id: "layer-003", values: { name: "Möbel", visible: false, folder: "Möblierung" } },
];

/** The mock with the empty project Musterhaus and {@link LAYERS}. */
function musterhausBackend(toolPresets?: MockBackendState["toolPresets"]): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
    attributes: { layer: LAYERS },
    toolPresets,
  });
}

/** Opens Musterhaus; the plan of the Erdgeschoss once the panel „Ebenen“ lists „Wand“. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  await within(layerTree()).findByRole("treeitem", { name: "Wand" });
  return plan;
}

/** The tree of the panel „Ebenen“. */
function layerTree(): HTMLElement {
  const left = screen.getByRole("complementary", { name: "Linkes Panel" });
  return within(left).getByRole("tree", { name: "Layer" });
}

/** The marking of the active Layer at the Layer `name`; `null` without one. */
function marking(name: string): HTMLElement | null {
  return within(layerTree()).queryByRole("button", { name: `Aktive Ebene: ${name}` });
}

/** Switches „Neue Bauteile auf die aktive Ebene“ in „Arbeitsumgebung“ to `on`, then OK. */
async function setActiveLayerOption(on: boolean): Promise<void> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Einstellungen" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Arbeitsumgebung" }));
  const dialog = await screen.findByRole("dialog", { name: "Arbeitsumgebung" });
  const group = within(dialog).getByRole("group", { name: "Ebenen" });
  const option = within(group).getByRole("checkbox", {
    name: "Neue Bauteile auf die aktive Ebene",
  });
  if ((option as HTMLInputElement).checked !== on) {
    fireEvent.click(option);
  }
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
}

/** Every method of the backend called after this, in order. */
function watchBackend(backend: MockBackendClient): () => string[] {
  const names = Object.getOwnPropertyNames(MockBackendClient.prototype).filter(
    (name) => name !== "constructor",
  ) as (keyof MockBackendClient)[];
  const spies = names.map((name) => ({ name, spy: vi.spyOn(backend, name) }));
  return () =>
    spies
      .flatMap(({ name, spy }) => spy.mock.invocationCallOrder.map((order) => ({ name, order })))
      .sort((a, b) => a.order - b.order)
      .map(({ name }) => name);
}

/** The point (x, y) in metres on the plan, which shows the origin in its middle at 50 px/m. */
function at(x: number, y: number): { clientX: number; clientY: number } {
  return { clientX: 400 + 50 * x, clientY: 300 - 50 * y };
}

/** Switches the wall tool on with the method `label`, chosen in the infobox field „Methode“. */
async function wallToolWith(label: string): Promise<void> {
  const button = await findToolButton("Wand");
  if (button.getAttribute("aria-pressed") !== "true") {
    fireEvent.click(button);
  }
  const field = await within(
    within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" }),
  ).findByRole("combobox", { name: "Methode" });
  const option = within(field).getByRole("option", { name: label });
  fireEvent.change(field, { target: { value: (option as HTMLOptionElement).value } });
}

/** The Layer of each wall `call` sent, a call of `createWall` or `createWalls`. */
function sentLayers(walls: readonly { parameters: { key: string; value: unknown }[] }[]): unknown[] {
  return walls.map((wall) => wall.parameters.find(({ key }) => key === "layerRef")?.value);
}

test("the switch „Neue Bauteile auf die aktive Ebene“ is off at first; on, the panel marks the first Layer as active and a click on another marking makes that one active, without the backend", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  expect(marking("Wand")).toBeNull();
  const calls = watchBackend(backend);

  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Einstellungen" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Arbeitsumgebung" }));
  const dialog = await screen.findByRole("dialog", { name: "Arbeitsumgebung" });
  expect(
    within(within(dialog).getByRole("group", { name: "Ebenen" })).getByRole("checkbox", {
      name: "Neue Bauteile auf die aktive Ebene",
    }),
  ).not.toBeChecked();
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));
  await setActiveLayerOption(true);

  expect(marking("Wand")).toHaveAttribute("aria-pressed", "true");
  expect(marking("Stützen")).toHaveAttribute("aria-pressed", "false");
  expect(marking("Möbel")).toHaveAttribute("aria-pressed", "false");

  fireEvent.click(marking("Stützen")!);

  expect(marking("Stützen")).toHaveAttribute("aria-pressed", "true");
  expect(marking("Wand")).toHaveAttribute("aria-pressed", "false");
  expect(within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" })).toBeDisabled();

  // Off, the panel marks nothing; on again, the Layer chosen is still the active one.
  await setActiveLayerOption(false);
  expect(marking("Stützen")).toBeNull();
  await setActiveLayerOption(true);
  expect(marking("Stützen")).toHaveAttribute("aria-pressed", "true");
  expect(calls()).toEqual([]);
});

test("with the switch off a new wall gets the Layer of its presets; on, every wall of every method gets the active Layer", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openPlan(backend);

  await wallToolWith("Einzeln");
  fireEvent.click(plan, at(0, 0));
  fireEvent.click(plan, at(4, 0));
  await waitFor(() => expect(createWall).toHaveBeenCalledTimes(1));
  expect(sentLayers([createWall.mock.calls[0][0]])).toEqual(["layer-001"]);

  await setActiveLayerOption(true);
  fireEvent.click(marking("Stützen")!);

  fireEvent.click(plan, at(0, 2));
  fireEvent.click(plan, at(4, 2));
  await waitFor(() => expect(createWall).toHaveBeenCalledTimes(2));
  expect(sentLayers([createWall.mock.calls[1][0]])).toEqual(["layer-002"]);
  // The other values stay those of the presets.
  expect(createWall.mock.calls[1][0].parameters).toEqual(
    expect.arrayContaining([
      { key: "thickness", value: 0.24 },
      { key: "height", value: 2.8 },
    ]),
  );

  await wallToolWith("Rechteck");
  fireEvent.click(plan, at(0, -4));
  fireEvent.click(plan, at(3, -2));
  await waitFor(() => expect(createWalls).toHaveBeenCalledTimes(1));
  expect(sentLayers(createWalls.mock.calls[0][0])).toEqual([
    "layer-002",
    "layer-002",
    "layer-002",
    "layer-002",
  ]);

  await wallToolWith("Polywand");
  fireEvent.click(plan, at(-6, 0));
  fireEvent.click(plan, at(-6, 3));
  fireEvent.click(plan, at(-4, 3));
  fireEvent.doubleClick(plan, at(-4, 3));
  await waitFor(() => expect(createWalls).toHaveBeenCalledTimes(2));
  expect(sentLayers(createWalls.mock.calls[1][0])).toEqual(["layer-002", "layer-002"]);

  // The mock creates each wall of „Wände anlegen“ with „Wand anlegen“.
  const before = createWall.mock.calls.length;
  await wallToolWith("Bogen: drei Punkte");
  fireEvent.click(plan, at(-6, -4));
  fireEvent.click(plan, at(-5, -3));
  fireEvent.click(plan, at(-4, -4));
  await waitFor(() => expect(createWall).toHaveBeenCalledTimes(before + 1));
  expect(sentLayers([createWall.mock.lastCall![0]])).toEqual(["layer-002"]);
  expect(screen.queryByRole("alert")).toBeNull();
});

test("with the switch on, the infobox of the wall tool shows the active Layer as „Layer“, read only; off, it has no field Layer", async () => {
  await openPlan(musterhausBackend());
  const infobox = within(within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" }));
  await wallToolWith("Einzeln");
  await infobox.findByRole("textbox", { name: "Höhe" });
  expect(infobox.queryByRole("combobox", { name: "Layer" })).toBeNull();

  await setActiveLayerOption(true);

  const layer = await infobox.findByRole("combobox", { name: "Layer" });
  expect(layer).toHaveValue("layer-001");
  expect(layer).toHaveDisplayValue("Wand");
  expect(layer).toBeDisabled();

  fireEvent.click(marking("Möbel")!);

  await waitFor(() => expect(layer).toHaveDisplayValue("Möbel"));
  expect(layer).toBeDisabled();
});

test("a new wall on a hidden Layer, the active one or that of the presets, shows the notice of the core", async () => {
  const backend = musterhausBackend({ wall: { layerRef: "layer-003" } });
  const plan = await openPlan(backend);
  await wallToolWith("Einzeln");

  fireEvent.click(plan, at(0, 0));
  fireEvent.click(plan, at(4, 0));

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Die neue Wand liegt auf dem ausgeblendeten Layer „Möbel“ und ist nicht zu sehen.",
  );

  await setActiveLayerOption(true);
  fireEvent.click(marking("Möbel")!);
  const createWalls = vi.spyOn(backend, "createWalls");
  await wallToolWith("Rechteck");
  fireEvent.click(plan, at(0, 2));
  fireEvent.click(plan, at(3, 4));

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  await waitFor(() =>
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Die neuen Wände liegen auf dem ausgeblendeten Layer „Möbel“ und sind nicht zu sehen.",
    ),
  );
});

test("a deleted active Layer falls back to the first Layer, and the notice names the active Layer", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await setActiveLayerOption(true);
  fireEvent.click(marking("Stützen")!);
  await wallToolWith("Einzeln");
  // Deleted elsewhere, while the wall tool still knows it.
  await backend.changeCadAttributes([{ action: "delete", id: "layer-002" }]);
  const createWall = vi.spyOn(backend, "createWall");

  fireEvent.click(plan, at(0, 0));
  fireEvent.click(plan, at(4, 0));

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Die aktive Ebene „Stützen“ gibt es im Projekt nicht; die Wand liegt auf „Wand“.",
  );
  expect(screen.getByRole("alert")).not.toHaveTextContent("Voreinstellung");
  expect(sentLayers(createWall.mock.calls.map(([wall]) => wall))).toEqual(["layer-001"]);
});
