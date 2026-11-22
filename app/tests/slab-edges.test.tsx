import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, SceneSlab } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Kante der Decke versetzen und krümmen (#311): an einer Kante einer ausgewählten Decke bietet
// die Pet Palette nach „Punkt einfügen“ „Kante versetzen“, „Alle Kanten versetzen“ und „Kante
// krümmen“, als Symbol-Knöpfe; der Klick auf die Kante ist der Bezugspunkt, der nächste Klick
// gibt Abstand bzw. Bogenpunkt.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** A slab 4 × 2 m from (1, 1) to (5, 3) with a cut-out from (2, 1.5) to (3, 2.5). */
const SLAB: SceneSlab = {
  entityId: "slab-001",
  outline: [
    { point: [1, 1], bulge: 0 },
    { point: [5, 1], bulge: 0 },
    { point: [5, 3], bulge: 0 },
    { point: [1, 3], bulge: 0 },
  ],
  cutouts: [
    [
      { point: [2, 1.5], bulge: 0 },
      { point: [3, 1.5], bulge: 0 },
      { point: [3, 2.5], bulge: 0 },
      { point: [2, 2.5], bulge: 0 },
    ],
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

/** The middle of the view: the plan opens on the middle of what it shows, x 0 to 5, y 1 to 3. */
const CENTRE: Metres = { x: 2.5, y: 2 };
/** In the slab, away from its edges and the cut-out. */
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

/** Clicks the edge at `point` and chooses `action` in the Pet Palette there. */
function chooseAtEdge(plan: HTMLElement, point: Metres, action: string) {
  fireEvent.click(plan, at(plan, point));
  const palette = screen.getByRole("toolbar", { name: "Pet Palette" });
  fireEvent.click(within(palette).getByRole("button", { name: action }));
}

function undoTitle(): string | null {
  return within(screen.getByRole("banner"))
    .getByRole("button", { name: "Rückgängig" })
    .getAttribute("title");
}

test("the Pet Palette at an edge offers Kante versetzen, Alle Kanten versetzen and Kante krümmen after Punkt einfügen", async () => {
  const plan = await planWithSelectedSlab(backendOf());

  fireEvent.click(plan, at(plan, { x: 3, y: 1 }));

  const palette = screen.getByRole("toolbar", { name: "Pet Palette" });
  expect(
    within(palette)
      .getAllByRole("button")
      .map((entry) => entry.getAttribute("aria-label")),
  ).toEqual([
    "Punkt einfügen",
    "Polygon addieren",
    "Polygon abziehen",
    "Kante versetzen",
    "Alle Kanten versetzen",
    "Kante krümmen",
    "Kantenwinkel setzen",
  ]);
  for (const entry of within(palette).getAllByRole("button")) {
    expect(entry).not.toHaveTextContent(/\w/);
  }
});

test("Kante versetzen moves an edge of the outline as far as the next click lies across it, one Undo Step", async () => {
  const backend = backendOf();
  const editSlabOutline = vi.spyOn(backend, "editSlabOutline");
  const plan = await planWithSelectedSlab(backend);

  chooseAtEdge(plan, { x: 5, y: 2 }, "Kante versetzen");
  fireEvent.click(plan, at(plan, { x: 6, y: 2.5 }));

  await waitFor(() => expect(editSlabOutline).toHaveBeenCalledOnce());
  expect(editSlabOutline).toHaveBeenCalledWith({
    slabId: "slab-001",
    ring: { kind: "outline" },
    operation: { kind: "offsetEdge", edge: 1, distance: 1 },
  });
  await waitFor(() =>
    expect(viewportContent(plan)?.slabHandles[0]?.points.slice(0, 4)).toEqual([
      { x: 1, y: 1 },
      { x: 6, y: 1 },
      { x: 6, y: 3 },
      { x: 1, y: 3 },
    ]),
  );
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Kante versetzen (Strg+Z)"));
});

test("Alle Kanten versetzen at an edge of the cut-out lets the whole cut-out grow", async () => {
  const backend = backendOf();
  const editSlabOutline = vi.spyOn(backend, "editSlabOutline");
  const plan = await planWithSelectedSlab(backend);

  chooseAtEdge(plan, { x: 3, y: 2 }, "Alle Kanten versetzen");
  fireEvent.click(plan, at(plan, { x: 3.25, y: 2 }));

  await waitFor(() => expect(editSlabOutline).toHaveBeenCalledOnce());
  expect(editSlabOutline).toHaveBeenCalledWith({
    slabId: "slab-001",
    ring: { kind: "cutout", index: 0 },
    operation: { kind: "offsetAll", distance: 0.25 },
  });
  await waitFor(() =>
    expect(viewportContent(plan)?.slabHandles[0]?.points.slice(4)).toEqual([
      { x: 1.75, y: 1.25 },
      { x: 3.25, y: 1.25 },
      { x: 3.25, y: 2.75 },
      { x: 1.75, y: 2.75 },
    ]),
  );
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Alle Kanten versetzen (Strg+Z)"));
});

test("Kante krümmen bends an edge of the outline through the next click", async () => {
  const backend = backendOf();
  const editSlabOutline = vi.spyOn(backend, "editSlabOutline");
  const plan = await planWithSelectedSlab(backend);

  chooseAtEdge(plan, { x: 3, y: 1 }, "Kante krümmen");
  fireEvent.click(plan, at(plan, { x: 3, y: 0.5 }));

  await waitFor(() => expect(editSlabOutline).toHaveBeenCalledOnce());
  expect(editSlabOutline).toHaveBeenCalledWith({
    slabId: "slab-001",
    ring: { kind: "outline" },
    operation: { kind: "curveEdge", edge: 0, through: [3, 0.5] },
  });
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Kante krümmen (Strg+Z)"));
});
