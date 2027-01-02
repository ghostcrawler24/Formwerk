import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, SceneSlab } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { chooseMethod, findToolButton } from "./shellButtons";

// Aussparung anlegen (#307, mit Bögen #308): Ist eine Decke ausgewählt, legt das Werkzeug *Decke* über ihr eine
// Aussparung an („Aussparung anlegen“) statt einer neuen Decke; ohne Auswahl eine neue Decke.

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

/** The middle of the slab, where the plan shows it. */
const CENTRE: Metres = { x: 3, y: 2 };

/** Musterhaus with the slab and no wall. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", []);
  scene.meshes.push(
    mockSlabMesh(SLAB.entityId, SLAB.outline.map(({ point }) => point), SLAB.top, SLAB.thickness),
  );
  scene.slabs = [SLAB];
  project.scenes = [scene];
  return project;
}

function backendOf(project: ProjectState): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-03T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

function click(plan: HTMLElement, point: Metres): void {
  fireEvent.click(plan, clientPoint(plan, point, CENTRE));
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** The lines of the plan of `entityId`. */
function linesOf(plan: HTMLElement, entityId: string) {
  return (viewportContent(plan)?.plan?.lines ?? []).filter((line) => line.entityId === entityId);
}

test("over a selected slab the tool „Decke“ makes a cut-out in it and no new slab", async () => {
  const backend = backendOf(musterhaus());
  const createSlab = vi.spyOn(backend, "createSlab");
  const createSlabCutout = vi.spyOn(backend, "createSlabCutout");
  const plan = await openPlan(backend);
  click(plan, { x: 4.5, y: 2.5 });
  expect(viewportContent(plan)?.highlightedIds).toEqual(["slab-001"]);
  expect(linesOf(plan, "slab-001")).toHaveLength(1);

  fireEvent.click(await findToolButton("Decke"));
  await chooseMethod("Rechteck");
  click(plan, { x: 2, y: 1.5 });
  click(plan, { x: 3, y: 2.5 });

  await waitFor(() => expect(createSlabCutout).toHaveBeenCalledOnce());
  expect(createSlabCutout).toHaveBeenCalledWith({
    slabId: "slab-001",
    ring: [
      { point: [2, 1.5], bulge: 0 },
      { point: [3, 1.5], bulge: 0 },
      { point: [3, 2.5], bulge: 0 },
      { point: [2, 2.5], bulge: 0 },
    ],
  });
  expect(createSlab).not.toHaveBeenCalled();
  // The plan shows the hole as a second line of the slab; the slab stays selected.
  await waitFor(() => expect(linesOf(plan, "slab-001")).toHaveLength(2));
  expect(viewportContent(plan)?.objectIds).toEqual(["slab-001"]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["slab-001"]);
});

test("over a selected slab the infobox shows the values of that slab, each once", async () => {
  const errors = vi.spyOn(console, "error");
  const plan = await openPlan(backendOf(musterhaus()));
  click(plan, { x: 4.5, y: 2.5 });
  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  await within(infobox).findByRole("textbox", { name: "Dicke" });

  fireEvent.click(await findToolButton("Decke"));
  await chooseMethod("Rechteck");

  // „Oberkante“ is a value only of a slab that is there, not of the Werkzeug-Voreinstellungen.
  expect(within(infobox).getByRole("textbox", { name: "Oberkante" })).toBeInTheDocument();
  expect(within(infobox).getAllByRole("textbox", { name: "Dicke" })).toHaveLength(1);
  expect(errors.mock.calls.filter(([text]) => String(text).includes("same key"))).toEqual([]);
});

test("without a selected slab the tool „Decke“ makes a new slab", async () => {
  const backend = backendOf(musterhaus());
  const createSlab = vi.spyOn(backend, "createSlab");
  const createSlabCutout = vi.spyOn(backend, "createSlabCutout");
  const plan = await openPlan(backend);

  fireEvent.click(await findToolButton("Decke"));
  await chooseMethod("Rechteck");
  click(plan, { x: 2, y: 1.5 });
  click(plan, { x: 3, y: 2.5 });

  await waitFor(() => expect(createSlab).toHaveBeenCalledOnce());
  expect(createSlabCutout).not.toHaveBeenCalled();
});

test("over a selected slab „Kreis“ makes a round cut-out in it (#308)", async () => {
  const backend = backendOf(musterhaus());
  const createSlabCutout = vi.spyOn(backend, "createSlabCutout");
  const plan = await openPlan(backend);
  click(plan, { x: 4.5, y: 2.5 });
  expect(viewportContent(plan)?.highlightedIds).toEqual(["slab-001"]);

  fireEvent.click(await findToolButton("Decke"));
  await chooseMethod("Kreis");
  click(plan, { x: 3, y: 2 });
  click(plan, { x: 3.5, y: 2 });

  await waitFor(() => expect(createSlabCutout).toHaveBeenCalledOnce());
  expect(createSlabCutout).toHaveBeenCalledWith({
    slabId: "slab-001",
    ring: [
      { point: [3.5, 2], bulge: 1 },
      { point: [2.5, 2], bulge: 1 },
    ],
  });
  // The plan shows the round hole as a second line of the slab, which stays selected.
  await waitFor(() => expect(linesOf(plan, "slab-001")).toHaveLength(2));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["slab-001"]);
});
