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
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss the facade wall-001 from (0, 0) to
 * (4, 0), 0.24 m thick around its axis, and wall-002 from (4, 0) up to (4, 0.62) with the
 * reference side `right`, connected to wall-001 at (4, 0); wall-003 stops 0.3 m short of the
 * facade, from (1, 0.6) down to (1, 0.3), and wall-004 runs parallel to it, from (1.5, 0.45)
 * to (3, 0.45). Walls `more` follow, inside the same plan: from x = 0 to 4 and y = −0.12 to
 * 0.62 at 160 px per metre, the point (x, y) lies at (400 + 160·(x − 2), 300 − 160·(y − 0.25))
 * px.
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
    { entityId: "wall-003", start: { x: 1, y: 0.6 }, end: { x: 1, y: 0.3 } },
    { entityId: "wall-004", start: { x: 1.5, y: 0.45 }, end: { x: 3, y: 0.45 } },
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

/** The middle of the view in {@link musterhausBackend}: the middle of the walls. */
const CENTRE: Metres = { x: 2, y: 0.25 };

/** The client position of the plan point (x, y). */
function at(plan: HTMLElement, x: number, y: number): { clientX: number; clientY: number } {
  return clientPoint(plan, { x, y }, CENTRE);
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** Waits until the action `label` is enabled, or greyed out with `enabled` false. */
async function actionWhen(label: string, enabled: boolean): Promise<HTMLElement> {
  const button = await within(screen.getByRole("banner")).findByRole("button", { name: label });
  await waitFor(() => (enabled ? expect(button).toBeEnabled() : expect(button).toBeDisabled()));
  return button;
}

/**
 * The outline of a wall 0.24 m thick around its axis on x = `x`, from `fromY` down to `toY`,
 * as the preview shows it: the right face from the start to the end, then the left face back.
 */
function vertical(x: number, fromY: number, toY: number): PreviewShape {
  const point = (px: number, py: number) => ({
    x: expect.closeTo(px, 9),
    y: expect.closeTo(py, 9),
  });
  return {
    kind: "polygon",
    points: [
      point(x - 0.12, fromY),
      point(x - 0.12, toY),
      point(x + 0.12, toY),
      point(x + 0.12, fromY),
    ],
  };
}

async function sceneWalls(backend: MockBackendClient) {
  const state = await backend.projectState();
  return state.status === "ok" ? state.data.scenes[0].walls : [];
}

test("the action „Anpassen“ takes the next click on a wall as the target: the preview shows the selection up to it, and the click adjusts it as the Undo Step „Anpassen“, naming the parallel wall", async () => {
  const backend = musterhausBackend();
  const adjustWalls = vi.spyOn(backend, "adjustWalls");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  await actionWhen("Anpassen", false);
  fireEvent.click(plan, at(plan, 1.05, 0.5));
  fireEvent.click(plan, { ...at(plan, 2.2, 0.5), shiftKey: true });

  fireEvent.click(await actionWhen("Anpassen", true));

  expect(statusbar).toHaveTextContent("Ziel-Wand klicken, Escape bricht ab.");
  fireEvent.pointerMove(plan, { ...at(plan, 2, 0.05), pointerId: 1 });
  // wall-003 down to the facade; wall-004 is parallel to it and stays.
  expect(viewportContent(plan)?.preview).toEqual([vertical(1, 0.6, 0)]);
  expect(statusbar).toHaveTextContent(
    "Klicken verlängert oder kürzt die Auswahl bis an diese Wand.",
  );

  fireEvent.click(plan, at(plan, 2, 0.05));

  expect(adjustWalls).toHaveBeenCalledExactlyOnceWith({
    wallIds: ["wall-003", "wall-004"],
    targetWall: "wall-001",
  });
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Parallel zur Ziel-Wand und daher nicht angepasst: wall-004.",
  );
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", "Rückgängig: Anpassen (Strg+Z)"),
  );
  expect(statusbar).not.toHaveTextContent("Ziel-Wand klicken");
  // The selection stays, and the click on the target selected nothing.
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-003", "wall-004"]);
  const walls = await sceneWalls(backend);
  expect(walls.find((wall) => wall.entityId === "wall-003")).toMatchObject({
    axis: [
      [1, 0.6],
      [1, 0],
    ],
    connections: { start: [], end: [], endOnBody: ["wall-001"] },
  });
  expect(walls.find((wall) => wall.entityId === "wall-001")?.connections.body).toEqual([
    { wallId: "wall-003", end: "end" },
  ]);
  expect(walls.find((wall) => wall.entityId === "wall-004")?.axis).toEqual([
    [1.5, 0.45],
    [3, 0.45],
  ]);
});

test("at an end of a selected wall the Pet Palette offers „Anpassen“ after „Verschieben“, and choosing it makes the next click on a wall the target", async () => {
  const backend = musterhausBackend();
  const adjustWalls = vi.spyOn(backend, "adjustWalls");
  const moveCorner = vi.spyOn(backend, "moveCorner");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, at(plan, 1.05, 0.5));

  fireEvent.click(plan, at(plan, 1, 0.3));
  const palette = screen.getByRole("toolbar", { name: "Pet Palette" });
  expect(
    within(palette)
      .getAllByRole("button")
      .map((entry) => entry.getAttribute("aria-label")),
  ).toEqual(["Ecke verschieben", "Verschieben", "Anpassen", "Schnittpunkt"]);
  fireEvent.click(within(palette).getByRole("button", { name: "Anpassen" }));

  expect(statusbar).toHaveTextContent("Ziel-Wand klicken, Escape bricht ab.");
  fireEvent.click(plan, at(plan, 3, -0.05));

  expect(adjustWalls).toHaveBeenCalledExactlyOnceWith({
    wallIds: ["wall-003"],
    targetWall: "wall-001",
  });
  expect(moveCorner).not.toHaveBeenCalled();
  await waitFor(async () =>
    expect((await sceneWalls(backend)).find((wall) => wall.entityId === "wall-003")?.axis).toEqual(
      [
        [1, 0.6],
        [1, 0],
      ],
    ),
  );
});

test("an arc wall can be neither adjusted nor the target, and a click on the one selected wall itself changes nothing", async () => {
  // A point the pointer rests on for 500 ms is kept by the track, and the first Escape only
  // clears it. With the clock stopped that happens never, however slow the machine is.
  vi.spyOn(Date, "now").mockReturnValue(0);
  // wall-005 bulges up from (3.2, 0.3) to (3.6, 0.3); (3.4, 0.33) lies on its body.
  const backend = musterhausBackend({
    entityId: "wall-005",
    start: { x: 3.2, y: 0.3 },
    end: { x: 3.6, y: 0.3 },
    measures: { arcAngle: 30 },
  });
  const adjustWalls = vi.spyOn(backend, "adjustWalls");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  // Selected, the arc wall greys the action out with the reason in its title.
  fireEvent.click(plan, at(plan, 3.4, 0.33));
  const action = await actionWhen("Anpassen", false);
  expect(action).toHaveAttribute(
    "title",
    "Anpassen: Gebogene Wände lassen sich noch nicht anpassen.",
  );

  fireEvent.click(plan, at(plan, 1.05, 0.5));
  fireEvent.click(await actionWhen("Anpassen", true));
  fireEvent.pointerMove(plan, { ...at(plan, 3.4, 0.33), pointerId: 1 });
  expect(statusbar).toHaveTextContent("Gebogene Wände lassen sich noch nicht als Ziel wählen.");
  expect(viewportContent(plan)?.preview).toEqual([]);
  fireEvent.click(plan, at(plan, 3.4, 0.33));

  fireEvent.pointerMove(plan, { ...at(plan, 1.05, 0.5), pointerId: 1 });
  expect(statusbar).toHaveTextContent("Eine Wand lässt sich nicht an sich selbst anpassen.");
  fireEvent.click(plan, at(plan, 1.05, 0.5));

  expect(adjustWalls).not.toHaveBeenCalled();
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(statusbar).not.toHaveTextContent("Eine Wand lässt sich nicht");
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-003"]);
});
