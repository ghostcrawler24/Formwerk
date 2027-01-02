import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, SceneSlab } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import {
  ModelViewport,
  modelViewportContent,
  viewportContent,
  type PreviewShape,
} from "../src/viewport";
import { showingMocks } from "./meshSupport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Decke auswählen und bearbeiten (#306): wie eine Wand lässt sich die Decke im Grundriss
// anklicken, mit Tab durchschalten und mit den Befehlen der Pet Palette bearbeiten; auf einem
// ausgeblendeten Layer erscheint sie nicht, auf einem gesperrten lässt sie sich nicht wählen.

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

/**
 * Musterhaus with wall-001 from (0, 0) to (4, 0), wall-002 from (1, 2) to (5, 2) across the
 * slab, and the slab. The plan shows them around the middle of all three, (2.5, 1.5).
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    { entityId: "wall-002", start: { x: 1, y: 2 }, end: { x: 5, y: 2 } },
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

const CENTRE: Metres = { x: 2.5, y: 1.5 };
/** In the slab, away from its walls and from its edges. */
const IN_SLAB: Metres = { x: 3, y: 2.6 };
/** In the slab and on the body of wall-002. */
const ON_SLAB_AND_WALL: Metres = { x: 3, y: 2.04 };
/** Beside the slab and every wall. */
const BESIDE: Metres = { x: 0.5, y: 2.6 };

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

function palette(): HTMLElement | null {
  return screen.queryByRole("toolbar", { name: "Pet Palette" });
}

function entryNames(): string[] {
  const open = palette();
  if (open === null) {
    throw new Error("no Pet Palette is open");
  }
  return within(open)
    .getAllByRole("button")
    .map((entry) => entry.getAttribute("aria-label") ?? "");
}

/** The components the preview shows highlighted by stepping through. */
function stepped(plan: HTMLElement): string[] {
  return (viewportContent(plan)?.preview ?? [])
    .filter(
      (shape): shape is Extract<PreviewShape, { kind: "outlines" }> => shape.kind === "outlines",
    )
    .filter((shape) => shape.offset.x === 0 && shape.offset.y === 0)
    .flatMap((shape) => [...shape.entityIds]);
}

test("a click in the area of a slab selects it and the plan shows it highlighted", async () => {
  const plan = await openPlan(backendOf(musterhaus()));
  expect(viewportContent(plan)?.objectIds).toContain("slab-001");

  fireEvent.click(plan, at(plan, IN_SLAB));

  expect(viewportContent(plan)?.highlightedIds).toEqual(["slab-001"]);
  // Beside every component a click selects nothing.
  fireEvent.click(plan, at(plan, BESIDE));
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
});

test("Tab steps through the wall and the slab under the pointer", async () => {
  const plan = await openPlan(backendOf(musterhaus()));
  fireEvent.pointerMove(plan, { ...at(plan, ON_SLAB_AND_WALL), pointerId: 1 });

  fireEvent.keyDown(document.body, { key: "Tab" });
  const first = stepped(plan);
  fireEvent.keyDown(document.body, { key: "Tab" });
  const second = stepped(plan);

  expect([...first, ...second].sort()).toEqual(["slab-001", "wall-002"]);
  fireEvent.click(plan, at(plan, ON_SLAB_AND_WALL));
  expect(viewportContent(plan)?.highlightedIds).toEqual([second[0]]);
});

test("the Pet Palette on the body of a selected slab offers the commands, Versetzen is greyed out", async () => {
  const plan = await openPlan(backendOf(musterhaus()));
  fireEvent.click(plan, at(plan, IN_SLAB));

  fireEvent.click(plan, at(plan, IN_SLAB));

  expect(entryNames()).toEqual([
    "Verschieben",
    "Drehen",
    "Spiegeln",
    "Erhöhen",
    "Versetzen",
    "Multiplizieren",
    "Polygon addieren",
    "Polygon abziehen",
    // #315, #314
    "Teilungslinie",
    "Gefälle",
  ]);
  const offset = within(palette()!).getByRole("button", { name: "Versetzen" });
  expect(offset).toHaveAttribute("aria-disabled", "true");
  expect(offset).toHaveAttribute("title", "Versetzen: Nur eine Wand lässt sich versetzen.");
});

test("Verschieben sends the slab to the backend and its outline moves along", async () => {
  const backend = backendOf(musterhaus());
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, IN_SLAB));
  fireEvent.click(plan, at(plan, IN_SLAB));

  fireEvent.click(plan, at(plan, { x: IN_SLAB.x + 1, y: IN_SLAB.y - 3 }));

  await waitFor(() => expect(moveObjects).toHaveBeenCalledOnce());
  expect(moveObjects).toHaveBeenCalledWith(["slab-001"], [1, -3]);
  // The slab now lies at (2, −2) to (6, 0): its old place is empty, its new one hit.
  await waitFor(() => {
    fireEvent.click(plan, at(plan, IN_SLAB));
    expect(viewportContent(plan)?.highlightedIds).toEqual([]);
  });
  fireEvent.click(plan, at(plan, { x: 4, y: -1 }));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["slab-001"]);
});

test("Löschen deletes the selected slab and Rückgängig brings it back", async () => {
  const backend = backendOf(musterhaus());
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, IN_SLAB));

  fireEvent.keyDown(document.body, { key: "Delete" });

  expect(deleteObjects).toHaveBeenCalledWith(["slab-001"]);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]));

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toContain("slab-001"));
});

/** *Attribute › Layer*, the switch `name` of the Layer „Wand“ switched, OK. */
async function switchOfWand(name: string): Promise<void> {
  const banner = screen.getByRole("banner");
  fireEvent.click(await within(banner).findByRole("button", { name: "Attribute" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Layer" }));
  const dialog = await screen.findByRole("dialog", { name: "Layer" });
  await within(dialog).findByRole("option", { name: /Wand/ });
  fireEvent.click(within(dialog).getByRole("checkbox", { name }));
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Layer" })).toBeNull());
}

test("a slab on a locked Layer stays in the plan but no click selects it, and locking takes it out of the selection", async () => {
  const plan = await openPlan(backendOf(musterhaus()));
  fireEvent.click(plan, at(plan, IN_SLAB));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["slab-001"]);

  await switchOfWand("Gesperrt");

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual([]));
  expect(viewportContent(plan)?.objectIds).toContain("slab-001");
  fireEvent.click(plan, at(plan, IN_SLAB));
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
});

test("a slab on a hidden Layer is not in the plan", async () => {
  const plan = await openPlan(backendOf(musterhaus()));
  expect(viewportContent(plan)?.objectIds).toContain("slab-001");

  await switchOfWand("Sichtbar");

  await waitFor(() => expect(viewportContent(plan)?.objectIds).not.toContain("slab-001"));
});

test("in 3D a click on the body of a slab picks it", () => {
  const onPick = vi.fn();
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = showingMocks(
    (geometryOf) => new ModelViewport(host, { onPick, renderer: "none", geometryOf }),
  );
  try {
    viewport.setScene({
      meshes: [
        mockSlabMesh(
          SLAB.entityId,
          SLAB.outline.map(({ point }) => point),
          SLAB.top,
          SLAB.thickness,
        ),
      ],
      surfaces: [],
    });

    viewport.showAll();

    expect(modelViewportContent(host)?.objectIds).toEqual(["slab-001"]);
    fireEvent.click(host, { button: 0, clientX: 400, clientY: 300 });
    expect(onPick).toHaveBeenLastCalledWith("slab-001", { shift: false });
  } finally {
    viewport.dispose();
    host.remove();
  }
});
