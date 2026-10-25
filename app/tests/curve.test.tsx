import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

/**
 * „Kante krümmen“ (#150), at Seam C: from the Pet Palette on the reference line of a selected
 * wall, the next click is the point the arc runs through.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (4, 0),
 * 0.24 m thick around its axis, and wall-002 from (4, 0) up to (4, 0.62), connected to it at
 * (4, 0). When the plan opens, the point (x, y) lies at (400 + 160·(x − 2), 300 − 160·(y −
 * 0.25)) px, so the axis of wall-001 lies at 340 px.
 */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    {
      entityId: "wall-002",
      start: { x: 4, y: 0 },
      end: { x: 4, y: 0.62 },
      measures: { referenceOffset: 0.24 },
    },
  ]);
  scene.walls[0].connections.end.push({ wallId: "wall-002", end: "start" });
  scene.walls[1].connections.start.push({ wallId: "wall-001", end: "end" });
  project.scenes = [scene];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** (1, 0.0375) on the body of wall-001, 6 px beside its axis. */
const ON_BODY: Metres = { x: 1, y: 0.0375 };
/** (2.5, 0), exactly on the reference line of wall-001. */
const ON_LINE: Metres = { x: 2.5, y: 0 };
/** (2, 2), above the middle of wall-001, away from every wall. */
const ABOVE_MIDDLE: Metres = { x: 2, y: 2 };
/** (−0.3, 0), on the line of the axis of wall-001 before its start, away from every wall. */
const BEFORE_START: Metres = { x: -0.3, y: 0 };

/** The middle of the view in {@link musterhausBackend}: the middle of the walls. */
const CENTRE: Metres = { x: 2, y: 0.25 };

/** Where `point` lies on the screen in the plan of {@link musterhausBackend}. */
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

/** The entry `name` of the open Pet Palette. */
function paletteEntry(name: string): HTMLElement {
  return within(screen.getByRole("toolbar", { name: "Pet Palette" })).getByRole("button", {
    name,
  });
}

/** Selects wall-001, clicks on its reference line at `point` and chooses „Kante krümmen“. */
function startCurving(plan: HTMLElement, point = ON_LINE): void {
  fireEvent.click(plan, at(plan, ON_BODY));
  fireEvent.click(plan, at(plan, point));
  fireEvent.click(paletteEntry("Kante krümmen"));
}

async function wallsOf(backend: MockBackendClient) {
  const state = await backend.projectState();
  return state.status === "ok" ? state.data.scenes[0].walls : [];
}

test("„Kante krümmen“ from the palette shows the arc through the pointer with radius and arc angle, and the click bends the wall through the backend; Rückgängig names the step", async () => {
  const backend = musterhausBackend();
  const curveWall = vi.spyOn(backend, "curveWall");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  startCurving(plan);
  expect(statusbar).toHaveTextContent(
    "Punkt klicken, durch den der Bogen gehen soll, Escape bricht ab.",
  );
  expect(paletteEntry("Kante krümmen")).toHaveAttribute("aria-pressed", "true");

  fireEvent.pointerMove(plan, { ...at(plan, ABOVE_MIDDLE), pointerId: 1 });
  // A half circle around (2, 0): both long faces 0.12 m inside and outside its radius 2 m.
  const [outline] = viewportContent(plan)?.preview ?? [];
  if (outline?.kind !== "polygon") {
    throw new Error(`the preview is no outline: ${JSON.stringify(outline)}`);
  }
  for (const { x, y } of outline.points) {
    const radius = Math.hypot(x - 2, y);
    expect(Math.min(Math.abs(radius - 1.88), Math.abs(radius - 2.12))).toBeLessThan(1e-9);
    expect(y).toBeGreaterThanOrEqual(-1e-9);
  }
  expect(statusbar).toHaveTextContent("2.00 m · 180.0°");

  fireEvent.click(plan, at(plan, ABOVE_MIDDLE));

  expect(curveWall).toHaveBeenCalledExactlyOnceWith({ wallId: "wall-001", through: [2, 2] });
  expect(viewportContent(plan)?.preview).toEqual([]);
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", "Rückgängig: Kante krümmen (Strg+Z)"),
  );
  // The mock bent wall-001; its ends and its corner with wall-002 stay.
  const [wall] = await wallsOf(backend);
  expect(wall.arcAngle).toBe(180);
  expect(wall.axis).toEqual([
    [0, 0],
    [4, 0],
  ]);
  expect(wall.connections.end).toEqual([{ wallId: "wall-002", end: "start" }]);
});

test("on an arc wall a click on the chord, here the snapped centre of its arc, makes it straight again", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  startCurving(plan);
  fireEvent.click(plan, at(plan, ABOVE_MIDDLE));
  await waitFor(async () => expect((await wallsOf(backend))[0].arcAngle).toBe(180));
  const curveWall = vi.spyOn(backend, "curveWall");

  // On the arc, at the top of the half circle.
  fireEvent.click(plan, at(plan, ABOVE_MIDDLE));
  fireEvent.click(paletteEntry("Kante krümmen"));
  fireEvent.pointerMove(plan, { ...at(plan, { x: 2, y: 0 }), pointerId: 1 });
  expect(screen.getByRole("contentinfo")).toHaveTextContent("gerade");
  fireEvent.click(plan, at(plan, { x: 2, y: 0 }));

  expect(curveWall).toHaveBeenCalledExactlyOnceWith({ wallId: "wall-001", through: [2, 0] });
  await waitFor(async () => expect((await wallsOf(backend))[0].arcAngle).toBe(0));
});

test("a click on the line of the axis beyond the wall changes nothing", async () => {
  const backend = musterhausBackend();
  const curveWall = vi.spyOn(backend, "curveWall");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  startCurving(plan);
  fireEvent.click(plan, at(plan, BEFORE_START));

  expect(statusbar).not.toHaveTextContent("Escape bricht ab.");
  expect(curveWall).not.toHaveBeenCalled();
});

test("typing opens the tracker from the click on the reference line, its point shows the arc, and Enter bends the wall through it (US 131)", async () => {
  const backend = musterhausBackend();
  const curveWall = vi.spyOn(backend, "curveWall");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  startCurving(plan);
  fireEvent.pointerMove(plan, { ...at(plan, ABOVE_MIDDLE), pointerId: 1 });

  // 1 m at 90° from (2.5, 0): the arc through (2.5, 1).
  fireEvent.keyDown(plan, { key: "1" });
  const length = screen.getByRole("textbox", { name: "Länge" });
  expect(length).toHaveValue("1");
  fireEvent.keyDown(length, { key: "Tab" });
  const angle = screen.getByRole("textbox", { name: "Winkel" });
  fireEvent.change(angle, { target: { value: "90" } });
  expect(statusbar).toHaveTextContent("Enter krümmt, Tab wechselt das Feld, Escape schließt das Feld.");
  // The circle through (0, 0), (2.5, 1) and (4, 0): centre (2, −1.375), radius 2.43 m.
  expect(statusbar).toHaveTextContent("2.43 m");
  fireEvent.keyDown(angle, { key: "Enter" });

  expect(curveWall).toHaveBeenCalledExactlyOnceWith({ wallId: "wall-001", through: [2.5, 1] });
  expect(screen.queryByRole("textbox", { name: "Länge" })).toBeNull();
  await waitFor(async () => expect((await wallsOf(backend))[0].arcAngle).not.toBe(0));
});

test("Escape cancels the bend and changes nothing", async () => {
  const backend = musterhausBackend();
  const curveWall = vi.spyOn(backend, "curveWall");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  startCurving(plan);
  fireEvent.keyDown(document.body, { key: "Escape" });

  expect(statusbar).not.toHaveTextContent("Escape bricht ab.");
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(curveWall).not.toHaveBeenCalled();
});
