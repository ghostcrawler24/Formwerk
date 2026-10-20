import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the views get 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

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
      texture: null,
      textureSize: [1, 1],
      roughness: 0.8,
      metalness: 0,
      transparency: 0,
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
  await within(screen.getByRole("banner")).findByRole("button", { name: "Wand" });
}

/** The selected tab of the middle. */
function selectedTab(): string | null {
  return screen
    .getAllByRole("tab")
    .find((tab) => tab.getAttribute("aria-selected") === "true")?.textContent ?? null;
}

test("the action „3D“ opens the tab 3D, which shows the walls of every Storey perspectively, each layer in the colour of its Surface", async () => {
  await openMusterhaus();

  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));

  const view = await screen.findByRole("img", { name: "3D" });
  expect(selectedTab()).toBe("3D");
  const content = modelViewportContent(view);
  expect(content?.projection).toBe("perspective");
  expect(content?.objectIds).toEqual(["wall-001", "wall-002"]);
  expect(content?.layers.map((layer) => layer.color)).toEqual([
    expect.any(String),
    "#f5f5f0",
  ]);
});

test("Tab switches between 3D and the floor plan shown last", async () => {
  await openMusterhaus();

  fireEvent.keyDown(document.body, { key: "Tab" });
  await screen.findByRole("img", { name: "3D" });
  expect(selectedTab()).toBe("3D");

  fireEvent.keyDown(document.body, { key: "Tab" });
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });

  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Obergeschoss" }));
  await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  fireEvent.keyDown(document.body, { key: "Tab" });
  await screen.findByRole("img", { name: "3D" });
  fireEvent.keyDown(document.body, { key: "Tab" });
  const plan = await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-002"]);
});

test("in 3D a click selects a wall, shown highlighted with its ID in the hint text, and offers no tool to edit it", async () => {
  const backend = musterhausBackend();
  await openMusterhaus(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  const view = await screen.findByRole("img", { name: "3D" });

  // The camera looks at the middle of both walls, which stand one above the other, into the
  // gap between them; 30 px below lies wall-001.
  fireEvent.click(view, { clientX: 400, clientY: 330 });

  expect(modelViewportContent(view)?.highlightedIds).toEqual(["wall-001"]);
  expect(statusbar).toHaveTextContent("wall-001");
  const banner = within(screen.getByRole("banner"));
  expect(banner.queryByRole("button", { name: "Wand" })).toBeNull();

  fireEvent.click(view, { clientX: 5, clientY: 5 });
  expect(modelViewportContent(view)?.highlightedIds).toEqual([]);
  expect(statusbar).toHaveTextContent("Bereit.");
});
