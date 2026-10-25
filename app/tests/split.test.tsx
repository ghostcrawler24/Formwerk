import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  type MockWall,
} from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { findToolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of its walls, (2, 0.25). */
const PLAN_CENTRE = { x: 2, y: 0.25 };

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (4, 0),
 * 0.24 m thick around its axis (the reference side `center`), and wall-002 from (4, 0) up to
 * (4, 0.62) with the reference side `right`, so that its body lies left of its axis,
 * connected to wall-001 at (4, 0). When the plan opens, it shows them from x = 0 to 4 and
 * y = −0.12 to 0.62 at 160 px per metre: the point (x, y) lies at
 * (400 + 160·(x − 2), 300 − 160·(y − 0.25)) px, so the axis of wall-001 lies at 340 px and
 * one pixel is 6.25 mm. Walls `more` follow on the Erdgeschoss.
 */
function musterhausBackend(...more: MockWall[]): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    {
      entityId: "wall-002",
      start: { x: 4, y: 0 },
      end: { x: 4, y: 0.62 },
      measures: { referenceOffset: 0.24 },
    },
    ...more,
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
const ON_BODY = { x: 1, y: 0.0375 };
/** (2.5, 0), exactly on the reference line of wall-001. */
const ON_LINE = { x: 2.5, y: 0 };
/** (2.5, −0.03125), 5 px beside the reference line, on the body. */
const BESIDE_LINE = { x: 2.5, y: -0.03125 };
/** (2.9, 0.5), beside the line of the axis. */
const TARGET = { x: 2.9, y: 0.5 };

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** Selects wall-001 and clicks on its reference line, which sets a new point there. */
function startOnLine(plan: HTMLElement): void {
  fireEvent.click(plan, clientPoint(plan, ON_BODY, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, ON_LINE, PLAN_CENTRE));
}

/** The axis of the wall whose plan the closed outline `shape` is: the middles of its ends. */
function axisOf(shape: PreviewShape): { x: number; y: number }[] {
  if (shape.kind !== "polygon") {
    throw new Error(`the preview is no outline: ${JSON.stringify(shape)}`);
  }
  const [startRight, endRight, endLeft, startLeft] = shape.points;
  const middle = (a: { x: number; y: number }, b: { x: number; y: number }) => ({
    x: expect.closeTo((a.x + b.x) / 2, 9),
    y: expect.closeTo((a.y + b.y) / 2, 9),
  });
  return [middle(startRight, startLeft), middle(endRight, endLeft)];
}

test("with the reference side centre, a click exactly on the reference line of a selected wall sets a new point; a click 5 px beside it starts a move", async () => {
  const plan = await openPlan(musterhausBackend());
  const statusbar = screen.getByRole("contentinfo");

  startOnLine(plan);
  expect(statusbar).toHaveTextContent("Neue Lage des Punkts klicken, Escape bricht ab.");

  fireEvent.keyDown(document.body, { key: "Escape" });
  fireEvent.click(plan, clientPoint(plan, BESIDE_LINE, PLAN_CENTRE));
  expect(statusbar).toHaveTextContent("Zielpunkt klicken, Escape bricht ab.");
});

test("the target click splits the wall through the backend at the new point to the millimetre, with both halves as preview between them; Rückgängig names the step", async () => {
  const backend = musterhausBackend();
  const splitWall = vi.spyOn(backend, "splitWall");
  const plan = await openPlan(backend);
  startOnLine(plan);

  fireEvent.pointerMove(plan, { ...clientPoint(plan, TARGET, PLAN_CENTRE), pointerId: 1 });
  // Both halves, bent at the pointer: from the start to it, and from it to the old end.
  expect((viewportContent(plan)?.preview ?? []).map(axisOf)).toEqual([
    [
      { x: 0, y: 0 },
      { x: 2.9, y: 0.5 },
    ],
    [
      { x: 2.9, y: 0.5 },
      { x: 4, y: 0 },
    ],
  ]);
  fireEvent.click(plan, clientPoint(plan, TARGET, PLAN_CENTRE));

  expect(splitWall).toHaveBeenCalledExactlyOnceWith({
    wallId: "wall-001",
    distance: 2.5,
    target: [2.9, 0.5],
    connections: [],
  });
  expect(viewportContent(plan)?.preview).toEqual([]);
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", "Rückgängig: Wand teilen (Strg+Z)"),
  );
  // The mock split wall-001 into two connected walls; the new one took over the connection
  // to wall-002.
  const state = await backend.projectState();
  const walls = (state.status === "ok" ? state.data.scenes[0].walls : []).map(
    ({ entityId, axis, connections }) => ({ entityId, axis, connections }),
  );
  expect(walls).toEqual([
    {
      entityId: "wall-001",
      axis: [
        [0, 0],
        [2.9, 0.5],
      ],
      connections: { start: [], end: [{ wallId: "wall-003", end: "start" }] },
    },
    {
      entityId: "wall-002",
      axis: [
        [4, 0],
        [4, 0.62],
      ],
      connections: { start: [{ wallId: "wall-003", end: "end" }], end: [] },
    },
    {
      entityId: "wall-003",
      axis: [
        [2.9, 0.5],
        [4, 0],
      ],
      connections: {
        start: [{ wallId: "wall-001", end: "end" }],
        end: [{ wallId: "wall-002", end: "start" }],
      },
    },
  ]);
  expect(state.status === "ok" && state.data.scenes[0].meshes.map((mesh) => mesh.entityId)).toEqual(
    ["wall-001", "wall-002", "wall-003"],
  );
});

test("Escape and a target on the line of the wall split nothing and keep the selection", async () => {
  const backend = musterhausBackend();
  const splitWall = vi.spyOn(backend, "splitWall");
  const plan = await openPlan(backend);

  startOnLine(plan);
  fireEvent.pointerMove(plan, { ...clientPoint(plan, TARGET, PLAN_CENTRE), pointerId: 1 });
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  expect(screen.getByRole("contentinfo")).not.toHaveTextContent("Neue Lage des Punkts klicken");

  // (3, 0) on the line: no new corner.
  fireEvent.click(plan, clientPoint(plan, ON_LINE, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, { x: 3, y: 0 }, PLAN_CENTRE));
  expect(viewportContent(plan)?.preview).toEqual([]);
  // The new point itself.
  fireEvent.click(plan, clientPoint(plan, ON_LINE, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, ON_LINE, PLAN_CENTRE));
  expect(splitWall).not.toHaveBeenCalled();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
});

test("a target within 3 px of the line of the wall, e.g. a click back on the new point of a sloped wall, splits nothing", async () => {
  // wall-003 from (1, 0.1) to (3, 0.4), sloped, 0.24 m thick, inside the plan of wall-001
  // and wall-002, so that the plan shows it at the same scale.
  const backend = musterhausBackend({
    entityId: "wall-003",
    start: { x: 1, y: 0.1 },
    end: { x: 3, y: 0.4 },
  });
  const splitWall = vi.spyOn(backend, "splitWall");
  const plan = await openPlan(backend);
  // (1 + 2/3, 0.2) on its reference line, a third of the way; to the millimetre (1.667, 0.2),
  // which lies 0.05 mm beside the line.
  const onSlopedLine = { x: 5 / 3, y: 0.2 };
  // (1 + 2/3, 0.15) on its body, 8 px beside its reference line: selects it.
  fireEvent.click(plan, clientPoint(plan, { x: 5 / 3, y: 0.15 }, PLAN_CENTRE));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-003"]);

  fireEvent.click(plan, clientPoint(plan, onSlopedLine, PLAN_CENTRE));
  expect(screen.getByRole("contentinfo")).toHaveTextContent("Neue Lage des Punkts klicken");
  fireEvent.click(plan, clientPoint(plan, onSlopedLine, PLAN_CENTRE));
  // 2 px beside the line of wall-001, beyond the new point.
  fireEvent.click(plan, clientPoint(plan, ON_BODY, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, ON_LINE, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, { x: 3, y: -0.0125 }, PLAN_CENTRE));

  expect(splitWall).not.toHaveBeenCalled();
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(screen.getByRole("contentinfo")).not.toHaveTextContent("Neue Lage des Punkts klicken");
});

test("with Shift, the new point snaps onto a direction of the angle list from where it lay on the wall", async () => {
  const backend = musterhausBackend();
  const splitWall = vi.spyOn(backend, "splitWall");
  const plan = await openPlan(backend);
  startOnLine(plan);

  // The new point at (2.5, 0); the pointer at (2.55, 0.5), 5.7° right of vertical: with Shift
  // on 90°, (2.5, 0.5). At right angles to wall-001 ties with 90° of the angle list: the list
  // wins.
  const pointer = clientPoint(plan, { x: 2.55, y: 0.5 }, PLAN_CENTRE);
  fireEvent.pointerMove(plan, { ...pointer, pointerId: 1, shiftKey: true });
  expect(viewportContent(plan)?.preview).toContainEqual({
    kind: "guideLine",
    point: { x: 2.5, y: 0.5 },
    direction: { x: 0, y: 1 },
    text: "90°",
  });
  fireEvent.click(plan, { ...pointer, shiftKey: true });

  expect(splitWall).toHaveBeenCalledExactlyOnceWith({
    wallId: "wall-001",
    distance: 2.5,
    target: [2.5, 0.5],
    connections: [],
  });
});
