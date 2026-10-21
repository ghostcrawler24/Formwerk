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

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/** The mock with Musterhaus and `walls` on the Erdgeschoss. */
function wallsBackend(
  walls: Parameters<typeof mockStoreyScene>[1],
): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [mockStoreyScene("storey-ground", walls)];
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

/**
 * A half circle bulging to +y from (0, 0) to (4, 0), radius 2 around (2, 0). The plan shows
 * all: the footprint from (−0.12, 0) to (4.12, 2.12) fills it around (2, 1.06).
 */
const ARC_WALL = {
  entityId: "wall-001",
  start: { x: 0, y: 0 },
  end: { x: 4, y: 0 },
  measures: { arcAngle: 180 },
};

/** The same wall straight: the plan shows it around (2, 0). */
const STRAIGHT_WALL = {
  entityId: "wall-001",
  start: { x: 0, y: 0 },
  end: { x: 4, y: 0 },
};

/** Opens Musterhaus and switches the wall tool on; returns the plan of the Erdgeschoss. */
async function openWallTool(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", {
    name: "Grundriss Erdgeschoss",
  });
  fireEvent.click(
    await within(screen.getByRole("banner")).findByRole("button", {
      name: "Wand",
    }),
  );
  return plan;
}

/**
 * The pixel on `plan` of the point (x, y) of the project, `dx`, `dy` px beside it (y down),
 * with the view showing `centre` in its middle.
 */
function at(
  plan: HTMLElement,
  centre: { x: number; y: number },
  x: number,
  y: number,
  dx = 0,
  dy = 0,
) {
  const scale = viewportContent(plan)?.pixelsPerMetre ?? 0;
  return {
    clientX: 400 + scale * (x - centre.x) + dx,
    clientY: 300 - scale * (y - centre.y) + dy,
  };
}

/** The snap markers among the preview of `plan`. */
function markers(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter(
    (shape) => shape.kind === "snapMarker",
  );
}

const ARC_VIEW = { x: 2, y: 1.06 };

test("with the pointer near the centre of an arc wall, the point lies exactly on the centre, marked „Zentrum“, connected to nothing", async () => {
  const backend = wallsBackend([ARC_WALL]);
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);

  // 4 px right of and 3 px below the centre (2, 0).
  const near = at(plan, ARC_VIEW, 2, 0, 4, 3);
  fireEvent.pointerMove(plan, { ...near, pointerId: 1 });
  expect(markers(plan)).toEqual([
    {
      kind: "snapMarker",
      snap: "center",
      point: { x: 2, y: 0 },
      text: "Zentrum",
    },
  ]);
  expect(plan).toHaveTextContent("Zentrum");

  fireEvent.click(plan, near);
  fireEvent.click(plan, at(plan, ARC_VIEW, 3, 1));
  await waitFor(() =>
    expect(createWall).toHaveBeenLastCalledWith(
      expect.objectContaining({
        start: [2, 0],
        end: [3, 1],
        connections: { start: [], end: [] },
      }),
    ),
  );
});

/**
 * From (2, 3), 3 m above the centre of the arc of radius 2, the tangents touch the circle at
 * (2 ± 2·√5/3, 4/3), both on the arc.
 */
const TANGENT_POINT = { x: 2 + (2 * Math.sqrt(5)) / 3, y: 4 / 3 };

test("with a first point outside an arc wall and the pointer near where a tangent from it touches the arc, the end lies exactly there, marked „Tangente“, connected to nothing", async () => {
  const backend = wallsBackend([ARC_WALL]);
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);

  fireEvent.click(plan, at(plan, ARC_VIEW, 2, 3));
  // 5 px left of and 4 px above the right one of the two points of contact.
  const near = at(plan, ARC_VIEW, TANGENT_POINT.x, TANGENT_POINT.y, -5, -4);
  fireEvent.pointerMove(plan, { ...near, pointerId: 1 });
  expect(markers(plan)).toEqual([
    {
      kind: "snapMarker",
      snap: "tangent",
      point: {
        x: expect.closeTo(TANGENT_POINT.x, 9),
        y: expect.closeTo(TANGENT_POINT.y, 9),
      },
      text: "Tangente",
    },
  ]);
  expect(plan).toHaveTextContent("Tangente");

  fireEvent.click(plan, near);
  await waitFor(() => expect(createWall).toHaveBeenCalled());
  const [{ start, end, connections }] = createWall.mock.lastCall!;
  expect(start).toEqual([2, 3]);
  expect(end[0]).toBeCloseTo(3.490711985, 9);
  expect(end[1]).toBeCloseTo(1.333333333, 9);
  expect(connections).toEqual({ start: [], end: [] });
  // The new wall touches the circle: at right angles to the radius at its end.
  const radial = [end[0] - 2, end[1] - 0];
  const along = [end[0] - start[0], end[1] - start[1]];
  expect(radial[0] * along[0] + radial[1] * along[1]).toBeCloseTo(0, 8);
});

test("a point of contact outside the arc does not snap", async () => {
  const plan = await openWallTool(wallsBackend([ARC_WALL]));

  // From (2, −3) below the arc, the tangents touch the circle at (2 ± 2·√5/3, −4/3), on the
  // half circle the arc leaves out.
  fireEvent.click(plan, at(plan, ARC_VIEW, 2, -3));
  fireEvent.pointerMove(plan, {
    ...at(plan, ARC_VIEW, TANGENT_POINT.x, -TANGENT_POINT.y, -5, -4),
    pointerId: 1,
  });
  expect(markers(plan)).toEqual([]);
});

test("a straight wall gives neither centre nor tangent", async () => {
  const plan = await openWallTool(wallsBackend([STRAIGHT_WALL]));
  const view = { x: 2, y: 0 };

  // Where the arc of the same ends would have its centre, 4 px beside the middle (2, 0),
  // only the middle snaps.
  fireEvent.pointerMove(plan, { ...at(plan, view, 2, 0, 4, 3), pointerId: 1 });
  expect(
    markers(plan).map((marker) => marker.kind === "snapMarker" && marker.snap),
  ).toEqual(["midpoint"]);

  // From (2, 3), where the arc would be touched, nothing snaps.
  fireEvent.click(plan, at(plan, view, 2, 3));
  fireEvent.pointerMove(plan, {
    ...at(plan, view, TANGENT_POINT.x, TANGENT_POINT.y, -5, -4),
    pointerId: 1,
  });
  expect(markers(plan)).toEqual([]);
});

test("with Alt held, neither centre nor tangent snaps", async () => {
  const backend = wallsBackend([ARC_WALL]);
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);

  // Near the centre with Alt: no marker, the first point lies under the pointer.
  const nearCentre = at(plan, ARC_VIEW, 2, 0, 4, 3);
  fireEvent.pointerMove(plan, { ...nearCentre, pointerId: 1, altKey: true });
  expect(markers(plan)).toEqual([]);

  // From (2, 3), near the point of contact with Alt: no marker, the end lies under the pointer.
  fireEvent.click(plan, at(plan, ARC_VIEW, 2, 3));
  const nearTouch = at(
    plan,
    ARC_VIEW,
    TANGENT_POINT.x,
    TANGENT_POINT.y,
    -5,
    -4,
  );
  fireEvent.pointerMove(plan, { ...nearTouch, pointerId: 1, altKey: true });
  expect(markers(plan)).toEqual([]);
  fireEvent.click(plan, { ...nearTouch, altKey: true });
  await waitFor(() => expect(createWall).toHaveBeenCalled());
  const [{ end }] = createWall.mock.lastCall!;
  const scale = viewportContent(plan)?.pixelsPerMetre ?? 0;
  expect(end[0]).toBeCloseTo(TANGENT_POINT.x - 5 / scale, 3);
  expect(end[1]).toBeCloseTo(TANGENT_POINT.y + 4 / scale, 3);
  expect(
    Math.hypot(end[0] - TANGENT_POINT.x, end[1] - TANGENT_POINT.y),
  ).toBeGreaterThan(0.02);
});
