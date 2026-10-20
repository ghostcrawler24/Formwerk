import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import {
  MockBackendClient,
  mockProject,
  mockSceneWall,
  mockStoreyScene,
  mockWallMesh,
} from "../src/backend/MockBackendClient";
import { Viewport, viewportContent } from "../src/viewport";

// An arc wall: a half circle bulging to +y from (0, 0) to (4, 0), radius 2 around (2, 0),
// 1 m thick around its axis, so between the radii 1.5 and 2.5. At 50 px per metre with the
// origin at (400, 300) px, the point (x, y) lies at (400 + 50·x, 300 − 50·y) px.
const START = { x: 0, y: 0 };
const END = { x: 4, y: 0 };
const ARC = { thickness: 1, arcAngle: 180 } as const;

const opened: { viewport: Viewport; host: HTMLElement }[] = [];

afterEach(() => {
  for (const { viewport, host } of opened.splice(0)) {
    viewport.dispose();
    host.remove();
  }
  vi.restoreAllMocks();
});

function openViewport(onPick = vi.fn()): { viewport: Viewport; host: HTMLElement } {
  const host = document.createElement("div");
  Object.defineProperty(host, "clientWidth", { value: 800 });
  Object.defineProperty(host, "clientHeight", { value: 600 });
  document.body.append(host);
  const viewport = new Viewport(host, { onPick, renderer: "none" });
  opened.push({ viewport, host });
  viewport.setScene({
    meshes: [mockWallMesh("wall-001", START, END, ARC)],
    walls: [mockSceneWall("wall-001", START, END, ARC)],
  });
  return { viewport, host };
}

function referenceLineAt(x: number, y: number) {
  return {
    kind: "referenceLine",
    entityId: "wall-001",
    point: { x: expect.closeTo(x, 6), y: expect.closeTo(y, 6) },
  };
}

test("the reference line of an arc wall is a hotspot along the arc, and its body is the ring around it", () => {
  const onPick = vi.fn();
  const { host } = openViewport(onPick);
  const hotspotsAt = (clientX: number, clientY: number) => {
    fireEvent.click(host, { clientX, clientY });
    return onPick.mock.lastCall?.[2];
  };
  const body = { kind: "body", entityId: "wall-001" };

  // The apex (2, 2) and 2 px beside it: the point on the arc, then the body.
  expect(hotspotsAt(500, 200)).toEqual([referenceLineAt(2, 2), body]);
  expect(hotspotsAt(500, 202)).toEqual([referenceLineAt(2, 2), body]);
  // At 45°, 2 m from the centre: (2 + √2, √2).
  const diagonal = Math.SQRT2;
  expect(hotspotsAt(500 + 50 * diagonal, 300 - 50 * diagonal)).toEqual([
    referenceLineAt(2 + diagonal, diagonal),
    body,
  ]);
  // On the chord between the ends, inside the bend: nothing, the wall bends away.
  expect(hotspotsAt(500, 290)).toEqual([]);
  expect(onPick.mock.lastCall?.[0]).toBeNull();
  // (2, 2.3): on the body, 15 px beside the arc, not on the line.
  expect(hotspotsAt(500, 185)).toEqual([body]);
  // 2 px outside the outer face (radius 2.5): the body, by its long edge.
  expect(hotspotsAt(500, 173)).toEqual([body]);
  expect(hotspotsAt(500, 170)).toEqual([]);
});

test("the reference line of a highlighted arc wall follows the arc between its end points", () => {
  const { viewport, host } = openViewport();

  viewport.setHighlighted(new Set(["wall-001"]));

  const [line] = viewportContent(host)?.referenceLines ?? [];
  expect(line.entityId).toBe("wall-001");
  expect(line.ends).toEqual([START, END]);
  const points = line.points ?? [];
  expect(points.length).toBeGreaterThan(20);
  expect(points[0]).toEqual(START);
  expect(points.at(-1)).toEqual(END);
  for (const { x, y } of points) {
    expect(Math.hypot(x - 2, y)).toBeCloseTo(2, 9);
    expect(y).toBeGreaterThanOrEqual(-1e-9);
  }
});

const FOLDER = "C:\\Projekte\\Musterhaus";

function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [{ entityId: "wall-001", start: START, end: END }]),
  ];
  return project;
}

beforeEach(() => {
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

test("the arc angle is set in the settings dialog and the wall in the plan bends", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  const change = vi.spyOn(backend, "changeObjectParameters");
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  // The plan shows all: wall-001 in its middle.
  const onWall = { clientX: 400, clientY: 300 };
  fireEvent.click(plan, onWall);
  fireEvent.click(plan, onWall);
  fireEvent.dblClick(plan, onWall);
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  const arc = await within(dialog).findByRole("textbox", { name: "Bogenwinkel (°)" });
  expect(arc).toHaveValue("0.0");

  fireEvent.change(arc, { target: { value: "90" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(["wall-001"], [{ key: "arcAngle", value: 90 }]);
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.scenes[0].walls[0].arcAngle).toBe(90);
  // The highlighted wall's reference line now runs on the arc.
  const [line] = viewportContent(plan)?.referenceLines ?? [];
  expect(line?.points?.length).toBeGreaterThan(20);
});
