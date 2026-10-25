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
 * and wall-002 from (2, 0) to (4, 0), 0.24 m thick. The plan shows them at 160 px per metre:
 * the point (x, y) lies at (400 + 160·(x − 2), 300 − 160·y) px.
 */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 2, y: 0 } },
      { entityId: "wall-002", start: { x: 2, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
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
/** (3, 0), the middle of wall-002. */
const MIDDLE_OF_WALL_002 = { x: 3, y: 0 };
/** (2.5, 1.5), away from every wall. */
const FREE = { x: 2.5, y: 1.5 };

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

function pressCtrlE(): void {
  fireEvent.keyDown(document.body, { key: "e", ctrlKey: true });
}

function palette(): HTMLElement | null {
  return screen.queryByRole("toolbar", { name: "Pet Palette" });
}

/** „Drehen“ of `entityIds` about `centre` by `angle`, as the UI sends it. */
function rotation(entityIds: string[], centre: [number, number], angle: number) {
  return { entityIds, transformation: { kind: "rotate", centre, angle }, copies: 0 };
}

test("Strg+E rotates the selection: centre, start direction and target direction are clicked with snap, the preview shows the outlines turned with the angle live, and the rotation is the Undo Step „Drehen“", async () => {
  const backend = musterhausBackend();
  const transformObjects = vi.spyOn(backend, "transformObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));

  pressCtrlE();
  expect(statusbar).toHaveTextContent("Drehzentrum klicken, Escape bricht ab.");
  fireEvent.click(plan, clientPoint(plan, END_OF_WALL_002, PLAN_CENTRE));
  expect(statusbar).toHaveTextContent("Startrichtung klicken, Escape bricht ab.");
  fireEvent.click(plan, clientPoint(plan, ABOVE_END, PLAN_CENTRE));
  expect(statusbar).toHaveTextContent("Zielrichtung klicken, Escape bricht ab.");
  fireEvent.pointerMove(plan, { ...clientPoint(plan, MIDDLE_OF_WALL_002, PLAN_CENTRE), pointerId: 1 });
  const preview = viewportContent(plan)?.preview ?? [];
  expect(preview).toContainEqual({
    kind: "outlines",
    entityIds: ["wall-002"],
    offset: { x: 0, y: 0 },
    rotation: { centre: { x: 4, y: 0 }, angle: 90 },
  });
  expect(preview).toContainEqual({ kind: "line", start: { x: 4, y: 0 }, end: { x: 4, y: 1 } });
  expect(preview).toContainEqual({ kind: "line", start: { x: 4, y: 0 }, end: { x: 3, y: 0 } });
  expect(preview).toContainEqual({ kind: "label", point: { x: 3, y: 0 }, text: "90.0°" });
  expect(statusbar).toHaveTextContent("90.0°");
  fireEvent.click(plan, clientPoint(plan, MIDDLE_OF_WALL_002, PLAN_CENTRE));

  expect(transformObjects).toHaveBeenCalledExactlyOnceWith(rotation(["wall-002"], [4, 0], 90));
  expect(viewportContent(plan)?.preview).toEqual([]);
  await waitFor(() =>
    expect(within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" })).toHaveAttribute(
      "title",
      "Rückgängig: Drehen (Strg+Z)",
    ),
  );
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  // The mock turned wall-002 about its end: it runs from (4, −2) to (4, 0) now.
  const state = await backend.projectState();
  const wall = state.status === "ok" ? state.data.scenes[0].walls[1] : undefined;
  expect(wall?.axis).toEqual([
    [4, -2],
    [4, 0],
  ]);
});

test("the Pet Palette on the body offers „Drehen“ with Strg+E; choosing it makes the click on the body the centre", async () => {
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
  const entry = within(open).getByRole("button", { name: "Drehen" });
  expect(entry).toHaveAttribute("title", "Drehen (Strg+E)");

  fireEvent.click(entry);
  expect(entry).toHaveAttribute("aria-pressed", "true");
  expect(statusbar).toHaveTextContent("Startrichtung klicken, Escape bricht ab.");
  // Start towards (3, 1), target towards (2, 0), the start of wall-002: a quarter turn.
  fireEvent.click(plan, clientPoint(plan, { x: 3, y: 1 }, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, { x: 2, y: 0 }, PLAN_CENTRE));

  expect(transformObjects).toHaveBeenCalledExactlyOnceWith(rotation(["wall-002"], [3, 0], 90));
  expect(palette()).toBeNull();
});

test("Strg+E with the Pet Palette open switches to „Drehen“ from the same click", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  expect(statusbar).toHaveTextContent("Zielpunkt klicken");

  pressCtrlE();

  expect(statusbar).toHaveTextContent("Startrichtung klicken, Escape bricht ab.");
  expect(within(palette()!).getByRole("button", { name: "Drehen" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});

test("the angle typed in the tracker counts from the start direction, and Enter rotates by it exactly", async () => {
  const backend = musterhausBackend();
  const transformObjects = vi.spyOn(backend, "transformObjects");
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  pressCtrlE();
  fireEvent.click(plan, clientPoint(plan, END_OF_WALL_002, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, ABOVE_END, PLAN_CENTRE));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, FREE, PLAN_CENTRE), pointerId: 1 });

  fireEvent.keyDown(document.body, { key: "4" });
  const angle = screen.getByRole("textbox", { name: "Winkel" });
  expect(screen.queryByRole("textbox", { name: "Länge" })).toBeNull();
  fireEvent.change(angle, { target: { value: "45" } });
  expect(viewportContent(plan)?.preview).toContainEqual(
    expect.objectContaining({ kind: "outlines", rotation: { centre: { x: 4, y: 0 }, angle: 45 } }),
  );
  fireEvent.keyDown(angle, { key: "Enter" });

  expect(transformObjects).toHaveBeenCalledExactlyOnceWith(rotation(["wall-002"], [4, 0], 45));
});

test("with Shift the angle snaps onto the angle list from the start direction", async () => {
  const backend = musterhausBackend();
  const transformObjects = vi.spyOn(backend, "transformObjects");
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  pressCtrlE();
  fireEvent.click(plan, clientPoint(plan, END_OF_WALL_002, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, ABOVE_END, PLAN_CENTRE));

  // (2.5, 1.5) lies 135° from +x, 45° from the start direction straight up; (2.4, 1.3)
  // lies about 51° from it and snaps back onto 45°.
  fireEvent.click(plan, { ...clientPoint(plan, { x: 2.4, y: 1.3 }, PLAN_CENTRE), shiftKey: true });

  expect(transformObjects).toHaveBeenCalledExactlyOnceWith(rotation(["wall-002"], [4, 0], 45));
});

test("a target in the start direction rotates nothing; Escape, Rückgängig and „Wand“ cancel a begun rotation, and Strg+E without a selection does nothing", async () => {
  const backend = musterhausBackend();
  const transformObjects = vi.spyOn(backend, "transformObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  pressCtrlE();
  expect(statusbar).not.toHaveTextContent("Drehzentrum klicken");

  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  pressCtrlE();
  fireEvent.click(plan, clientPoint(plan, END_OF_WALL_002, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, ABOVE_END, PLAN_CENTRE));
  // (4, 2): the same direction as the start.
  fireEvent.click(plan, clientPoint(plan, { x: 4, y: 2 }, PLAN_CENTRE));
  expect(statusbar).not.toHaveTextContent("Zielrichtung klicken");

  pressCtrlE();
  fireEvent.click(plan, clientPoint(plan, END_OF_WALL_002, PLAN_CENTRE));
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(statusbar).not.toHaveTextContent("Startrichtung klicken");
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);

  pressCtrlE();
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(statusbar).not.toHaveTextContent("Drehzentrum klicken"));

  pressCtrlE();
  fireEvent.click(toolButton("Wand"));
  expect(statusbar).not.toHaveTextContent("Drehzentrum klicken");
  expect(transformObjects).not.toHaveBeenCalled();
});

test("switching to another tab cancels a begun rotation", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  pressCtrlE();
  fireEvent.click(plan, clientPoint(plan, END_OF_WALL_002, PLAN_CENTRE));

  // F3 to the 3D view and F2 back to the floor plan, whose tools start anew.
  fireEvent.keyDown(document.body, { key: "F3" });
  await screen.findByRole("img", { name: "3D" });
  fireEvent.keyDown(document.body, { key: "F2" });
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });

  expect(statusbar).not.toHaveTextContent("Startrichtung klicken");
});
