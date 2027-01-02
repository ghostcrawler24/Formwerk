import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";
import { chooseFromMenu, findToolButton, queryToolButton } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * Musterhaus with wall-001 of 4 m along x on the Erdgeschoss and wall-002 above it on the
 * Obergeschoss, 3 m up, of a layer with the Surface „Putz“.
 */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys.push({ id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 });
  const upper = mockStoreyScene("storey-upper", [
    { entityId: "wall-002", start: { x: 0, y: 0 }, end: { x: 4, y: 0 }, measures: { elevation: 3 } },
  ]);
  upper.meshes[0]!.surfaceId = "surface-plaster";
  upper.surfaces = [
    {
      id: "surface-plaster",
      name: "Putz",
      color: "#f5f5f0",
      texture: "builtin:putz",
      textureSize: [0.5, 0.5],
      roughness: 0.8,
      metalness: 0,
      transparency: 0,
      textureAlpha: false,
      emission: null,
    },
  ];
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
    upper,
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** Opens Musterhaus from the start screen, once the plan of the Erdgeschoss listens to keys. */
async function openMusterhaus(backend = musterhausBackend()): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
}

/** The selected tab of the middle. */
function selectedTab(): string | null {
  return within(document.querySelector<HTMLElement>(".shell-tabs")!)
    .getAllByRole("tab")
    .find((tab) => tab.getAttribute("aria-selected") === "true")?.textContent ?? null;
}

test("the action „3D“ opens the tab 3D, which shows the walls of every Storey perspectively, each layer in the colour of its Surface", async () => {
  await openMusterhaus();

  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));

  const view = await screen.findByRole("img", { name: "3D" });
  expect(selectedTab()).toBe("3D · main");
  const content = modelViewportContent(view);
  expect(content?.projection).toBe("perspective");
  expect(content?.objectIds).toEqual(["wall-001", "wall-002"]);
  expect(content?.layers.map((layer) => layer.color)).toEqual([
    expect.any(String),
    "#f5f5f0",
  ]);
});

test("F3 switches to 3D and F2 back to the floor plan shown last; Tab switches neither way (#159)", async () => {
  await openMusterhaus();

  fireEvent.keyDown(document.body, { key: "Tab" });
  expect(selectedTab()).toBe("Grundriss Erdgeschoss · main");
  fireEvent.keyDown(document.body, { key: "F3" });
  await screen.findByRole("img", { name: "3D" });
  expect(selectedTab()).toBe("3D · main");

  fireEvent.keyDown(document.body, { key: "Tab" });
  expect(selectedTab()).toBe("3D · main");
  fireEvent.keyDown(document.body, { key: "F2" });
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });

  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Obergeschoss · main" }));
  await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  fireEvent.keyDown(document.body, { key: "F3" });
  await screen.findByRole("img", { name: "3D" });
  fireEvent.keyDown(document.body, { key: "F2" });
  const plan = await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-002"]);
});

test("F3 in 3D and F2 in the floor plan leave the tab as it is and do nothing else, e.g. open no search of the browser (#159)", async () => {
  await openMusterhaus();

  expect(fireEvent.keyDown(document.body, { key: "F2" })).toBe(false);
  expect(selectedTab()).toBe("Grundriss Erdgeschoss · main");
  fireEvent.keyDown(document.body, { key: "F3" });
  await screen.findByRole("img", { name: "3D" });
  expect(fireEvent.keyDown(document.body, { key: "F3" })).toBe(false);
  expect(selectedTab()).toBe("3D · main");
});

test("the action „3D“ names F3 as its key (#159)", async () => {
  await openMusterhaus();

  expect(within(screen.getByRole("banner")).getByRole("button", { name: "3D" })).toHaveAttribute(
    "title",
    "3D (F3)",
  );
});

test("in 3D a click selects a wall, shown highlighted with its ID in the hint text, and offers no tool to edit it", async () => {
  const backend = musterhausBackend();
  await openMusterhaus(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  const view = await screen.findByRole("img", { name: "3D" });

  // The camera looks at the middle of both walls, which stand one above the other, into the
  // gap between them; 30 px below lies wall-001. These are pixels of the 3D view, no points of
  // the floor plan, so they are no metres.
  fireEvent.click(view, { clientX: 400, clientY: 330 });

  expect(modelViewportContent(view)?.highlightedIds).toEqual(["wall-001"]);
  expect(statusbar).toHaveTextContent("wall-001");
  expect(queryToolButton("Wand")).toBeNull();

  fireEvent.click(view, { clientX: 5, clientY: 5 });
  expect(modelViewportContent(view)?.highlightedIds).toEqual([]);
  expect(statusbar).toHaveTextContent("Bereit.");
});

/** Opens the tab 3D by its action and gives its view. */
async function openThreeD(): Promise<HTMLElement> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  return screen.findByRole("img", { name: "3D" });
}

test("the tab 3D switches between simply shaded and fully rendered with the material of the Surfaces, for as long as the project is open, without telling the backend", async () => {
  const backend = musterhausBackend();
  await openMusterhaus(backend);
  const called = Object.getOwnPropertyNames(Object.getPrototypeOf(backend))
    // The floor plan asks once whether tool presets are saved (Spritze, #199), for the Comment
    // Threads of its bubbles (#388) and which branches there are for its choice „Überlagern“
    // (#392); not about 3D. What is shown, the core hears to draw it first (#667).
    .filter(
      (name) =>
        name !== "constructor" &&
        name !== "hasSavedToolPresets" &&
        name !== "commentThreads" &&
        name !== "branches" &&
        name !== "showPlans",
    )
    .map((name) => vi.spyOn(backend, name as keyof MockBackendClient));
  let view = await openThreeD();
  const mode = screen.getByRole("radiogroup", { name: "Darstellungsart" });
  expect(within(mode).getByRole("radio", { name: "Einfach schattiert" })).toBeChecked();
  expect(modelViewportContent(view)?.displayMode).toBe("shaded");

  fireEvent.click(within(mode).getByRole("radio", { name: "Voll gerendert" }));

  expect(within(mode).getByRole("radio", { name: "Voll gerendert" })).toBeChecked();
  expect(modelViewportContent(view)?.displayMode).toBe("rendered");
  expect(modelViewportContent(view)?.shadows).toBe(true);
  expect(modelViewportContent(view)?.layers[1]?.material).toEqual({
    texture: "putz",
    textureSize: [0.5, 0.5],
    roughness: 0.8,
    metalness: 0,
    opacity: 1,
    emission: null,
    textureAlpha: false,
  });

  // Away to the floor plan and back: the tab keeps its display mode.
  fireEvent.keyDown(document.body, { key: "F2" });
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.keyDown(document.body, { key: "F3" });
  view = await screen.findByRole("img", { name: "3D" });
  expect(modelViewportContent(view)?.displayMode).toBe("rendered");
  expect(
    within(screen.getByRole("radiogroup", { name: "Darstellungsart" })).getByRole("radio", {
      name: "Voll gerendert",
    }),
  ).toBeChecked();
  for (const spy of called) {
    expect(spy).not.toHaveBeenCalled();
  }

  // The project does not keep it: opened again, 3D is simply shaded.
  await chooseFromMenu("Projekt", "Projekt schließen");
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  view = await openThreeD();
  expect(modelViewportContent(view)?.displayMode).toBe("shaded");
});

test("the tab 3D closes with its × like any tab; the action „3D“ opens it again, active and in the display mode chosen before", async () => {
  await openMusterhaus();
  await openThreeD();
  fireEvent.click(screen.getByRole("radio", { name: "Voll gerendert" }));

  fireEvent.click(screen.getByRole("button", { name: "3D · main schließen" }));

  expect(screen.queryByRole("tab", { name: "3D · main" })).toBeNull();
  expect(screen.queryByRole("img", { name: "3D" })).toBeNull();
  // 3D is the last tab, so the one to its left becomes active.
  expect(selectedTab()).toBe("Grundriss Obergeschoss · main");

  const view = await openThreeD();

  expect(selectedTab()).toBe("3D · main");
  expect(modelViewportContent(view)?.displayMode).toBe("rendered");
});

test("with the tab 3D closed, F3 in the floor plan opens it again", async () => {
  await openMusterhaus();
  fireEvent.click(screen.getByRole("button", { name: "3D · main schließen" }));

  fireEvent.keyDown(document.body, { key: "F3" });

  await screen.findByRole("img", { name: "3D" });
  expect(selectedTab()).toBe("3D · main");
});

test("F2 in 3D opens the floor plan shown last again, also when its tab was closed", async () => {
  await openMusterhaus();
  await openThreeD();
  fireEvent.click(screen.getByRole("button", { name: "Grundriss Erdgeschoss · main schließen" }));
  expect(screen.queryByRole("tab", { name: "Grundriss Erdgeschoss · main" })).toBeNull();

  fireEvent.keyDown(document.body, { key: "F2" });

  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(selectedTab()).toBe("Grundriss Erdgeschoss · main");
});

test("a wall on a Layer with „3D als Drahtmodell“ shows in 3D only its edges, simply shaded and fully rendered; the floor plan stays as it is (#172)", async () => {
  await openMusterhaus();
  let view = await openThreeD();
  const drawn = () =>
    modelViewportContent(view)?.layers.map(({ entityId, faces, edges }) => ({
      entityId,
      faces,
      edges,
    }));
  expect(drawn()).toEqual([
    { entityId: "wall-001", faces: true, edges: true },
    { entityId: "wall-002", faces: true, edges: true },
  ]);
  fireEvent.keyDown(document.body, { key: "F2" });
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  const planOf = () => {
    const content = viewportContent(plan);
    return { objectIds: content?.objectIds, plan: content?.plan };
  };
  const planBefore = planOf();

  // Attribute › Layer: „3D als Drahtmodell“ for the Layer „Wand“ of both walls.
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Attribute" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Layer" }));
  const dialog = await screen.findByRole("dialog", { name: "Layer" });
  await within(dialog).findByRole("option", { name: /Wand/ });
  const wireframe = within(dialog).getByRole("checkbox", { name: "3D als Drahtmodell" });
  expect(wireframe).not.toBeChecked();
  fireEvent.click(wireframe);
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Layer" })).toBeNull());

  expect(planOf()).toEqual(planBefore);
  fireEvent.keyDown(document.body, { key: "F3" });
  view = await screen.findByRole("img", { name: "3D" });
  expect(drawn()).toEqual([
    { entityId: "wall-001", faces: false, edges: true },
    { entityId: "wall-002", faces: false, edges: true },
  ]);
  fireEvent.click(screen.getByRole("radio", { name: "Voll gerendert" }));
  expect(drawn()).toEqual([
    { entityId: "wall-001", faces: false, edges: true },
    { entityId: "wall-002", faces: false, edges: true },
  ]);
});

test("the tab 3D draws the model edges the backend sends with the meshes, and a change builds only the new wall (#621)", async () => {
  const backend = musterhausBackend();
  const real = backend.meshes.bind(backend);
  // Only the first edge of each mesh: what the view cannot have found in the faces itself.
  const sent = new Map<string, number[]>();
  vi.spyOn(backend, "meshes").mockImplementation(async (keys) => {
    const found = await real(keys);
    const meshes = new Map(
      [...found.meshes].map(([key, mesh]) => [key, { ...mesh, edges: mesh.edges.slice(0, 6) }]),
    );
    meshes.forEach(({ edges }, key) => sent.set(key, [...edges]));
    return { ...found, meshes };
  });
  await openMusterhaus(backend);
  const view = await openThreeD();

  const before = modelViewportContent(view)!.resources;
  expect(Object.fromEntries(before.geometries.map(({ meshKey, edges }) => [meshKey, edges]))).toEqual(
    Object.fromEntries(sent),
  );
  expect(before.built).toBe(2);

  fireEvent.click(view, { button: 0, clientX: 400, clientY: 330 });
  expect(modelViewportContent(view)!.highlightedIds).toHaveLength(1);
  fireEvent.click(screen.getByRole("radio", { name: "Voll gerendert" }));
  expect(modelViewportContent(view)!.resources.built).toBe(2);

  // A copy of the wall: one more to build, the two others stay.
  const copyToClipboard = vi.spyOn(backend, "copyToClipboard");
  fireEvent.keyDown(document.body, { key: "c", ctrlKey: true });
  await waitFor(() => expect(copyToClipboard).toHaveBeenCalledOnce());
  await act(async () => void (await copyToClipboard.mock.results[0]!.value));
  fireEvent.keyDown(document.body, { key: "v", ctrlKey: true });
  await waitFor(() => expect(modelViewportContent(view)!.objectIds).toHaveLength(3));
  expect(modelViewportContent(view)!.resources.built).toBe(3);
});
