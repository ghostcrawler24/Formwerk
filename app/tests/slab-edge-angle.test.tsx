import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, SceneSlab } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Kantenwinkel pro Kante der Decke (#313): an einer Kante einer ausgewählten Decke bietet die
// Pet Palette zuletzt „Kantenwinkel setzen“ (Symbol `edge-angle`); das Feld „Winkel“ am Zeiger
// zeigt den Winkel der Kante in Grad, Enter setzt ihn in einem Undo-Schritt. Ein Bogen hat
// keinen eigenen Kantenwinkel.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * A slab 4 × 2 m from (1, 1) to (5, 3), its edge from (1, 3) to (1, 1) leaning 20° and the one
 * from (5, 3) to (1, 3) an arc bulging out to y = 3.5.
 */
const SLAB: SceneSlab = {
  entityId: "slab-001",
  outline: [
    { point: [1, 1], bulge: 0 },
    { point: [5, 1], bulge: 0 },
    { point: [5, 3], bulge: 0.25 },
    { point: [1, 3], bulge: 0, edgeAngle: 20 },
  ],
  thickness: 0.25,
  top: 0,
};

/** Musterhaus with the short wall-001 from (0, 2) to (0.5, 2) beside the slab. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 2 }, end: { x: 0.5, y: 2 } },
  ]);
  scene.meshes.push(
    mockSlabMesh(
      SLAB.entityId,
      SLAB.outline.map(({ point }) => point),
      SLAB.top,
      SLAB.thickness,
    ),
  );
  scene.slabs = [SLAB];
  project.scenes = [scene];
  return project;
}

/** The middle of the view: the plan opens on the middle of what it shows, y 1 to 3.5 with the arc. */
const CENTRE: Metres = { x: 2.5, y: 2.25 };
/** In the slab, away from its edges. */
const IN_SLAB: Metres = { x: 3.6, y: 1.3 };

function backendOf(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-03T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

function at(plan: HTMLElement, point: Metres) {
  return clientPoint(plan, point, CENTRE);
}

/** Opens the plan of Musterhaus and selects the slab. */
async function planWithSelectedSlab(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  fireEvent.click(plan, at(plan, IN_SLAB));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["slab-001"]);
  return plan;
}

function palette(): HTMLElement {
  return screen.getByRole("toolbar", { name: "Pet Palette" });
}

function undoTitle(): string | null {
  return within(screen.getByRole("banner"))
    .getByRole("button", { name: "Rückgängig" })
    .getAttribute("title");
}

test("Kantenwinkel setzen at an edge asks for the angle in degrees and Enter sets it as one Undo Step", async () => {
  const backend = backendOf();
  const editSlabOutline = vi.spyOn(backend, "editSlabOutline");
  const plan = await planWithSelectedSlab(backend);
  const statusbar = screen.getByRole("contentinfo");

  fireEvent.click(plan, at(plan, { x: 5, y: 2 }));
  const entries = within(palette()).getAllByRole("button");
  expect(entries.at(-1)).toHaveAttribute("aria-label", "Kantenwinkel setzen");
  fireEvent.click(within(palette()).getByRole("button", { name: "Kantenwinkel setzen" }));

  expect(statusbar).toHaveTextContent(
    "Kantenwinkel in Grad tippen (-80 bis 80, 0 senkrecht), Enter setzt ihn, Escape bricht ab.",
  );
  const field = screen.getByRole("textbox", { name: "Winkel" });
  expect(field).toHaveFocus();
  expect(field).toHaveValue("0");
  fireEvent.change(field, { target: { value: "30" } });
  fireEvent.keyDown(field, { key: "Enter" });

  await waitFor(() => expect(editSlabOutline).toHaveBeenCalledOnce());
  expect(editSlabOutline).toHaveBeenCalledWith({
    slabId: "slab-001",
    ring: { kind: "outline" },
    operation: { kind: "setEdgeAngle", edge: 1, angle: 30 },
  });
  expect(screen.queryByRole("textbox", { name: "Winkel" })).toBeNull();
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Kantenwinkel setzen (Strg+Z)"));
});

test("the field of Kantenwinkel setzen shows the angle the edge has", async () => {
  const plan = await planWithSelectedSlab(backendOf());

  fireEvent.click(plan, at(plan, { x: 1, y: 2 }));
  fireEvent.click(within(palette()).getByRole("button", { name: "Kantenwinkel setzen" }));

  expect(screen.getByRole("textbox", { name: "Winkel" })).toHaveValue("20");
});

test("an angle beyond 80° comes back with the kernel's reason and changes nothing", async () => {
  const backend = backendOf();
  const plan = await planWithSelectedSlab(backend);

  fireEvent.click(plan, at(plan, { x: 3, y: 1 }));
  fireEvent.click(within(palette()).getByRole("button", { name: "Kantenwinkel setzen" }));
  const field = screen.getByRole("textbox", { name: "Winkel" });
  fireEvent.change(field, { target: { value: "85" } });
  fireEvent.keyDown(field, { key: "Enter" });

  expect(
    await screen.findByText(/the edge angle must lie between -80° and 80°, not 85°/),
  ).toBeInTheDocument();
});

test("Kantenwinkel setzen is greyed out with the reason at an arc", async () => {
  const backend = backendOf();
  const editSlabOutline = vi.spyOn(backend, "editSlabOutline");
  const plan = await planWithSelectedSlab(backend);

  fireEvent.click(plan, at(plan, { x: 3, y: 3.5 }));

  const angle = within(palette()).getByRole("button", { name: "Kantenwinkel setzen" });
  expect(angle).toHaveAttribute("aria-disabled", "true");
  expect(angle).toHaveAttribute(
    "title",
    "Kantenwinkel setzen: Nur eine gerade Kante hat einen Kantenwinkel.",
  );
  fireEvent.click(angle);
  expect(editSlabOutline).not.toHaveBeenCalled();
});
