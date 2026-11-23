import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, SceneSlab } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Punkte des Deckenumrisses bearbeiten (#309): an einer ausgewählten Decke bietet die Pet
// Palette am Punkt „Punkt verschieben“ und „Punkt löschen“, an der Kante „Punkt einfügen“, als
// Symbol-Knöpfe; „Punkt löschen“ ist ausgegraut, solange nur drei Punkte bleiben.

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

/** A triangle of a slab, whose points cannot go. */
const TRIANGLE: SceneSlab = {
  entityId: "slab-001",
  outline: [
    { point: [1, 1], bulge: 0 },
    { point: [5, 1], bulge: 0 },
    { point: [1, 3], bulge: 0 },
  ],
  thickness: 0.25,
  top: 0,
};

/** Musterhaus with the short wall-001 from (0, 2) to (0.5, 2) beside the slab `slab`. */
function musterhaus(slab: SceneSlab): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 2 }, end: { x: 0.5, y: 2 } },
  ]);
  scene.meshes.push(
    mockSlabMesh(
      slab.entityId,
      slab.outline.map(({ point }) => point),
      slab.top,
      slab.thickness,
    ),
  );
  scene.slabs = [slab];
  project.scenes = [scene];
  return project;
}

/** The middle of the view: the plan opens on the middle of what it shows, x 0 to 5, y 1 to 3. */
const CENTRE: Metres = { x: 2.5, y: 2 };
/** In the slab and in the triangle, away from their edges and the cut-out. */
const IN_SLAB: Metres = { x: 3.6, y: 1.3 };

function backendOf(project: ProjectState): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-03T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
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

function entryNames(): string[] {
  return within(palette())
    .getAllByRole("button")
    .map((entry) => entry.getAttribute("aria-label") ?? "");
}

test("the selected slab shows handles at the points of its outline and its cut-out", async () => {
  const plan = await planWithSelectedSlab(backendOf(musterhaus(SLAB)));

  expect(viewportContent(plan)?.slabHandles).toEqual([
    {
      entityId: "slab-001",
      points: [
        { x: 1, y: 1 },
        { x: 5, y: 1 },
        { x: 5, y: 3 },
        { x: 1, y: 3 },
        { x: 2, y: 1.5 },
        { x: 3, y: 1.5 },
        { x: 3, y: 2.5 },
        { x: 2, y: 2.5 },
      ],
    },
  ]);
});

test("the Pet Palette at a point offers Punkt verschieben and Punkt löschen, at an edge Punkt einfügen", async () => {
  const plan = await planWithSelectedSlab(backendOf(musterhaus(SLAB)));

  fireEvent.click(plan, at(plan, { x: 5, y: 3 }));
  expect(entryNames()).toEqual([
    "Punkt verschieben",
    "Punkt löschen",
    "Polygon addieren",
    "Polygon abziehen",
  ]);
  fireEvent.keyDown(document.body, { key: "Escape" });

  fireEvent.click(plan, at(plan, { x: 3, y: 1 }));
  expect(entryNames()).toEqual([
    "Punkt einfügen",
    "Polygon addieren",
    "Polygon abziehen",
    "Kante versetzen",
    "Alle Kanten versetzen",
    "Kante krümmen",
    "Kantenwinkel setzen",
  ]);
});

test("Punkt verschieben moves a point of the outline through the backend, one Undo Step", async () => {
  const backend = backendOf(musterhaus(SLAB));
  const editSlabOutline = vi.spyOn(backend, "editSlabOutline");
  const plan = await planWithSelectedSlab(backend);

  fireEvent.click(plan, at(plan, { x: 5, y: 3 }));
  fireEvent.click(plan, at(plan, { x: 6, y: 4 }));

  await waitFor(() => expect(editSlabOutline).toHaveBeenCalledOnce());
  expect(editSlabOutline).toHaveBeenCalledWith({
    slabId: "slab-001",
    ring: { kind: "outline" },
    operation: { kind: "movePoint", index: 2, to: [6, 4] },
  });
  await waitFor(() =>
    expect(viewportContent(plan)?.slabHandles[0]?.points.slice(0, 4)).toEqual([
      { x: 1, y: 1 },
      { x: 5, y: 1 },
      { x: 6, y: 4 },
      { x: 1, y: 3 },
    ]),
  );
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", "Rückgängig: Punkt verschieben (Strg+Z)"),
  );
});

test("Punkt einfügen at an edge of the cut-out sends the new point after the start of the edge", async () => {
  const backend = backendOf(musterhaus(SLAB));
  const editSlabOutline = vi.spyOn(backend, "editSlabOutline");
  const plan = await planWithSelectedSlab(backend);

  fireEvent.click(plan, at(plan, { x: 3, y: 2 }));
  fireEvent.click(plan, at(plan, { x: 3.5, y: 2 }));

  await waitFor(() => expect(editSlabOutline).toHaveBeenCalledOnce());
  expect(editSlabOutline).toHaveBeenCalledWith({
    slabId: "slab-001",
    ring: { kind: "cutout", index: 0 },
    operation: { kind: "insertPoint", edge: 1, point: [3.5, 2] },
  });
});

test("Punkt löschen deletes the point at once", async () => {
  const backend = backendOf(musterhaus(SLAB));
  const editSlabOutline = vi.spyOn(backend, "editSlabOutline");
  const plan = await planWithSelectedSlab(backend);
  fireEvent.click(plan, at(plan, { x: 2, y: 2.5 }));

  fireEvent.click(within(palette()).getByRole("button", { name: "Punkt löschen" }));

  await waitFor(() => expect(editSlabOutline).toHaveBeenCalledOnce());
  expect(editSlabOutline).toHaveBeenCalledWith({
    slabId: "slab-001",
    ring: { kind: "cutout", index: 0 },
    operation: { kind: "deletePoint", index: 3 },
  });
});

test("Punkt löschen is greyed out with the reason while only three points would stay", async () => {
  const backend = backendOf(musterhaus(TRIANGLE));
  const editSlabOutline = vi.spyOn(backend, "editSlabOutline");
  const plan = await planWithSelectedSlab(backend);

  fireEvent.click(plan, at(plan, { x: 5, y: 1 }));

  const remove = within(palette()).getByRole("button", { name: "Punkt löschen" });
  expect(remove).toHaveAttribute("aria-disabled", "true");
  expect(remove).toHaveAttribute(
    "title",
    "Punkt löschen: Ein Punkt lässt sich nur löschen, solange drei Punkte bleiben.",
  );
  fireEvent.click(remove);
  expect(editSlabOutline).not.toHaveBeenCalled();
});
