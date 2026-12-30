import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { SceneOpening } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Der Fang von Fenster und Tür (#340): beim Setzen und beim Verschieben entlang der Wand
// fängt die Mitte auf die Wandmitte, auf gleiche Abstände und die Kante der Nachbarn und auf
// deren Flucht. Der Tracker zeigt dann den Abstand zum Nachbarn; ein getippter Abstand gilt
// dafür.

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The middle of the view: the middle of wall-001, which runs from (0, 0) to (6, 0). */
const CENTRE: Metres = { x: 3, y: 0 };

afterEach(() => {
  vi.restoreAllMocks();
});

/** An opening of wall-001 `width` wide with its centre `centre` metres along it. */
function opening(
  entityId: string,
  centre: number,
  { width = 1, bottom = 0.9, top = 2.15 } = {},
): SceneOpening {
  return {
    entityId,
    hostId: "wall-001",
    kind: "window",
    centerDistance: centre,
    width,
    bottom,
    top,
    ends: [
      [centre - width / 2, 0],
      [centre + width / 2, 0],
    ],
    exteriorSide: "left",
    locked: false,
    aiAccess: "free",
  };
}

/** The mock with Musterhaus: wall-001 (6 m) with the `openings`. */
function musterhausBackend(openings: SceneOpening[]): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
  ]);
  project.scenes = [{ ...scene, openings }];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-04T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** window-001 at 1 m and window-002 at 4 m, 1 m wide each: gaps of 0.5, 2 and 1.5 m. */
const TWO_WINDOWS = () => [opening("window-001", 1), opening("window-002", 4)];

/** Opens Musterhaus and its floor plan; with `windowTool` the tool *Fenster* is on. */
async function openPlan(backend: MockBackendClient, windowTool: boolean): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  const button = await findToolButton("Fenster");
  if (windowTool) {
    fireEvent.click(button);
  }
  return plan;
}

function moveTo(plan: HTMLElement, x: number): void {
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x, y: 0.05 }, CENTRE), pointerId: 1 });
}

function click(plan: HTMLElement, x: number, y = 0.05): void {
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x, y }, CENTRE), pointerId: 1 });
  fireEvent.click(plan, clientPoint(plan, { x, y }, CENTRE));
}

/** The text of the snap marker in the preview of `plan`; `null` without one. */
function markerText(plan: HTMLElement): string | null {
  const marker = (viewportContent(plan)?.preview ?? []).find((shape) => shape.kind === "snapMarker");
  return marker?.kind === "snapMarker" ? marker.text : null;
}

test("the centre of the window snaps to the middle of the wall; the click sets exactly there", async () => {
  const backend = musterhausBackend(TWO_WINDOWS());
  const createWindow = vi.spyOn(backend, "createWindow");
  const plan = await openPlan(backend, true);

  moveTo(plan, 3.04);
  await waitFor(() => expect(markerText(plan)).toBe("Wandmitte"));
  click(plan, 3.04);
  click(plan, 3.04, 0.6);

  await waitFor(() => expect(createWindow).toHaveBeenCalledOnce());
  expect(createWindow.mock.calls[0][0]).toMatchObject({ distance: 3, anchor: "center" });
});

test("beside the middle, out of reach, it does not snap", async () => {
  const backend = musterhausBackend(TWO_WINDOWS());
  const createWindow = vi.spyOn(backend, "createWindow");
  const plan = await openPlan(backend, true);

  moveTo(plan, 2.8);
  expect(markerText(plan)).toBeNull();
  click(plan, 2.8);
  click(plan, 2.8, 0.6);

  await waitFor(() => expect(createWindow).toHaveBeenCalledOnce());
  expect(createWindow.mock.calls[0][0]).toMatchObject({ distance: 2.8 });
});

test("it snaps to the same gap as between the neighbours and the tracker shows the gap to the neighbour; a typed distance is that gap", async () => {
  const backend = musterhausBackend(TWO_WINDOWS());
  const createWindow = vi.spyOn(backend, "createWindow");
  const plan = await openPlan(backend, true);

  // window-001 ends at 1.5 m; the gap of 0.5 m, as from the start of the wall to it, again.
  moveTo(plan, 2.54);
  await waitFor(() => expect(markerText(plan)).toBe("Gleicher Abstand 0.50 m"));

  fireEvent.keyDown(plan, { key: "0" });
  const length = await screen.findByRole("textbox", { name: "Länge" });
  expect(length).toHaveAttribute("placeholder", "0.50");
  fireEvent.change(length, { target: { value: "0,8" } });
  fireEvent.keyDown(length, { key: "Enter" });
  click(plan, 2.8, 0.6);

  await waitFor(() => expect(createWindow).toHaveBeenCalledOnce());
  // 1.5 m + 0.8 m gap + half of the width.
  expect(createWindow.mock.calls[0][0]).toMatchObject({ distance: 2.8 });
});

test("it snaps to the edge of the neighbour, the gap 0", async () => {
  const backend = musterhausBackend(TWO_WINDOWS());
  const createWindow = vi.spyOn(backend, "createWindow");
  const plan = await openPlan(backend, true);

  moveTo(plan, 2.04);
  await waitFor(() => expect(markerText(plan)).toBe("An Kante von window-001"));
  click(plan, 2.04);
  click(plan, 2.04, 0.6);

  await waitFor(() => expect(createWindow).toHaveBeenCalledOnce());
  expect(createWindow.mock.calls[0][0]).toMatchObject({ distance: 2 });
});

test("it snaps to the line of the edge of a neighbour at another height", async () => {
  // A transom light of 2 m, 3 m to 5 m, above the new window (which ends at 2.15 m).
  const backend = musterhausBackend([opening("window-003", 4, { width: 2, bottom: 2.2, top: 2.4 })]);
  const createWindow = vi.spyOn(backend, "createWindow");
  const plan = await openPlan(backend, true);

  moveTo(plan, 3.56);
  await waitFor(() => expect(markerText(plan)).toBe("Flucht mit window-003"));
  click(plan, 3.56);
  click(plan, 3.56, 0.6);

  await waitFor(() => expect(createWindow).toHaveBeenCalledOnce());
  expect(createWindow.mock.calls[0][0]).toMatchObject({ distance: 3.5 });
});

test("moving a window along its wall snaps to the edge of the neighbour", async () => {
  const backend = musterhausBackend(TWO_WINDOWS());
  const moveOpenings = vi.spyOn(backend, "moveOpenings");
  const plan = await openPlan(backend, false);

  click(plan, 4);
  click(plan, 4);
  expect(
    within(screen.getByRole("toolbar", { name: "Pet Palette" })).getAllByRole("button"),
    // „Als Typ speichern“ is the sixth (#345), „Detail fördern“ the seventh (#647).
  ).toHaveLength(7);
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 2.04, y: 0.4 }, CENTRE), pointerId: 1 });
  await waitFor(() => expect(markerText(plan)).toBe("An Kante von window-001"));
  click(plan, 2.04, 0.4);

  expect(moveOpenings).toHaveBeenCalledExactlyOnceWith([
    { entityId: "window-002", centerDistance: 2 },
  ]);
});
