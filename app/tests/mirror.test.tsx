import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findToolButton, toolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of wall-001 and wall-002, (2, 0). */
const PLAN_CENTRE = { x: 2, y: 0 };

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (2, 0)
 * and wall-002 from (2, 0) to (4, 0), connected at (2, 0), 0.24 m thick. The plan shows
 * them at 160 px per metre: the point (x, y) lies at (400 + 160·(x − 2), 300 − 160·y) px.
 */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 2, y: 0 } },
    { entityId: "wall-002", start: { x: 2, y: 0 }, end: { x: 4, y: 0 } },
  ]);
  const [first, second] = scene.walls;
  scene.walls = [
    { ...first, connections: { start: [], end: [{ wallId: "wall-002", end: "start" }] } },
    { ...second, connections: { start: [{ wallId: "wall-001", end: "end" }], end: [] } },
  ];
  project.scenes = [scene];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** On the body of wall-002, 5 px beside its reference line. */
const ON_WALL_002 = { x: 3, y: -0.03125 };
/** (4, 0), the end of wall-002. */
const END_OF_WALL_002 = { x: 4, y: 0 };
/** (4, 1), away from every wall: straight above the end of wall-002. */
const ABOVE_END = { x: 4, y: 1 };
/** (2.5, 1.5), away from every wall. */
const FREE = { x: 2.5, y: 1.5 };

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

function pressCtrlM(): void {
  fireEvent.keyDown(document.body, { key: "m", ctrlKey: true });
}

function palette(): HTMLElement | null {
  return screen.queryByRole("toolbar", { name: "Pet Palette" });
}

/** „Spiegeln“ of `entityIds` at the axis through `from` and `to`, as the UI sends it. */
function mirroring(entityIds: string[], from: [number, number], to: [number, number]) {
  return { entityIds, transformation: { kind: "mirror", axis: [from, to] }, copies: 0 };
}

test("Strg+M mirrors the selection at an axis of two clicks with snap, the preview shows the outlines mirrored, and the mirroring is the Undo Step „Spiegeln“", async () => {
  const backend = musterhausBackend();
  const transformObjects = vi.spyOn(backend, "transformObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));

  pressCtrlM();
  expect(statusbar).toHaveTextContent("Ersten Punkt der Spiegelachse klicken, Escape bricht ab.");
  fireEvent.click(plan, clientPoint(plan, END_OF_WALL_002, PLAN_CENTRE));
  expect(statusbar).toHaveTextContent("Zweiten Punkt der Spiegelachse klicken, Escape bricht ab.");
  fireEvent.pointerMove(plan, { ...clientPoint(plan, ABOVE_END, PLAN_CENTRE), pointerId: 1 });
  const preview = viewportContent(plan)?.preview ?? [];
  expect(preview).toContainEqual({
    kind: "outlines",
    entityIds: ["wall-002"],
    offset: { x: 0, y: 0 },
    mirror: { start: { x: 4, y: 0 }, end: { x: 4, y: 1 } },
  });
  expect(preview).toContainEqual({ kind: "line", start: { x: 4, y: 0 }, end: { x: 4, y: 1 } });
  fireEvent.click(plan, clientPoint(plan, ABOVE_END, PLAN_CENTRE));

  expect(transformObjects).toHaveBeenCalledExactlyOnceWith(mirroring(["wall-002"], [4, 0], [4, 1]));
  expect(viewportContent(plan)?.preview).toEqual([]);
  await waitFor(() =>
    expect(within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" })).toHaveAttribute(
      "title",
      "Rückgängig: Spiegeln (Strg+Z)",
    ),
  );
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  // The mock mirrored wall-002 at x = 4, start and end swapped: from (4, 0) to (6, 0).
  const state = await backend.projectState();
  const wall = state.status === "ok" ? state.data.scenes[0].walls[1] : undefined;
  expect(wall?.axis).toEqual([
    [4, 0],
    [6, 0],
  ]);
  // Its start lay at (2, 0) on wall-001, which stays: that connection dissolved, in both.
  expect(wall?.connections).toEqual({ start: [], end: [] });
  expect(state.status === "ok" ? state.data.scenes[0].walls[0].connections : undefined).toEqual({
    start: [],
    end: [],
  });
});

test("the Pet Palette on the body offers „Spiegeln“ with Strg+M; choosing it makes the click on the body the first point of the axis", async () => {
  const backend = musterhausBackend();
  const transformObjects = vi.spyOn(backend, "transformObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  // The click on the body snaps to the middle of wall-002, (3, 0).
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  const open = palette();
  if (open === null) {
    throw new Error("no Pet Palette is open");
  }
  const entry = within(open).getByRole("button", { name: "Spiegeln" });
  expect(entry).toHaveAttribute("title", "Spiegeln (Strg+M)");

  fireEvent.click(entry);
  expect(entry).toHaveAttribute("aria-pressed", "true");
  expect(statusbar).toHaveTextContent("Zweiten Punkt der Spiegelachse klicken, Escape bricht ab.");
  // (3, 1), straight above.
  fireEvent.click(plan, clientPoint(plan, { x: 3, y: 1 }, PLAN_CENTRE));

  expect(transformObjects).toHaveBeenCalledExactlyOnceWith(mirroring(["wall-002"], [3, 0], [3, 1]));
  expect(palette()).toBeNull();
});

test("Strg+M with the Pet Palette open switches to „Spiegeln“ from the same click", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  expect(statusbar).toHaveTextContent("Zielpunkt klicken");

  pressCtrlM();

  expect(statusbar).toHaveTextContent("Zweiten Punkt der Spiegelachse klicken, Escape bricht ab.");
  expect(within(palette()!).getByRole("button", { name: "Spiegeln" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});

test("the angle typed in the tracker sets the direction of the axis, and Enter mirrors at it", async () => {
  const backend = musterhausBackend();
  const transformObjects = vi.spyOn(backend, "transformObjects");
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  pressCtrlM();
  fireEvent.click(plan, clientPoint(plan, END_OF_WALL_002, PLAN_CENTRE));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, FREE, PLAN_CENTRE), pointerId: 1 });

  fireEvent.keyDown(document.body, { key: "2" });
  fireEvent.change(screen.getByRole("textbox", { name: "Länge" }), { target: { value: "2" } });
  const angle = screen.getByRole("textbox", { name: "Winkel" });
  fireEvent.change(angle, { target: { value: "90" } });
  expect(viewportContent(plan)?.preview).toContainEqual(
    expect.objectContaining({ kind: "outlines", mirror: { start: { x: 4, y: 0 }, end: { x: 4, y: 2 } } }),
  );
  fireEvent.keyDown(angle, { key: "Enter" });

  expect(transformObjects).toHaveBeenCalledExactlyOnceWith(mirroring(["wall-002"], [4, 0], [4, 2]));
});

test("a second point on the first mirrors nothing; Escape, Rückgängig and „Wand“ cancel a begun mirroring, and Strg+M without a selection does nothing", async () => {
  const backend = musterhausBackend();
  const transformObjects = vi.spyOn(backend, "transformObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  pressCtrlM();
  expect(statusbar).not.toHaveTextContent("Spiegelachse klicken");

  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  pressCtrlM();
  fireEvent.click(plan, clientPoint(plan, END_OF_WALL_002, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, END_OF_WALL_002, PLAN_CENTRE));
  expect(statusbar).toHaveTextContent("Zweiten Punkt der Spiegelachse klicken");

  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(statusbar).not.toHaveTextContent("Spiegelachse klicken");
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);

  pressCtrlM();
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(statusbar).not.toHaveTextContent("Spiegelachse klicken"));

  pressCtrlM();
  fireEvent.click(toolButton("Wand"));
  expect(statusbar).not.toHaveTextContent("Spiegelachse klicken");
  expect(transformObjects).not.toHaveBeenCalled();
});
