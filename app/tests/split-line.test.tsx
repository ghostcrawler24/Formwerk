import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findToolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

// „Teilen“ (#154): the selection is split at a line from two clicks, from the Pet Palette on
// the reference line or from the command; a single click on the reference line of a selected
// wall splits it there.

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of its walls, (2, 0.25). */
const PLAN_CENTRE = { x: 2, y: 0.25 };

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (4, 0),
 * 0.24 m thick around its axis, and wall-002 from (4, 0) up to (4, 0.62) with its body left of
 * its axis, connected to wall-001 at (4, 0). The plan shows the point (x, y) at
 * (400 + 160·(x − 2), 300 − 160·(y − 0.25)) px.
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

/** (1, 0.0375) on the body of wall-001. */
const ON_BODY = { x: 1, y: 0.0375 };
/** (3.875, 0.3125) on the body of wall-002. */
const ON_WALL_002 = { x: 3.875, y: 0.3125 };
/** (2.5, 0), exactly on the reference line of wall-001. */
const ON_LINE = { x: 2.5, y: 0 };
/** (2.9, 0.5), beside every wall. */
const BESIDE = { x: 2.9, y: 0.5 };
/** (3, −0.5) and (4.4, 0.8): the line through them crosses wall-001 and wall-002. */
const FIRST = { x: 3, y: -0.5 };
const SECOND = { x: 4.4, y: 0.8 };

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** The action `label` of the topbar, once it is enabled, or greyed out with `enabled` false. */
async function actionWhen(label: string, enabled: boolean): Promise<HTMLElement> {
  const button = await within(screen.getByRole("banner")).findByRole("button", { name: label });
  await waitFor(() => (enabled ? expect(button).toBeEnabled() : expect(button).toBeDisabled()));
  return button;
}

/** The walls of the open project in the mock, as ID and axis. */
async function axes(backend: MockBackendClient): Promise<{ entityId: string; axis: unknown }[]> {
  const state = await backend.projectState();
  if (state.status === "error") {
    throw new Error(state.error.message);
  }
  return state.data.scenes[0].walls.map(({ entityId, axis }) => ({ entityId, axis }));
}

test("„Teilen“ from the Pet Palette on the reference line takes the click as the first point of the line, and the second click splits the wall there in one Undo Step", async () => {
  const backend = musterhausBackend();
  const splitObjects = vi.spyOn(backend, "splitObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, clientPoint(plan, ON_BODY, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, ON_LINE, PLAN_CENTRE));

  const palette = screen.getByRole("toolbar", { name: "Pet Palette" });
  fireEvent.click(within(palette).getByRole("button", { name: "Teilen" }));
  expect(statusbar).toHaveTextContent("Zweiten Punkt der Teilungslinie klicken, Escape bricht ab.");
  fireEvent.click(plan, clientPoint(plan, BESIDE, PLAN_CENTRE));

  expect(splitObjects).toHaveBeenCalledExactlyOnceWith(
    ["wall-001"],
    [
      [2.5, 0],
      [2.9, 0.5],
    ],
  );
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", "Rückgängig: Teilen (Strg+Z)"),
  );
  expect(await axes(backend)).toEqual([
    {
      entityId: "wall-001",
      axis: [
        [0, 0],
        [2.5, 0],
      ],
    },
    {
      entityId: "wall-002",
      axis: [
        [4, 0],
        [4, 0.62],
      ],
    },
    {
      entityId: "wall-003",
      axis: [
        [2.5, 0],
        [4, 0],
      ],
    },
  ]);
});

test("the command „Teilen“ splits every selected wall the line from two clicks crosses, with the line and the parts as preview", async () => {
  const backend = musterhausBackend();
  const splitObjects = vi.spyOn(backend, "splitObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  await actionWhen("Teilen", false);
  fireEvent.click(plan, clientPoint(plan, ON_BODY, PLAN_CENTRE));
  fireEvent.click(plan, { ...clientPoint(plan, ON_WALL_002, PLAN_CENTRE), shiftKey: true });

  fireEvent.click(await actionWhen("Teilen", true));
  expect(statusbar).toHaveTextContent(
    "Ersten Punkt der Teilungslinie klicken oder auf die Bezugslinie einer ausgewählten Wand, Escape bricht ab.",
  );
  fireEvent.click(plan, clientPoint(plan, FIRST, PLAN_CENTRE));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, SECOND, PLAN_CENTRE), pointerId: 1 });

  const preview = viewportContent(plan)?.preview ?? [];
  expect(preview).toContainEqual(
    expect.objectContaining({ kind: "guideLine", point: { x: 3, y: -0.5 }, text: "Teilen" }),
  );
  // Both walls, each in two parts.
  expect(preview.filter((shape) => shape.kind === "polygon")).toHaveLength(4);
  fireEvent.click(plan, clientPoint(plan, SECOND, PLAN_CENTRE));

  expect(splitObjects).toHaveBeenCalledExactlyOnceWith(
    ["wall-001", "wall-002"],
    [
      [3, -0.5],
      [4.4, 0.8],
    ],
  );
  expect(viewportContent(plan)?.preview).toEqual([]);
  await waitFor(async () => expect(await axes(backend)).toHaveLength(4));
});

test("from the first point of the line, length and angle to the pointer stand in the status bar, and the second point can be typed in the tracker: Enter splits there (US 131)", async () => {
  const backend = musterhausBackend();
  const splitObjects = vi.spyOn(backend, "splitObjects");
  const plan = await openPlan(backend);
  const live = within(screen.getByRole("contentinfo")).getByLabelText("Länge und Winkel");
  fireEvent.click(plan, clientPoint(plan, ON_BODY, PLAN_CENTRE));
  fireEvent.click(plan, { ...clientPoint(plan, ON_WALL_002, PLAN_CENTRE), shiftKey: true });
  fireEvent.click(await actionWhen("Teilen", true));
  fireEvent.click(plan, clientPoint(plan, FIRST, PLAN_CENTRE));

  fireEvent.pointerMove(plan, { ...clientPoint(plan, SECOND, PLAN_CENTRE), pointerId: 1 });
  // From (3, −0.5) to (4.4, 0.8).
  expect(live).toHaveTextContent("1.91 m · 42.9°");

  fireEvent.keyDown(plan, { key: "2" });
  const length = screen.getByRole("textbox", { name: "Länge" });
  expect(length).toHaveValue("2");
  expect(screen.getByRole("contentinfo")).toHaveTextContent(
    "Enter teilt, Tab wechselt das Feld, Escape schließt das Feld.",
  );
  fireEvent.keyDown(length, { key: "Tab" });
  const angle = screen.getByRole("textbox", { name: "Winkel" });
  fireEvent.change(angle, { target: { value: "90" } });
  expect(live).toHaveTextContent("2.00 m · 90.0°");
  fireEvent.keyDown(angle, { key: "Enter" });

  expect(splitObjects).toHaveBeenCalledExactlyOnceWith(
    ["wall-001", "wall-002"],
    [
      [3, -0.5],
      [3, 1.5],
    ],
  );
  expect(screen.queryByRole("textbox", { name: "Länge" })).toBeNull();
  await waitFor(async () => expect(await axes(backend)).toHaveLength(3));
});

test("after „Teilen“ the walls split and their new parts are selected (US 132)", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_BODY, PLAN_CENTRE));
  fireEvent.click(plan, { ...clientPoint(plan, ON_WALL_002, PLAN_CENTRE), shiftKey: true });
  fireEvent.click(await actionWhen("Teilen", true));

  fireEvent.click(plan, clientPoint(plan, FIRST, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, SECOND, PLAN_CENTRE));

  await waitFor(() =>
    expect([...(viewportContent(plan)?.highlightedIds ?? [])].sort()).toEqual([
      "wall-001",
      "wall-002",
      "wall-003",
      "wall-004",
    ]),
  );

  // A single click on the reference line at (1.5, 0): the wall and its new part.
  fireEvent.click(plan, clientPoint(plan, BESIDE, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, ON_BODY, PLAN_CENTRE));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  fireEvent.click(await actionWhen("Teilen", true));
  fireEvent.click(plan, clientPoint(plan, { x: 1.5, y: 0 }, PLAN_CENTRE));
  await waitFor(() =>
    expect([...(viewportContent(plan)?.highlightedIds ?? [])].sort()).toEqual([
      "wall-001",
      "wall-005",
    ]),
  );
});

test("with the command, a single click on the reference line of a selected wall splits it there, at the line across it", async () => {
  const backend = musterhausBackend();
  const splitObjects = vi.spyOn(backend, "splitObjects");
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_BODY, PLAN_CENTRE));
  fireEvent.click(await actionWhen("Teilen", true));

  fireEvent.click(plan, clientPoint(plan, ON_LINE, PLAN_CENTRE));

  expect(splitObjects).toHaveBeenCalledExactlyOnceWith(
    ["wall-001"],
    [
      [2.5, 0],
      [2.5, 1],
    ],
  );
  await waitFor(async () => expect(await axes(backend)).toHaveLength(3));
});

test("Escape cancels „Teilen“ and keeps the selection; a line that crosses no selected wall shows the kernel's message", async () => {
  const backend = musterhausBackend();
  const splitObjects = vi.spyOn(backend, "splitObjects");
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_BODY, PLAN_CENTRE));
  fireEvent.click(await actionWhen("Teilen", true));
  fireEvent.click(plan, clientPoint(plan, FIRST, PLAN_CENTRE));

  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  expect(screen.getByRole("contentinfo")).not.toHaveTextContent("Teilungslinie");
  expect(splitObjects).not.toHaveBeenCalled();

  // From (2.9, 0.5) to (1.5, 0.5): parallel to wall-001, above it.
  fireEvent.click(await actionWhen("Teilen", true));
  fireEvent.click(plan, clientPoint(plan, BESIDE, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, { x: 1.5, y: 0.5 }, PLAN_CENTRE));

  expect(splitObjects).toHaveBeenCalledOnce();
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "invalid change: the line through (2.9, 0.5) and (1.5, 0.5) crosses none of the walls wall-001 between the ends of its reference line",
  );
});

test("the mock splits an arc wall at both crossings of the line, each part with its share of the arc angle, like the kernel", async () => {
  const project = mockProject(FOLDER, "Musterhaus");
  // A half circle over (0, 0)–(4, 0) through (2, 2).
  project.scenes = [
    mockStoreyScene("storey-ground", [
      {
        entityId: "wall-001",
        start: { x: 0, y: 0 },
        end: { x: 4, y: 0 },
        measures: { arcAngle: 180 },
      },
    ]),
  ];
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
  await openPlan(backend);

  // y = 1 crosses the arc a sixth and five sixths along it.
  const result = await backend.splitObjects(
    ["wall-001"],
    [
      [-1, 1],
      [5, 1],
    ],
  );

  expect(result.status === "ok" && result.data.status).toBe("accepted");
  const walls = result.status === "ok" ? result.data.state.scenes[0].walls : [];
  expect(walls.map(({ entityId, arcAngle }) => ({ entityId, arcAngle }))).toEqual([
    { entityId: "wall-001", arcAngle: 30 },
    { entityId: "wall-002", arcAngle: 120 },
    { entityId: "wall-003", arcAngle: 30 },
  ]);
  expect(walls[1].axis[0][0]).toBeCloseTo(2 - Math.sqrt(3), 9);
  expect(walls[1].axis[1][0]).toBeCloseTo(2 + Math.sqrt(3), 9);
  expect(walls[1].axis[1]).toEqual(walls[2].axis[0]);
  expect(result.status === "ok" && result.data.entries.map((entry) => entry.operation)).toEqual([
    "updated",
    "created",
    "created",
  ]);
});
