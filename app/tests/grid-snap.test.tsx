import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, snapButton, toolButton } from "./shellButtons";

/*
 * Der Rasterfang (#125): mit dem Schalter „Rasterfang“ (Standard aus) fangen Punkte auf
 * Kreuzungen des Konstruktionsrasters, sonst auf Rasterlinien, nach allen Fängen an Bauteilen.
 * Mit Shift fängt der Schnitt der Richtung mit den Rasterlinien. Er verknüpft nichts.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (4, 0).
 * When the plan opens, it shows it in its middle at 160 px per metre: the point (x, y) lies
 * at (400 + 160·(x − 2), 300 − 160·y) px, so the snap radius of 10 px is 62.5 mm, and the
 * minor lines of the grid (0.1 m) lie 16 px apart.
 */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** (1.025, 0.975): 35 mm from the grid crossing (1, 1), far from the wall. */
const NEAR_CROSSING: Metres = { x: 1.025, y: 0.975 };

/** The middle of the view in {@link musterhausBackend}: the middle of the wall. */
const CENTRE: Metres = { x: 2, y: 0 };

/** Where `point` lies on the screen in the plan of {@link musterhausBackend}. */
function at(plan: HTMLElement, point: Metres) {
  return clientPoint(plan, point, CENTRE);
}

/** Queries within the topbar. */
function topbar() {
  return within(screen.getByRole("banner"));
}

/** Opens Musterhaus and returns the plan of the Erdgeschoss. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** Switches „Rasterfang“ on. */
function switchGridSnapOn(): void {
  const gridSnap = snapButton("Rasterfang");
  expect(gridSnap).toHaveAttribute("aria-pressed", "false");
  fireEvent.click(gridSnap);
  expect(gridSnap).toHaveAttribute("aria-pressed", "true");
}

/** The snap markers and guide lines among the preview of `plan`. */
function aids(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter(
    (shape) => shape.kind === "snapMarker" || shape.kind === "guideLine",
  );
}

test("with „Rasterfang“ on, a wall from beside a grid crossing starts exactly on it, with the marker „Rasterpunkt“", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  switchGridSnapOn();

  fireEvent.click(toolButton("Wand"));
  fireEvent.pointerMove(plan, { ...at(plan, NEAR_CROSSING), pointerId: 1 });
  expect(aids(plan)).toEqual([
    { kind: "snapMarker", snap: "gridPoint", point: { x: 1, y: 1 }, text: "Rasterpunkt" },
  ]);
  fireEvent.click(plan, at(plan, NEAR_CROSSING));
  fireEvent.pointerMove(plan, { ...at(plan, { x: 2.025, y: 1 }), pointerId: 1 });
  fireEvent.click(plan, at(plan, { x: 2.025, y: 1 }));

  await waitFor(() =>
    expect(createWall).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ start: [1, 1], end: [2, 1], connections: { start: [], end: [] } }),
    ),
  );
});

test("after resting 500 ms on a grid crossing, a click there sets the point exactly on it: the kept point snaps before its track lines, with the hint text of where it came from", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  switchGridSnapOn();
  fireEvent.click(toolButton("Wand"));
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });

  fireEvent.pointerMove(plan, { ...at(plan, NEAR_CROSSING), pointerId: 1 });
  act(() => {
    vi.advanceTimersByTime(500);
  });
  fireEvent.pointerMove(plan, { ...at(plan, NEAR_CROSSING), pointerId: 1 });
  expect(aids(plan)).toEqual([
    expect.objectContaining({ kind: "snapMarker", point: { x: 1, y: 1 }, text: "Rasterpunkt" }),
  ]);
  fireEvent.click(plan, at(plan, NEAR_CROSSING));
  fireEvent.pointerMove(plan, { ...at(plan, { x: 2.025, y: 1 }), pointerId: 1 });
  fireEvent.click(plan, at(plan, { x: 2.025, y: 1 }));
  vi.useRealTimers();

  await waitFor(() =>
    expect(createWall).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ start: [1, 1] }),
    ),
  );
});

test("„Rasterfang“ depends only on its own switch: with „Fang“ off it still snaps onto the grid, only Alt lifts it", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  switchGridSnapOn();
  fireEvent.click(snapButton("Fang"));
  expect(snapButton("Fang")).toHaveAttribute("aria-pressed", "false");

  fireEvent.click(toolButton("Wand"));
  fireEvent.pointerMove(plan, { ...at(plan, NEAR_CROSSING), pointerId: 1 });
  expect(aids(plan)).toEqual([
    { kind: "snapMarker", snap: "gridPoint", point: { x: 1, y: 1 }, text: "Rasterpunkt" },
  ]);

  fireEvent.pointerMove(plan, { ...NEAR_CROSSING, pointerId: 1, altKey: true });
  expect(aids(plan)).toEqual([]);
});

test("with „Rasterfang“ off, as by default, a wall from beside a grid crossing starts exactly under the pointer, without snap marker", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  expect(snapButton("Rasterfang")).toHaveAttribute(
    "aria-pressed",
    "false",
  );

  fireEvent.click(toolButton("Wand"));
  fireEvent.pointerMove(plan, { ...at(plan, NEAR_CROSSING), pointerId: 1 });
  expect(aids(plan)).toEqual([]);
  fireEvent.click(plan, at(plan, NEAR_CROSSING));
  fireEvent.pointerMove(plan, { ...at(plan, { x: 2.025, y: 1 }), pointerId: 1 });
  fireEvent.click(plan, at(plan, { x: 2.025, y: 1 }));

  await waitFor(() =>
    expect(createWall).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ start: [1.025, 0.975], end: [2.025, 1] }),
    ),
  );
});

test("a wall end and a grid crossing equally near: the wall end wins", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  switchGridSnapOn();
  // (4.05, 0): 50 mm from the end (4, 0) of wall-001 and from the grid crossing (4.1, 0).
  const between: Metres = { x: 4.05, y: 0 };

  fireEvent.click(toolButton("Wand"));
  fireEvent.pointerMove(plan, { ...at(plan, between), pointerId: 1 });
  expect(aids(plan)).toEqual([
    { kind: "snapMarker", snap: "endpoint", point: { x: 4, y: 0 }, text: "Endpunkt" },
  ]);
  fireEvent.click(plan, at(plan, between));
  fireEvent.pointerMove(plan, { ...at(plan, { x: 4.025, y: 1 }), pointerId: 1 });
  fireEvent.click(plan, at(plan, { x: 4.025, y: 1 }));

  await waitFor(() =>
    expect(createWall).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ start: [4, 0], end: [4, 1] }),
    ),
  );
});

test("with Shift along 0° across the grid lines, the point is where the direction crosses the nearest grid line, with the marker „Rasterlinie“", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  switchGridSnapOn();
  // With Alt the first point stays off the grid: (1.025, 0.475).
  const first = { ...at(plan, { x: 1.025, y: 0.475 }), altKey: true };
  // (1.5625, 0.5): Shift turns it onto 0° to (1.5625, 0.475), 37.5 mm before the grid line
  // x = 1.6; the grid crossing (1.6, 0.5) beside the direction does not snap.
  const along = { ...at(plan, { x: 1.5625, y: 0.5 }), shiftKey: true };

  fireEvent.click(toolButton("Wand"));
  fireEvent.pointerMove(plan, { ...first, pointerId: 1 });
  expect(aids(plan)).toEqual([]);
  fireEvent.click(plan, first);
  fireEvent.pointerMove(plan, { ...along, pointerId: 1 });
  expect(aids(plan)).toEqual([
    { kind: "snapMarker", snap: "gridLine", point: { x: 1.6, y: 0.475 }, text: "Rasterlinie" },
    { kind: "guideLine", point: { x: 1.6, y: 0.475 }, direction: { x: 1, y: 0 }, text: "0°" },
  ]);
  fireEvent.click(plan, along);

  await waitFor(() =>
    expect(createWall).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ start: [1.025, 0.475], end: [1.6, 0.475] }),
    ),
  );
});

test("a grid turned by 30° snaps onto its turned crossings", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  switchGridSnapOn();
  fireEvent.click(topbar().getByRole("button", { name: "Einstellungen" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Arbeitsumgebung" }));
  const dialog = await screen.findByRole("dialog", { name: "Arbeitsumgebung" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Drehwinkel (°)" }), {
    target: { value: "30" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  // (0.86875, 0.5): 2.7 mm from the turned crossing 1 m along 30°, (cos 30°, sin 30°).
  const nearTurned: Metres = { x: 0.86875, y: 0.5 };

  fireEvent.click(toolButton("Wand"));
  fireEvent.pointerMove(plan, { ...at(plan, nearTurned), pointerId: 1 });
  expect(aids(plan)).toEqual([
    {
      kind: "snapMarker",
      snap: "gridPoint",
      point: { x: 0.866025404, y: 0.5 },
      text: "Rasterpunkt",
    },
  ]);
  fireEvent.click(plan, at(plan, nearTurned));
  fireEvent.pointerMove(plan, { ...at(plan, { x: 2.025, y: 1 }), pointerId: 1 });
  fireEvent.click(plan, at(plan, { x: 2.025, y: 1 }));

  await waitFor(() =>
    expect(createWall).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ start: [0.866025404, 0.5] }),
    ),
  );
});
