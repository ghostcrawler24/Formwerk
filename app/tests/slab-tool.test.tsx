import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { chooseMethod, expectMethod, findMethodGroup, findToolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

// Das Werkzeug *Decke* (#303): Polygon, Rechteck, gedrehtes Rechteck und Kreis (#304), als
// Symbol-Knöpfe der Infobox, legen über den Mock eine Decke an („Decke anlegen“), mit den
// Werkzeug-Voreinstellungen der Decke. Beim Polygon wählt die Palette *Segment* gerade oder
// Bogen für das nächste Stück (#304).

const FOLDER = "C:\\Projekte\\Musterhaus";

// The plan shows the project origin in its middle at 50 px per metre.

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-03T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
  });
}

/** Opens Musterhaus and its floor plan of the Erdgeschoss, with the tool *Decke* on. */
async function openSlabTool(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(await findToolButton("Decke"));
  return plan;
}

function click(plan: HTMLElement, x: number, y: number): void {
  fireEvent.click(plan, clientPoint(plan, { x, y }));
}

function undoCommand(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" });
}

function lines(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "line");
}

/** The slab through `points` as the tool sends it, with the presets of the slab. */
function sentSlab(points: [number, number][]) {
  return {
    baseStorey: "storey-ground",
    outline: points.map((point) => ({ point, bulge: 0 })),
    parameters: expect.arrayContaining([{ key: "thickness", value: 0.25 }]),
  };
}

test("the tool „Decke“ is a symbol in the toolbar with the key F, and its methods are symbol buttons without text", async () => {
  await openSlabTool(musterhausBackend());

  const tool = await findToolButton("Decke");
  expect(tool).toHaveTextContent("");
  expect(tool.querySelector("svg")).not.toBeNull();
  expect(tool).toHaveAttribute("title", "Decke (F)");
  expect(tool).toHaveAttribute("aria-pressed", "true");
  const group = await findMethodGroup();
  const methods = within(group).getAllByRole("button");
  expect(methods.map((button) => button.getAttribute("aria-label"))).toEqual([
    "Polygon",
    "Rechteck",
    "Gedrehtes Rechteck",
    "Kreis",
    "Zauberstab",
  ]);
  for (const method of methods) {
    expect(method).toHaveTextContent("");
    expect(method.querySelector("svg")).not.toBeNull();
  }
  await expectMethod("Polygon");

  // Back to „Auswahl“ with Escape, and on again with F.
  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(tool).toHaveAttribute("aria-pressed", "false"));
  fireEvent.keyDown(document.body, { key: "f" });
  await waitFor(() => expect(tool).toHaveAttribute("aria-pressed", "true"));
});

test("„Polygon“ sets point by point and closes on the first point: one slab „Decke anlegen“, one Undo Step", async () => {
  const backend = musterhausBackend();
  const createSlab = vi.spyOn(backend, "createSlab");
  const plan = await openSlabTool(backend);
  await findMethodGroup();

  click(plan, 0, 0);
  click(plan, 4, 0);
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 4, y: 3 }), pointerId: 1 });
  // The edge set and the next one up to the pointer.
  expect(lines(plan)).toEqual([
    { kind: "line", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    { kind: "line", start: { x: 4, y: 0 }, end: { x: 4, y: 3 } },
  ]);
  click(plan, 4, 3);
  click(plan, 0, 3);
  expect(createSlab).not.toHaveBeenCalled();
  click(plan, 0, 0);

  await waitFor(() => expect(createSlab).toHaveBeenCalledOnce());
  expect(createSlab).toHaveBeenCalledWith(
    sentSlab([
      [0, 0],
      [4, 0],
      [4, 3],
      [0, 3],
    ]),
  );
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["slab-001"]));
  await waitFor(() =>
    expect(undoCommand()).toHaveAttribute("title", "Rückgängig: Decke anlegen (Strg+Z)"),
  );

  fireEvent.click(undoCommand());
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));
});

test("a double click closes the polygon at its last point; Backspace takes back a point and Escape the whole outline", async () => {
  const backend = musterhausBackend();
  const createSlab = vi.spyOn(backend, "createSlab");
  const plan = await openSlabTool(backend);
  await findMethodGroup();

  click(plan, 0, 0);
  click(plan, 5, 0);
  click(plan, 9, 9);
  // The last point goes back.
  fireEvent.keyDown(document.body, { key: "Backspace" });
  click(plan, 5, 2);
  click(plan, 5, 2);
  fireEvent.dblClick(plan, clientPoint(plan, { x: 5, y: 2 }));

  await waitFor(() => expect(createSlab).toHaveBeenCalledOnce());
  expect(createSlab).toHaveBeenLastCalledWith(
    sentSlab([
      [0, 0],
      [5, 0],
      [5, 2],
    ]),
  );

  // Escape drops the points set; the tool stays on.
  click(plan, 0, 4);
  click(plan, 2, 4);
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(lines(plan)).toEqual([]);
  await expectMethod("Polygon");
  expect(createSlab).toHaveBeenCalledOnce();
});

test("„Rechteck“ makes a slab of two opposite corners", async () => {
  const backend = musterhausBackend();
  const createSlab = vi.spyOn(backend, "createSlab");
  const plan = await openSlabTool(backend);
  await chooseMethod("Rechteck");

  click(plan, 1, 1);
  click(plan, 4, 3);

  await waitFor(() => expect(createSlab).toHaveBeenCalledOnce());
  expect(createSlab).toHaveBeenCalledWith(
    sentSlab([
      [1, 1],
      [4, 1],
      [4, 3],
      [1, 3],
    ]),
  );
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["slab-001"]));
});

test("„Gedrehtes Rechteck“ makes a slab of a side and its depth", async () => {
  const backend = musterhausBackend();
  const createSlab = vi.spyOn(backend, "createSlab");
  const plan = await openSlabTool(backend);
  await chooseMethod("Gedrehtes Rechteck");

  click(plan, 0, 0);
  click(plan, 3, 3);
  click(plan, -1, 1);

  await waitFor(() => expect(createSlab).toHaveBeenCalledOnce());
  expect(createSlab).toHaveBeenCalledWith(
    sentSlab([
      [0, 0],
      [3, 3],
      [2, 4],
      [-1, 1],
    ]),
  );
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["slab-001"]));
});

/** The entry `name` of the palette „Segment“ at the pointer. */
async function segmentEntry(name: string): Promise<HTMLElement> {
  const palette = await screen.findByRole("toolbar", { name: "Segment" });
  return within(palette).getByRole("button", { name });
}

test("„Polygon“ goes from straight to an arc and back with the palette „Segment“: the arc goes as a bulge", async () => {
  const backend = musterhausBackend();
  const createSlab = vi.spyOn(backend, "createSlab");
  const plan = await openSlabTool(backend);
  await findMethodGroup();

  click(plan, 0, 0);
  expect(await segmentEntry("Gerade")).toHaveAttribute("aria-pressed", "true");
  click(plan, 4, 0);
  fireEvent.click(await segmentEntry("Bogen: drei Punkte"));
  // A half circle bulging out to the right: through (5.5, 1.5) to (4, 3).
  click(plan, 5.5, 1.5);
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 4, y: 3 }), pointerId: 1 });
  expect(lines(plan)).toContainEqual({
    kind: "line",
    start: { x: 4, y: 0 },
    end: { x: 4, y: 3 },
    arcAngle: -180,
  });
  click(plan, 4, 3);
  fireEvent.click(await segmentEntry("Gerade"));
  click(plan, 0, 3);
  click(plan, 0, 0);

  await waitFor(() => expect(createSlab).toHaveBeenCalledOnce());
  expect(createSlab).toHaveBeenCalledWith({
    baseStorey: "storey-ground",
    outline: [
      { point: [0, 0], bulge: 0 },
      { point: [4, 0], bulge: 1 },
      { point: [4, 3], bulge: 0 },
      { point: [0, 3], bulge: 0 },
    ],
    parameters: expect.arrayContaining([{ key: "thickness", value: 0.25 }]),
  });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["slab-001"]));
});

test("„Kreis“ makes a slab of its centre and radius: two points with bulge 1", async () => {
  const backend = musterhausBackend();
  const createSlab = vi.spyOn(backend, "createSlab");
  const plan = await openSlabTool(backend);
  await chooseMethod("Kreis");

  click(plan, 1, 1);
  click(plan, 3, 1);

  await waitFor(() => expect(createSlab).toHaveBeenCalledOnce());
  expect(createSlab).toHaveBeenCalledWith({
    baseStorey: "storey-ground",
    outline: [
      { point: [3, 1], bulge: 1 },
      { point: [-1, 1], bulge: 1 },
    ],
    parameters: expect.arrayContaining([{ key: "thickness", value: 0.25 }]),
  });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["slab-001"]));
});
