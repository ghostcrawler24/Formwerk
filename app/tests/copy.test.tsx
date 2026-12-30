import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (2, 0)
 * and wall-002 from (2, 0) to (4, 0), 0.24 m thick. The plan shows them at 160 px per metre:
 * the point (x, y) lies at (400 + 160·(x − 2), 300 − 160·y) px, so one pixel is 6.25 mm.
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
const ON_WALL_002: Metres = { x: 3, y: -0.031 };
/**
 * (2.50625, 0.1) on the body of wall-002, away from its ends and 16 px from its reference
 * line, beyond the snap radius; to the millimetre (2.506, 0.1).
 */
const REFERENCE: Metres = { x: 2.506, y: 0.1 };
/** (3.03125, −0.51875), to the millimetre (3.031, −0.519), away from every wall. */
const TARGET: Metres = { x: 3.031, y: -0.519 };
/** From {@link REFERENCE} to {@link TARGET}, both to the millimetre. */
const OFFSET: [number, number] = [0.525, -0.619];
/** (4, 0), the end of wall-002. */
const END_OF_WALL_002: Metres = { x: 4, y: 0 };
/** (4, 1), away from every wall: straight above the end of wall-002. */
const ABOVE_END: Metres = { x: 4, y: 1 };
/** (3, 0), the middle of wall-002. */
const MIDDLE_OF_WALL_002: Metres = { x: 3, y: 0 };
/** (5, 0), away from every wall: right of the end of wall-002. */
const RIGHT_OF_END: Metres = { x: 5, y: 0 };

/** The middle of the view in {@link musterhausBackend}: the middle of the two walls. */
const CENTRE: Metres = { x: 2, y: 0 };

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

/** Strg pressed once and let go, with Alt as well for Strg+Alt. */
function tapCtrl({ alt = false }: { alt?: boolean } = {}): void {
  fireEvent.keyDown(document.body, { key: "Control", ctrlKey: true });
  if (alt) {
    fireEvent.keyDown(document.body, { key: "Alt", ctrlKey: true, altKey: true });
    fireEvent.keyUp(document.body, { key: "Alt", ctrlKey: true });
  }
  fireEvent.keyUp(document.body, { key: "Control" });
}

/** The title of „Rückgängig“ in the topbar. */
function undoTitle(): string | null {
  return within(screen.getByRole("banner"))
    .getByRole("button", { name: "Rückgängig" })
    .getAttribute("title");
}

/** The walls of the Erdgeschoss in the mock now, by ID with their axes. */
async function wallsOf(backend: MockBackendClient): Promise<Record<string, number[][]>> {
  const state = await backend.projectState();
  if (state.status !== "ok") {
    throw new Error("no open project");
  }
  return Object.fromEntries(
    state.data.scenes[0].walls.map((wall) => [wall.entityId, wall.axis.map((point) => [...point])]),
  );
}

test("Strg once while moving makes a copy instead: „+“ at the pointer, the target click copies the selection, the original stays, the copy is selected and the Undo Step is „Kopieren“", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const transformObjects = vi.spyOn(backend, "transformObjects");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_002));
  fireEvent.click(plan, at(plan, REFERENCE));
  fireEvent.pointerMove(plan, { ...at(plan, TARGET), pointerId: 1 });
  expect(viewportContent(plan)?.preview.map((shape) => shape.kind)).not.toContain("copySign");

  tapCtrl();
  fireEvent.pointerMove(plan, { ...at(plan, TARGET), pointerId: 1 });
  expect(viewportContent(plan)?.preview).toContainEqual({
    kind: "copySign",
    point: { x: 3.031, y: -0.519 },
    several: false,
  });
  fireEvent.click(plan, at(plan, TARGET));

  expect(moveObjects).not.toHaveBeenCalled();
  expect(transformObjects).toHaveBeenCalledExactlyOnceWith({
    entityIds: ["wall-002"],
    transformation: { kind: "move", offset: OFFSET },
    copies: 1,
  });
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Kopieren (Strg+Z)"));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-003"]);
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(await wallsOf(backend)).toEqual({
    "wall-001": [
      [0, 0],
      [2, 0],
    ],
    "wall-002": [
      [2, 0],
      [4, 0],
    ],
    "wall-003": [
      [2.525, -0.619],
      [4.525, -0.619],
    ],
  });
});

test("Strg a second time switches the copy off again, and Strg together with another key, e.g. Strg+V, switches nothing", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const transformObjects = vi.spyOn(backend, "transformObjects");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_002));
  fireEvent.click(plan, at(plan, REFERENCE));

  tapCtrl();
  tapCtrl();
  fireEvent.keyDown(document.body, { key: "Control", ctrlKey: true });
  fireEvent.keyDown(document.body, { key: "v", ctrlKey: true });
  fireEvent.keyUp(document.body, { key: "v", ctrlKey: true });
  fireEvent.keyUp(document.body, { key: "Control" });
  fireEvent.pointerMove(plan, { ...at(plan, TARGET), pointerId: 1 });
  expect(viewportContent(plan)?.preview.map((shape) => shape.kind)).not.toContain("copySign");
  fireEvent.click(plan, at(plan, TARGET));

  expect(transformObjects).not.toHaveBeenCalled();
  expect(moveObjects).toHaveBeenCalledExactlyOnceWith(["wall-002"], OFFSET);
});

test("Strg in an input field switches no copy, like every shortcut (US 134)", async () => {
  // A point the pointer rests on for 500 ms is kept by the track, whose track lines would then
  // catch the target. With the clock stopped that happens never, however slow the machine is.
  vi.spyOn(Date, "now").mockReturnValue(0);
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_002));
  // Off to the infobox: resting on the middle of the wall while it loads would keep that point,
  // and its track line would catch the target (#451).
  fireEvent.pointerLeave(plan, { pointerId: 1 });
  const thickness = await within(
    within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" }),
  ).findByRole("textbox", { name: "Dicke" });
  fireEvent.click(plan, at(plan, REFERENCE));

  thickness.focus();
  fireEvent.keyDown(thickness, { key: "Control", ctrlKey: true });
  fireEvent.keyUp(thickness, { key: "Control" });
  fireEvent.pointerMove(plan, { ...at(plan, TARGET), pointerId: 1 });

  expect(viewportContent(plan)?.preview.map((shape) => shape.kind)).not.toContain("copySign");
  fireEvent.click(plan, at(plan, TARGET));
  expect(moveObjects).toHaveBeenCalledExactlyOnceWith(["wall-002"], OFFSET);
});

test("Strg+Alt while rotating sets a copy of the selection per click until Escape, „++“ at the pointer, each copy its own Undo Step „Kopieren“ and selected", async () => {
  const backend = musterhausBackend();
  const transformObjects = vi.spyOn(backend, "transformObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, at(plan, ON_WALL_002));
  fireEvent.keyDown(document.body, { key: "e", ctrlKey: true });
  fireEvent.keyUp(document.body, { key: "Control" });
  // About the end of wall-002, from the direction up.
  fireEvent.click(plan, at(plan, END_OF_WALL_002));
  fireEvent.click(plan, at(plan, ABOVE_END));

  tapCtrl({ alt: true });
  fireEvent.pointerMove(plan, { ...at(plan, MIDDLE_OF_WALL_002), pointerId: 1 });
  expect(viewportContent(plan)?.preview).toContainEqual({
    kind: "copySign",
    point: { x: 3, y: 0 },
    several: true,
  });
  // A quarter turn to the left, then three quarters.
  fireEvent.click(plan, at(plan, MIDDLE_OF_WALL_002));
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Kopieren (Strg+Z)"));
  expect(statusbar).toHaveTextContent("Zielrichtung klicken");
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-003"]);
  fireEvent.click(plan, at(plan, RIGHT_OF_END));
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-004"]));

  const copy = (angle: number) => ({
    entityIds: ["wall-002"],
    transformation: { kind: "rotate", centre: [4, 0], angle },
    copies: 1,
  });
  expect(transformObjects.mock.calls).toEqual([[copy(90)], [copy(270)]]);
  const state = await backend.projectState();
  expect(state.status === "ok" ? state.data.undoSteps : []).toEqual(["Kopieren", "Kopieren"]);
  expect(statusbar).toHaveTextContent("Zielrichtung klicken");

  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(statusbar).not.toHaveTextContent("Zielrichtung klicken");
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-004"]);
  const walls = await wallsOf(backend);
  expect(walls["wall-002"]).toEqual([
    [2, 0],
    [4, 0],
  ]);
  expect(walls["wall-003"]).toEqual([
    [4, -2],
    [4, 0],
  ]);
  expect(walls["wall-004"]).toEqual([
    [4, 2],
    [4, 0],
  ]);
});

test("Strg while mirroring makes a mirrored copy, and the mode after it makes none until Strg again", async () => {
  const backend = musterhausBackend();
  const transformObjects = vi.spyOn(backend, "transformObjects");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_002));
  fireEvent.keyDown(document.body, { key: "m", ctrlKey: true });
  fireEvent.keyUp(document.body, { key: "Control" });
  // The axis from the end of wall-002 straight up.
  fireEvent.click(plan, at(plan, END_OF_WALL_002));

  tapCtrl();
  fireEvent.click(plan, at(plan, ABOVE_END));

  expect(transformObjects).toHaveBeenCalledExactlyOnceWith({
    entityIds: ["wall-002"],
    transformation: {
      kind: "mirror",
      axis: [
        [4, 0],
        [4, 1],
      ],
    },
    copies: 1,
  });
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Kopieren (Strg+Z)"));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-003"]);
  // The mirror image of (2, 0)–(4, 0) at x = 4, start and end swapped.
  expect((await wallsOf(backend))["wall-003"]).toEqual([
    [4, 0],
    [6, 0],
  ]);

  // The next mirroring of the copy, without Strg, mirrors it itself.
  fireEvent.keyDown(document.body, { key: "m", ctrlKey: true });
  fireEvent.keyUp(document.body, { key: "Control" });
  fireEvent.click(plan, at(plan, END_OF_WALL_002));
  fireEvent.click(plan, at(plan, ABOVE_END));
  expect(transformObjects).toHaveBeenLastCalledWith({
    entityIds: ["wall-003"],
    transformation: {
      kind: "mirror",
      axis: [
        [4, 0],
        [4, 1],
      ],
    },
    copies: 0,
  });
});
