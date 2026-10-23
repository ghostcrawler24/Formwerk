import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MOCK_EMPTY_PLAN, MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { findToolButton } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px. Its Storeys have no walls, so the
  // plan shows the project origin in its middle at 50 px per metre: the point (x, y) lies
  // at (400 + 50·x, 300 − 50·y) px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/** The preview of `plan` without the labels at the pointer (see `live-display.test.tsx`). */
function withoutLabels(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind !== "label");
}

/** The mock with the empty project Musterhaus: an Erdgeschoss and an Obergeschoss. */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys.push({ id: "storey-upper", name: "Obergeschoss", elevation: 2.8, height: 3 });
  project.scenes.push({
    storeyId: "storey-upper",
    meshes: [],
    walls: [],
    surfaces: [],
    ...MOCK_EMPTY_PLAN,
  });
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/**
 * Opens Musterhaus from the start screen and then the tab `tab`; returns its plan once its
 * tools listen to the keys and the status bar to them. That is a moment after the plan
 * shows, in the same step in which the tools offer the action „Wand“.
 */
async function openPlan(backend: MockBackendClient, tab = "Grundriss Erdgeschoss") {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  fireEvent.click(await screen.findByRole("tab", { name: tab }));
  const plan = screen.getByRole("img", { name: tab });
  await wallTool();
  return plan;
}

/**
 * The button of the wall tool in the toolbar. The toolbar shows a tool only once the plan
 * offers it, after the plan itself, so the button is waited for.
 */
function wallTool(): Promise<HTMLElement> {
  return findToolButton("Wand");
}

test("two clicks create a wall through the backend with the points rounded to millimetres, the Storey of the tab and the start values; it appears at once", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend, "Grundriss Obergeschoss");
  fireEvent.click(await wallTool());

  // At (1.2346, 0.5002) and (4.0008, 2.0004).
  fireEvent.click(plan, { clientX: 461.73, clientY: 274.99 });
  fireEvent.click(plan, { clientX: 600.04, clientY: 199.98 });

  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall).toHaveBeenCalledWith({
    baseStorey: "storey-upper",
    start: [1.235, 0.5],
    end: [4.001, 2],
    // The Werkzeug-Voreinstellungen, here their standard values.
    parameters: expect.arrayContaining([
      { key: "height", value: 2.8 },
      { key: "referenceSide", value: "center" },
      { key: "structure", value: "thickness" },
      { key: "thickness", value: 0.24 },
      { key: "layerRef", value: "layer-001" },
    ]),
    connections: { start: [], end: [] },
  });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
});

test("after the first click the plan previews the wall up to the pointer; Escape creates none and removes the preview", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  fireEvent.click(await wallTool());

  // At (1, 0), then the pointer to (3, 1).
  fireEvent.click(plan, { clientX: 450, clientY: 300 });
  fireEvent.pointerMove(plan, { clientX: 550, clientY: 250, pointerId: 1 });
  expect(withoutLabels(plan)).toEqual([
    { kind: "line", start: { x: 1, y: 0 }, end: { x: 3, y: 1 } },
  ]);

  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(withoutLabels(plan)).toEqual([]);

  // The tool stays on, and the next click is the first point of a new wall.
  fireEvent.click(plan, { clientX: 550, clientY: 250 });
  expect(createWall).not.toHaveBeenCalled();
  expect(await wallTool()).toHaveAttribute("aria-pressed", "true");
  expect(withoutLabels(plan)).toEqual([
    { kind: "line", start: { x: 3, y: 1 }, end: { x: 3, y: 1 } },
  ]);
});

test("W switches the wall tool on, but not in an input field; after a wall it stays on", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  expect(await wallTool()).toHaveAttribute("aria-pressed", "false");

  // In the message field of the dialog „Model Commit“, W is a letter.
  fireEvent.click(
    await within(screen.getByRole("banner")).findByRole("button", { name: "Model Commit" }),
  );
  const dialog = screen.getByRole("dialog", { name: "Model Commit" });
  fireEvent.keyDown(within(dialog).getByRole("textbox", { name: "Nachricht" }), { key: "w" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));
  expect(await wallTool()).toHaveAttribute("aria-pressed", "false");

  fireEvent.keyDown(document.body, { key: "w" });
  expect(await wallTool()).toHaveAttribute("aria-pressed", "true");

  // From (0, 0) to (4, 0), then on from (4, 0) to (4, 3).
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.click(plan, { clientX: 600, clientY: 300 });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  expect(await wallTool()).toHaveAttribute("aria-pressed", "true");

  fireEvent.click(plan, { clientX: 600, clientY: 300 });
  fireEvent.click(plan, { clientX: 600, clientY: 150 });
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );
  expect(createWall).toHaveBeenCalledTimes(2);
  expect(createWall).toHaveBeenLastCalledWith(
    expect.objectContaining({ start: [4, 0], end: [4, 3] }),
  );
});

test("a wall the kernel blocks shows the kernel's message as a toast and does not appear", async () => {
  const plan = await openPlan(musterhausBackend());
  fireEvent.click(await wallTool());

  // Twice the same point: a wall without length.
  fireEvent.click(plan, { clientX: 500, clientY: 250 });
  fireEvent.click(plan, { clientX: 500, clientY: 250 });

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Die Wand wurde nicht angelegt: wall wall-001 placement.axis must have a length greater than zero in plan.",
  );
  expect(viewportContent(plan)?.objectIds).toEqual([]);
});

test("the status bar shows the coordinates of the pointer in the length unit of the project and, while the wall tool is on, its start values", async () => {
  const plan = await openPlan(musterhausBackend());
  const statusbar = screen.getByRole("contentinfo");

  // At (1.2346, −0.5002).
  fireEvent.pointerMove(plan, { clientX: 461.73, clientY: 325.01, pointerId: 1 });
  expect(statusbar).toHaveTextContent("x 1.23 m · y -0.50 m");
  expect(statusbar).not.toHaveTextContent("0.24 m");

  fireEvent.click(await wallTool());
  await waitFor(() => expect(statusbar).toHaveTextContent("Dicke 0.24 m · Höhe 2.80 m"));

  fireEvent.click(await wallTool());
  expect(statusbar).not.toHaveTextContent("0.24 m");
});

test("a click within 10 px of a wall end snaps exactly onto it, the preview shows it, and „Wand anlegen“ connects the new wall there", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  fireEvent.click(await wallTool());
  // wall-001 from (0, 0) to (4, 0).
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.click(plan, { clientX: 600, clientY: 300 });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));

  // 6 px right of and 5 px above the end (4, 0) of wall-001, then on to (4, 3).
  fireEvent.click(plan, { clientX: 606, clientY: 295 });
  fireEvent.pointerMove(plan, { clientX: 600, clientY: 150, pointerId: 1 });
  // Straight up; without Shift no direction snaps, so there is no guide line.
  expect(withoutLabels(plan)).toEqual([
    { kind: "line", start: { x: 4, y: 0 }, end: { x: 4, y: 3 } },
  ]);
  fireEvent.click(plan, { clientX: 600, clientY: 150 });

  expect(createWall).toHaveBeenLastCalledWith(
    expect.objectContaining({
      baseStorey: "storey-ground",
      start: [4, 0],
      end: [4, 3],
      connections: { start: [{ wallId: "wall-001", end: "end" }], end: [] },
    }),
  );
  // The scene of the backend has the connection in both walls.
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.scenes[0].walls).toEqual([
    {
      entityId: "wall-001",
      aiAccess: "free",
      axis: [
        [0, 0],
        [4, 0],
      ],
      arcAngle: 0,
      thickness: 0.24,
      height: 2.8,
      referenceOffset: 0.12,
      connections: { start: [], end: [{ wallId: "wall-002", end: "start" }] },
    },
    {
      entityId: "wall-002",
      aiAccess: "free",
      axis: [
        [4, 0],
        [4, 3],
      ],
      arcAngle: 0,
      thickness: 0.24,
      height: 2.8,
      referenceOffset: 0.12,
      connections: { start: [{ wallId: "wall-001", end: "end" }], end: [] },
    },
  ]);
});

test("a click farther than 10 px from every wall end does not snap and connects nothing; the preview line snaps while the pointer is near an end", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  fireEvent.click(await wallTool());
  // wall-001 from (0, 0) to (4, 0).
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.click(plan, { clientX: 600, clientY: 300 });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));

  // 12 px right of the end (4, 0): at (4.24, 0).
  fireEvent.click(plan, { clientX: 612, clientY: 300 });
  // The pointer 8 px below the start (0, 0) of wall-001: the line ends exactly there, where
  // the drawing aid shows its snap marker.
  fireEvent.pointerMove(plan, { clientX: 400, clientY: 308, pointerId: 1 });
  expect(withoutLabels(plan)).toEqual([
    { kind: "line", start: { x: 4.24, y: 0 }, end: { x: 0, y: 0 } },
    { kind: "snapMarker", snap: "endpoint", point: { x: 0, y: 0 }, text: "Endpunkt" },
  ]);
  // To (4.24, 3).
  fireEvent.click(plan, { clientX: 612, clientY: 150 });

  expect(createWall).toHaveBeenLastCalledWith(
    expect.objectContaining({
      start: [4.24, 0],
      end: [4.24, 3],
      connections: { start: [], end: [] },
    }),
  );
});

test("a click within 10 px of the reference line of a wall, between its ends, snaps onto the line, and „Wand anlegen“ connects the new wall there as T", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  fireEvent.click(await wallTool());
  // wall-001 from (0, 0) to (4, 0).
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.click(plan, { clientX: 600, clientY: 300 });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));

  // From (0.5, 3) to 6 px below the reference line of wall-001 at (1, 0), far from its ends,
  // its middle and the foot of the perpendicular („Lot“) at (0.5, 0).
  fireEvent.click(plan, { clientX: 425, clientY: 150 });
  fireEvent.pointerMove(plan, { clientX: 450, clientY: 306, pointerId: 1 });
  expect(withoutLabels(plan)).toEqual([
    { kind: "line", start: { x: 0.5, y: 3 }, end: { x: 1, y: 0 } },
    { kind: "snapMarker", snap: "referenceLine", point: { x: 1, y: 0 }, text: "Auf Bezugslinie" },
  ]);
  fireEvent.click(plan, { clientX: 450, clientY: 306 });

  expect(createWall).toHaveBeenLastCalledWith(
    expect.objectContaining({
      baseStorey: "storey-ground",
      start: [0.5, 3],
      end: [1, 0],
      connections: { start: [], end: [], endOnBody: ["wall-001"] },
    }),
  );
  // The scene of the backend has the T joint in both walls.
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );
  const state = await backend.projectState();
  const walls = state.status === "ok" ? state.data.scenes[0].walls : [];
  expect(walls.map((wall) => wall.connections)).toEqual([
    { start: [], end: [], body: [{ wallId: "wall-002", end: "end" }] },
    { start: [], end: [], endOnBody: ["wall-001"] },
  ]);
});
