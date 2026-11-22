import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, SceneSlab } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Polygon addieren und abziehen (#310): an einer ausgewählten Decke bietet die Pet Palette an
// einem Punkt, einer Kante und am Körper „Polygon addieren“ und „Polygon abziehen“; man zeichnet
// das Polygon mit den Methoden der Decke, und „Umriss bearbeiten“ ändert den Umriss.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** A slab 4 × 2 m from (1, 1) to (5, 3). */
const SLAB: SceneSlab = {
  entityId: "slab-001",
  outline: [
    { point: [1, 1], bulge: 0 },
    { point: [5, 1], bulge: 0 },
    { point: [5, 3], bulge: 0 },
    { point: [1, 3], bulge: 0 },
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

const CENTRE: Metres = { x: 2.5, y: 2 };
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

/** Draws the polygon `corners` with the method Polygon and closes it with Enter. */
function draw(plan: HTMLElement, corners: readonly Metres[]) {
  for (const corner of corners) {
    fireEvent.click(plan, at(plan, corner));
  }
  fireEvent.keyDown(document.body, { key: "Enter" });
}

test("the Pet Palette at the body of a slab offers Polygon addieren and Polygon abziehen", async () => {
  const plan = await planWithSelectedSlab(backendOf());

  fireEvent.click(plan, at(plan, IN_SLAB));

  const names = within(palette())
    .getAllByRole("button")
    .map((entry) => entry.getAttribute("aria-label"));
  expect(names).toContain("Polygon addieren");
  expect(names).toContain("Polygon abziehen");
});

test("Polygon addieren draws a polygon and widens the outline of the slab in the mock", async () => {
  const backend = backendOf();
  const editSlabOutline = vi.spyOn(backend, "editSlabOutline");
  const plan = await planWithSelectedSlab(backend);

  fireEvent.click(plan, at(plan, { x: 1, y: 3 }));
  fireEvent.click(within(palette()).getByRole("button", { name: "Polygon addieren" }));
  draw(plan, [
    { x: 0.4, y: 1.5 },
    { x: 1.5, y: 1.5 },
    { x: 1.5, y: 2.5 },
    { x: 0.4, y: 2.5 },
  ]);

  await waitFor(() => expect(editSlabOutline).toHaveBeenCalledOnce());
  expect(editSlabOutline).toHaveBeenCalledWith({
    slabId: "slab-001",
    ring: { kind: "outline" },
    operation: {
      kind: "addPolygon",
      ring: [
        { point: [0.4, 1.5], bulge: 0 },
        { point: [1.5, 1.5], bulge: 0 },
        { point: [1.5, 2.5], bulge: 0 },
        { point: [0.4, 2.5], bulge: 0 },
      ],
    },
  });
  await waitFor(() =>
    expect(viewportContent(plan)?.slabHandles[0]?.points).toEqual([
      { x: 1, y: 1 },
      { x: 5, y: 1 },
      { x: 5, y: 3 },
      { x: 1, y: 3 },
      { x: 1, y: 2.5 },
      { x: 0.4, y: 2.5 },
      { x: 0.4, y: 1.5 },
      { x: 1, y: 1.5 },
    ]),
  );
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", "Rückgängig: Polygon addieren (Strg+Z)"),
  );
});

test("Polygon abziehen wholly inside makes a cut-out in the mock", async () => {
  const backend = backendOf();
  const editSlabOutline = vi.spyOn(backend, "editSlabOutline");
  const plan = await planWithSelectedSlab(backend);

  fireEvent.click(plan, at(plan, IN_SLAB));
  fireEvent.click(within(palette()).getByRole("button", { name: "Polygon abziehen" }));
  draw(plan, [
    { x: 2, y: 1.5 },
    { x: 3, y: 1.5 },
    { x: 3, y: 2.5 },
    { x: 2, y: 2.5 },
  ]);

  await waitFor(() => expect(editSlabOutline).toHaveBeenCalledOnce());
  expect(editSlabOutline.mock.calls[0][0].operation.kind).toBe("subtractPolygon");
  await waitFor(() => expect(viewportContent(plan)?.slabHandles[0]?.points).toHaveLength(8));
});

test("a polygon that would cut the slab in two shows the message of the kernel", async () => {
  const backend = backendOf();
  const plan = await planWithSelectedSlab(backend);

  fireEvent.click(plan, at(plan, IN_SLAB));
  fireEvent.click(within(palette()).getByRole("button", { name: "Polygon abziehen" }));
  draw(plan, [
    { x: 2.5, y: 0.5 },
    { x: 3, y: 0.5 },
    { x: 3, y: 3.5 },
    { x: 2.5, y: 3.5 },
  ]);

  expect(await screen.findByText(/would cut slab-001 in pieces/)).toBeInTheDocument();
});
