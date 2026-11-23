import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { chooseMethod, expectMethod, findToolButton } from "./shellButtons";

// Der Zauberstab der Decke (#317): Methode *Zauberstab* in der Infobox mit der Wahl der Kante,
// oder Z gedrückt halten und klicken über jeder Methode; ein Klick in einen von Wänden
// umschlossenen Bereich legt über den Mock eine Decke an („Decke aus Wänden“), ein Klick in
// einen offenen Bereich zeigt die Meldung des Kerns.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** The plan is centred on the room. */
const CENTRE: Metres = { x: 2.5, y: 2 };

/**
 * Musterhaus with a room of 5 × 4 m between the axes of four walls, 0.24 m thick, and a fifth
 * wall beside it that encloses nothing.
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 5, y: 0 } },
      { entityId: "wall-002", start: { x: 5, y: 0 }, end: { x: 5, y: 4 } },
      { entityId: "wall-003", start: { x: 5, y: 4 }, end: { x: 0, y: 4 } },
      { entityId: "wall-004", start: { x: 0, y: 4 }, end: { x: 0, y: 0 } },
    ]),
  ];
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

/** Opens Musterhaus and its floor plan, with the tool *Decke* on. */
async function openSlabTool(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(await findToolButton("Decke"));
  return plan;
}

function undoCommand(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" });
}

/** The slab „Decke aus Wänden“ makes along `edge` at `point`, with the presets of the slab. */
function sentWand(point: [number, number], edge: string) {
  return {
    baseStorey: "storey-ground",
    point,
    edge,
    slabId: null,
    parameters: expect.arrayContaining([{ key: "thickness", value: 0.25 }]),
  };
}

test("the method „Zauberstab“ makes a slab along the inner faces of the room clicked into, its edge chosen in the infobox", async () => {
  const backend = backendOf(musterhaus());
  const createSlabFromWalls = vi.spyOn(backend, "createSlabFromWalls");
  const createSlab = vi.spyOn(backend, "createSlab");
  const plan = await openSlabTool(backend);

  await chooseMethod("Zauberstab");
  await expectMethod("Zauberstab");
  const edge = await within(screen.getByRole("banner")).findByRole("combobox", { name: "Kante" });
  expect(within(edge).getAllByRole("option").map((option) => option.textContent)).toEqual([
    "Innenkanten",
    "Außenkanten",
    "Achsen",
  ]);
  expect(edge).toHaveValue("inside");
  click(plan, { x: 2, y: 2 });

  await waitFor(() => expect(createSlabFromWalls).toHaveBeenCalledOnce());
  expect(createSlabFromWalls).toHaveBeenCalledWith(sentWand([2, 2], "inside"));
  expect(createSlab).not.toHaveBeenCalled();
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toContain("slab-001"));
  await waitFor(() =>
    expect(undoCommand()).toHaveAttribute("title", "Rückgängig: Decke aus Wänden (Strg+Z)"),
  );

  // Along the axes with the edge chosen.
  fireEvent.change(edge, { target: { value: "axis" } });
  await waitFor(() => expect(edge).toHaveValue("axis"));
  click(plan, { x: 2, y: 2 });
  await waitFor(() => expect(createSlabFromWalls).toHaveBeenCalledTimes(2));
  expect(createSlabFromWalls).toHaveBeenLastCalledWith(sentWand([2, 2], "axis"));
});

test("with Z held down a click of any method is the magic wand; let go, the click sets a point again", async () => {
  const backend = backendOf(musterhaus());
  const createSlabFromWalls = vi.spyOn(backend, "createSlabFromWalls");
  const createSlab = vi.spyOn(backend, "createSlab");
  const plan = await openSlabTool(backend);
  await expectMethod("Polygon");

  fireEvent.keyDown(document.body, { key: "z" });
  click(plan, { x: 2, y: 2 });
  fireEvent.keyUp(document.body, { key: "z" });

  await waitFor(() => expect(createSlabFromWalls).toHaveBeenCalledOnce());
  expect(createSlabFromWalls).toHaveBeenCalledWith(sentWand([2, 2], "inside"));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toContain("slab-001"));
  // Without Z the polygon goes on as before.
  click(plan, { x: 6, y: 0 });
  click(plan, { x: 8, y: 0 });
  click(plan, { x: 8, y: 2 });
  fireEvent.keyDown(document.body, { key: "Enter" });
  await waitFor(() => expect(createSlab).toHaveBeenCalledOnce());
  expect(createSlabFromWalls).toHaveBeenCalledOnce();
});

test("a click in no enclosed area shows the message of the kernel and makes nothing", async () => {
  const backend = backendOf(musterhaus());
  const createSlabFromWalls = vi.spyOn(backend, "createSlabFromWalls");
  const plan = await openSlabTool(backend);
  await chooseMethod("Zauberstab");

  click(plan, { x: 7, y: 2 });

  await waitFor(() => expect(createSlabFromWalls).toHaveBeenCalledOnce());
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "invalid change: the walls of storey-ground enclose no area round the point (7, 2)",
  );
  expect(viewportContent(plan)?.objectIds).not.toContain("slab-001");
});
