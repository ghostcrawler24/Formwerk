import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, SceneSlab } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Gefälle der Decke (#314): an einer gewählten Decke setzt „Gefälle“ in der Pet Palette mit
// zwei Klicks (Startpunkt, Richtung) und einem Wert in % den Pfeil, den der Grundriss zeigt; am
// Pfeil der gewählten Decke verschieben, drehen und löschen ihn die Befehle der Pet Palette.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** A slab 4 × 2 m from (1, 1) to (5, 3), 0.25 m thick, its top on the ground floor. */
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

/** The slab with an arrow of 2 % from (2, 2) along +x: its shaft runs to (3, 2). */
const SLOPED: SceneSlab = {
  ...SLAB,
  slopes: [{ start: [2, 2], direction: [1, 0], slope: 0.02 }],
};

/** Musterhaus with only `slab` on the Erdgeschoss; the plan shows it around its middle (3, 2). */
function musterhaus(slab: SceneSlab): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground");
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

const CENTRE: Metres = { x: 3, y: 2 };
/** In the slab, away from its edges and from the arrow. */
const IN_SLAB: Metres = { x: 4, y: 2.6 };
/** On the shaft of the arrow of {@link SLOPED}. */
const ON_ARROW: Metres = { x: 2.5, y: 2 };

function backendOf(project: ProjectState): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-03T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

function at(plan: HTMLElement, point: Metres) {
  return clientPoint(plan, point, CENTRE);
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

function palette(): HTMLElement {
  return screen.getByRole("toolbar", { name: "Pet Palette" });
}

/** The entries of the open Pet Palette: name, and whether it is the action on. */
function entries(): { name: string; active: boolean }[] {
  return within(palette())
    .getAllByRole("button")
    .map((entry) => ({
      name: entry.getAttribute("aria-label") ?? "",
      active: entry.getAttribute("aria-pressed") === "true",
    }));
}

/** How many lines of the floor plan the slab has: its contour, and two per arrow. */
function slabLines(plan: HTMLElement): number {
  return (viewportContent(plan)?.plan?.lines ?? []).filter(
    (line) => line.entityId === "slab-001",
  ).length;
}

/** Selects the slab and opens the Pet Palette on its body. */
function openBodyPalette(plan: HTMLElement): void {
  fireEvent.click(plan, at(plan, IN_SLAB));
  fireEvent.click(plan, at(plan, IN_SLAB));
}

test("„Gefälle“ stands in the Pet Palette of a selected slab as a symbol without text", async () => {
  const plan = await openPlan(backendOf(musterhaus(SLAB)));

  openBodyPalette(plan);

  expect(entries().at(-1)).toEqual({ name: "Gefälle", active: false });
  const slope = within(palette()).getByRole("button", { name: "Gefälle" });
  expect(slope.textContent).toBe("");
  expect(slope.querySelector("svg")).not.toBeNull();
  expect(slope).not.toHaveAttribute("aria-disabled", "true");
});

test("two clicks and 2 % set the slope of the whole slab, and the plan shows its arrow", async () => {
  const backend = backendOf(musterhaus(SLAB));
  const editSlabSlope = vi.spyOn(backend, "editSlabSlope");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  expect(slabLines(plan)).toBe(1);
  openBodyPalette(plan);

  fireEvent.click(within(palette()).getByRole("button", { name: "Gefälle" }));
  expect(statusbar).toHaveTextContent("Startpunkt des Gefälles klicken, Escape bricht ab.");
  fireEvent.click(plan, at(plan, { x: 2, y: 1.5 }));
  expect(statusbar).toHaveTextContent("Richtung des Gefälles klicken, Escape bricht ab.");
  fireEvent.pointerMove(plan, { ...at(plan, { x: 4, y: 1.5 }), pointerId: 1 });
  // The preview shows the arrow towards the pointer: its shaft and the two strokes of its head.
  expect(viewportContent(plan)?.preview.filter((shape) => shape.kind === "line")).toHaveLength(3);
  fireEvent.click(plan, at(plan, { x: 4, y: 1.5 }));
  const field = screen.getByRole("textbox", { name: "Gefälle" });
  expect(field).toHaveFocus();
  fireEvent.change(field, { target: { value: "2" } });
  fireEvent.keyDown(field, { key: "Enter" });

  expect(editSlabSlope).toHaveBeenCalledExactlyOnceWith({
    slabId: "slab-001",
    operation: {
      kind: "set",
      index: null,
      slope: {
        start: [expect.closeTo(2, 6), expect.closeTo(1.5, 6)],
        direction: [expect.closeTo(2, 6), expect.closeTo(0, 6)],
        slope: 0.02,
        layer: null,
      },
    },
  });
  expect(screen.queryByRole("textbox", { name: "Gefälle" })).toBeNull();
  // The contour and the arrow: its shaft and its head.
  await waitFor(() => expect(slabLines(plan)).toBe(3));
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", "Rückgängig: Gefälle setzen (Strg+Z)"),
  );
});

test("a value in degrees counts with „°“, a layer goes in „Schicht“, what is no slope or layer is marked, and a second slope replaces the first", async () => {
  const backend = backendOf(musterhaus(SLOPED));
  const editSlabSlope = vi.spyOn(backend, "editSlabSlope");
  const plan = await openPlan(backend);
  openBodyPalette(plan);
  fireEvent.click(within(palette()).getByRole("button", { name: "Gefälle" }));
  fireEvent.click(plan, at(plan, { x: 4, y: 2 }));
  fireEvent.click(plan, at(plan, { x: 4, y: 1.5 }));

  const field = screen.getByRole("textbox", { name: "Gefälle" });
  fireEvent.change(field, { target: { value: "-1" } });
  fireEvent.keyDown(field, { key: "Tab" });
  const layer = screen.getByRole("textbox", { name: "Schicht" });
  expect(layer).toHaveFocus();
  fireEvent.change(layer, { target: { value: "0" } });
  fireEvent.keyDown(layer, { key: "Enter" });
  expect(field).toHaveAttribute("aria-invalid", "true");
  expect(layer).toHaveAttribute("aria-invalid", "true");
  expect(editSlabSlope).not.toHaveBeenCalled();
  fireEvent.change(field, { target: { value: "45°" } });
  fireEvent.change(layer, { target: { value: "1" } });
  fireEvent.keyDown(layer, { key: "Enter" });

  expect(editSlabSlope).toHaveBeenCalledOnce();
  const [{ operation }] = editSlabSlope.mock.calls[0];
  expect(operation).toMatchObject({ kind: "set", index: 0, slope: { slope: 1, layer: 1 } });
});

test("a click on the arrow of the selected slab opens the Pet Palette with Verschieben on; the target click moves the arrow", async () => {
  const backend = backendOf(musterhaus(SLOPED));
  const editSlabSlope = vi.spyOn(backend, "editSlabSlope");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, at(plan, IN_SLAB));

  fireEvent.click(plan, at(plan, ON_ARROW));

  expect(entries()).toEqual([
    { name: "Verschieben", active: true },
    { name: "Drehen", active: false },
    { name: "Löschen", active: false },
  ]);
  expect(statusbar).toHaveTextContent("Zielpunkt klicken, Escape bricht ab.");
  fireEvent.click(plan, at(plan, { x: 3, y: 1.5 }));

  expect(editSlabSlope).toHaveBeenCalledExactlyOnceWith({
    slabId: "slab-001",
    operation: { kind: "move", index: 0, offset: [0.5, -0.5] },
  });
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", "Rückgängig: Gefälle verschieben (Strg+Z)"),
  );
  // The slab stays selected.
  expect(viewportContent(plan)?.highlightedIds).toEqual(["slab-001"]);
});

test("Drehen at the arrow turns it about its start towards the next click", async () => {
  const backend = backendOf(musterhaus(SLOPED));
  const editSlabSlope = vi.spyOn(backend, "editSlabSlope");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, at(plan, IN_SLAB));
  fireEvent.click(plan, at(plan, ON_ARROW));

  fireEvent.click(within(palette()).getByRole("button", { name: "Drehen" }));
  expect(statusbar).toHaveTextContent("Neue Richtung des Gefälles klicken, Escape bricht ab.");
  fireEvent.click(plan, at(plan, { x: 2, y: 2.8 }));

  expect(editSlabSlope).toHaveBeenCalledExactlyOnceWith({
    slabId: "slab-001",
    operation: {
      kind: "turn",
      index: 0,
      direction: [expect.closeTo(0, 6), expect.closeTo(0.8, 6)],
    },
  });
});

test("Löschen at the arrow deletes it at once: the plan shows the slab without it", async () => {
  const backend = backendOf(musterhaus(SLOPED));
  const editSlabSlope = vi.spyOn(backend, "editSlabSlope");
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const plan = await openPlan(backend);
  expect(slabLines(plan)).toBe(3);
  fireEvent.click(plan, at(plan, IN_SLAB));
  fireEvent.click(plan, at(plan, ON_ARROW));

  fireEvent.click(within(palette()).getByRole("button", { name: "Löschen" }));

  expect(editSlabSlope).toHaveBeenCalledExactlyOnceWith({
    slabId: "slab-001",
    operation: { kind: "delete", index: 0 },
  });
  expect(deleteObjects).not.toHaveBeenCalled();
  await waitFor(() => expect(slabLines(plan)).toBe(1));
  expect(viewportContent(plan)?.objectIds).toContain("slab-001");
});

test("a click on the arrow of a slab not selected selects the slab", async () => {
  const backend = backendOf(musterhaus(SLOPED));
  const editSlabSlope = vi.spyOn(backend, "editSlabSlope");
  const plan = await openPlan(backend);

  fireEvent.click(plan, at(plan, ON_ARROW));

  expect(viewportContent(plan)?.highlightedIds).toEqual(["slab-001"]);
  expect(screen.queryByRole("toolbar", { name: "Pet Palette" })).toBeNull();
  expect(editSlabSlope).not.toHaveBeenCalled();
});
