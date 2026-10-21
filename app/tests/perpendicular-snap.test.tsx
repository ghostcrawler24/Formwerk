import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
} from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";

/*
 * Fang „Lot“ (#120): mit Ausgangspunkt fängt der Fußpunkt vom Ausgangspunkt auf die
 * Bezugslinie einer geraden Wand oder den Bogen einer gebogenen Wand, nur innerhalb der Wand,
 * verknüpft wie „Auf Bezugslinie“ (T). Ohne Ausgangspunkt oder mit Alt kein Lot.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/** The mock with Musterhaus and `walls` on its Erdgeschoss; no walls for the empty project. */
function wallsBackend(
  walls: Parameters<typeof mockStoreyScene>[1] = [],
): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  if (walls.length > 0) {
    project.scenes = [mockStoreyScene("storey-ground", walls)];
  }
  return new MockBackendClient({
    recentProjects: [
      {
        folder: FOLDER,
        name: "Musterhaus",
        lastOpened: "2026-10-18T09:30:00Z",
      },
    ],
    folders: { [FOLDER]: { project } },
  });
}

/** Opens Musterhaus; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", {
    name: "Grundriss Erdgeschoss",
  });
  await wallTool();
  return plan;
}

function wallTool(): Promise<HTMLElement> {
  return within(screen.getByRole("banner")).findByRole("button", {
    name: "Wand",
  });
}

/** The snap markers among the preview of `plan`. */
function markers(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter(
    (shape) => shape.kind === "snapMarker",
  );
}

/**
 * In the empty plan at 50 px per metre, (x, y) at (400 + 50x, 300 − 50y) px: draws wall-001
 * from (0, 0) to (4, 0) and turns on the wall tool again.
 */
async function planWithWall(backend: MockBackendClient): Promise<HTMLElement> {
  const plan = await openPlan(backend);
  fireEvent.click(await wallTool());
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.click(plan, { clientX: 600, clientY: 300 });
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]),
  );
  return plan;
}

test("from a first point beside a wall, with the pointer near the foot of the perpendicular, the wall ends exactly there, marked „Lot“, connected to the body (T)", async () => {
  const backend = wallsBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await planWithWall(backend);

  // From (1, 2) to 3 px right of and 4 px below the foot (1, 0) on wall-001.
  fireEvent.click(plan, { clientX: 450, clientY: 200 });
  fireEvent.pointerMove(plan, { clientX: 453, clientY: 304, pointerId: 1 });
  expect(markers(plan)).toEqual([
    {
      kind: "snapMarker",
      snap: "perpendicular",
      point: { x: 1, y: 0 },
      text: "Lot",
    },
  ]);
  expect(plan).toHaveTextContent("Lot");

  fireEvent.click(plan, { clientX: 453, clientY: 304 });
  expect(createWall).toHaveBeenLastCalledWith(
    expect.objectContaining({
      start: [1, 2],
      end: [1, 0],
      connections: { start: [], end: [], endOnBody: ["wall-001"] },
    }),
  );
});

test("with the foot of the perpendicular beyond the end of the wall, nothing snaps there", async () => {
  const plan = await planWithWall(wallsBackend());

  // From (5, 2) to 3 px right of and 4 px below (5, 0), on the line of wall-001 beyond its end (4, 0).
  fireEvent.click(plan, { clientX: 650, clientY: 200 });
  fireEvent.pointerMove(plan, { clientX: 653, clientY: 304, pointerId: 1 });
  expect(markers(plan)).toEqual([]);
});

test("onto an arc wall, the foot of the perpendicular lies on the arc on the line from its centre to the first point", async () => {
  // A half circle bulging to +y from (0, 0) to (4, 0), radius 2 around (2, 0).
  const backend = wallsBackend([
    {
      entityId: "wall-001",
      start: { x: 0, y: 0 },
      end: { x: 4, y: 0 },
      measures: { arcAngle: 180 },
    },
  ]);
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  // The plan shows all: the footprint from (−0.12, 0) to (4.12, 2.12) fills it around (2, 1.06).
  const scale = viewportContent(plan)?.pixelsPerMetre ?? 0;
  const at = (x: number, y: number) => ({
    clientX: 400 + scale * (x - 2),
    clientY: 300 - scale * (y - 1.06),
  });
  // From (4, 2): the line to the centre (2, 0) meets the arc at (2 + √2, √2).
  const foot = { x: 2 + Math.SQRT2, y: Math.SQRT2 };
  fireEvent.click(await wallTool());
  fireEvent.click(plan, at(4, 2));
  // 3 px right of and 4 px above the foot, i.e. beside the arc and along it.
  const near = {
    clientX: at(foot.x, foot.y).clientX + 3,
    clientY: at(foot.x, foot.y).clientY - 4,
  };
  fireEvent.pointerMove(plan, { ...near, pointerId: 1 });
  expect(markers(plan)).toEqual([
    {
      kind: "snapMarker",
      snap: "perpendicular",
      point: { x: expect.closeTo(foot.x, 9), y: expect.closeTo(foot.y, 9) },
      text: "Lot",
    },
  ]);

  fireEvent.click(plan, near);
  // The first wall waits for the presets of the wall tool.
  await waitFor(() =>
    expect(createWall).toHaveBeenLastCalledWith(
      expect.objectContaining({
        start: [4, 2],
        end: [expect.closeTo(foot.x, 9), expect.closeTo(foot.y, 9)],
        connections: { start: [], end: [], endOnBody: ["wall-001"] },
      }),
    ),
  );
});

test("without a first point, or with Alt held, nothing snaps onto the foot of the perpendicular", async () => {
  const backend = wallsBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await planWithWall(backend);

  // Without a first point, 3 px right of and 4 px below (1, 0): only the reference line.
  fireEvent.pointerMove(plan, { clientX: 453, clientY: 304, pointerId: 1 });
  expect(markers(plan)).toEqual([
    {
      kind: "snapMarker",
      snap: "referenceLine",
      point: { x: 1.06, y: 0 },
      text: "Auf Bezugslinie",
    },
  ]);

  // From (1, 2) with Alt: no snap at all, the wall ends at the pointer.
  fireEvent.click(plan, { clientX: 450, clientY: 200 });
  fireEvent.pointerMove(plan, {
    clientX: 453,
    clientY: 304,
    pointerId: 1,
    altKey: true,
  });
  expect(markers(plan)).toEqual([]);
  fireEvent.click(plan, { clientX: 453, clientY: 304, altKey: true });
  expect(createWall).toHaveBeenLastCalledWith(
    expect.objectContaining({
      start: [1, 2],
      end: [1.06, -0.08],
      connections: { start: [], end: [] },
    }),
  );
});
