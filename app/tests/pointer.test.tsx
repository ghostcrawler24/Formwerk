import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";
import { findToolButton, toolButton } from "./shellButtons";
import { type Metres, clientPoint } from "./planSupport";

/*
 * Der Zeiger im Grundriss (#198): der Grundriss blendet den Systemzeiger aus und zeichnet
 * seinen Zeiger selbst, immer schwarz: Fadenkreuz auf dem gefangenen Punkt oder Mauszeiger.
 * Für Tests beschreibt er ihn als Daten (`content().pointer`: Art, Farbe, Punkt).
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of wall-001 and wall-002, (2, 0). */
const PLAN_CENTRE = { x: 2, y: 0 };

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (2, 0)
 * and wall-002 from (2, 0) to (4, 0). When the plan opens, it shows them in its middle at
 * 160 px per metre: the point (x, y) lies at (400 + 160·(x − 2), 300 − 160·y) px.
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

async function openPlan(backend = musterhausBackend()): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

function move(plan: HTMLElement, point: Metres): void {
  fireEvent.pointerMove(plan, { ...clientPoint(plan, point, PLAN_CENTRE), pointerId: 1 });
}

function pointerOf(plan: HTMLElement) {
  return viewportContent(plan)?.pointer;
}

function systemCursorOf(plan: HTMLElement): string {
  return plan.querySelector("canvas")!.style.cursor;
}

/** Chooses the Zeiger in „Einstellungen › Arbeitsumgebung“ by the option's label and confirms. */
async function chooseWorkEnvironmentPointer(label: string): Promise<void> {
  fireEvent.click(
    within(screen.getByRole("banner")).getByRole("button", { name: "Einstellungen" }),
  );
  fireEvent.click(screen.getByRole("menuitem", { name: "Arbeitsumgebung" }));
  const dialog = await screen.findByRole("dialog", { name: "Arbeitsumgebung" });
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Zeiger" }), {
    target: { value: label === "Mauszeiger" ? "arrow" : "crosshair" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
}

test("over the plan the pointer is a black crosshair at the pointer and the system pointer is hidden", async () => {
  const plan = await openPlan();
  expect(pointerOf(plan)).toBeNull();

  move(plan, { x: 1, y: 0.625 });
  expect(pointerOf(plan)).toMatchObject({ kind: "crosshair", colour: "#000000" });
  expect(pointerOf(plan)?.point?.x).toBeCloseTo(1, 6);
  expect(pointerOf(plan)?.point?.y).toBeCloseTo(0.625, 6);
  expect(systemCursorOf(plan)).toBe("none");
});

test("over a selected wall the pointer stays black", async () => {
  const plan = await openPlan();
  fireEvent.click(plan, clientPoint(plan, { x: 1, y: 0 }, PLAN_CENTRE));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);

  move(plan, { x: 1, y: 0 });
  expect(pointerOf(plan)).toMatchObject({ kind: "crosshair", colour: "#000000" });
});

test("the crosshair sits on the snapped point, not on the raw pointer", async () => {
  const plan = await openPlan();
  fireEvent.click(toolButton("Wand"));

  // 3 px beside the start (0, 0) of wall-001: the end point catches it.
  move(plan, { x: 0.01875, y: -0.01875 });
  const point = pointerOf(plan)?.point;
  expect(point?.x).toBeCloseTo(0, 6);
  expect(point?.y).toBeCloseTo(0, 6);
});

test("the working environment switches between crosshair and arrow at once and calls nothing at the backend", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  move(plan, { x: 1, y: 0.625 });
  const spies = Object.getOwnPropertyNames(MockBackendClient.prototype)
    .filter((name) => name !== "constructor")
    .map((name) => vi.spyOn(backend, name as keyof MockBackendClient));

  await chooseWorkEnvironmentPointer("Mauszeiger");
  expect(pointerOf(plan)).toMatchObject({ kind: "arrow", colour: "#000000" });
  expect(systemCursorOf(plan)).toBe("none");

  await chooseWorkEnvironmentPointer("Fadenkreuz");
  expect(pointerOf(plan)).toMatchObject({ kind: "crosshair" });
  expect(spies.flatMap((spy) => spy.mock.calls)).toEqual([]);
});

test("with Space held the pointer is the hand, and it is none once the pointer leaves the plan", async () => {
  const plan = await openPlan();
  move(plan, { x: 1, y: 0.625 });

  fireEvent.keyDown(window, { key: " " });
  expect(pointerOf(plan)).toMatchObject({ kind: "pan" });
  expect(systemCursorOf(plan)).toBe("grab");
  fireEvent.keyUp(window, { key: " " });
  expect(pointerOf(plan)).toMatchObject({ kind: "crosshair" });

  fireEvent.pointerLeave(plan);
  expect(pointerOf(plan)).toBeNull();
});

/** Opens the tab 3D by its action and gives its view. */
async function openThreeD(): Promise<HTMLElement> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  return screen.findByRole("img", { name: "3D" });
}

test("over the 3D view the pointer is the one of the floor plan: black, as the working environment says, at once (#276)", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  const view = await openThreeD();
  expect(modelViewportContent(view)?.pointer).toBeNull();

  // Pixels of the 3D view, no metres: it has no project point under the pointer.
  fireEvent.pointerMove(view, { pointerId: 1, clientX: 400, clientY: 330 });
  expect(modelViewportContent(view)?.pointer).toEqual({
    kind: "crosshair",
    colour: "#000000",
    point: { x: 400, y: 330 },
  });
  expect(view.querySelector("canvas")!.style.cursor).toBe("none");
  const spies = Object.getOwnPropertyNames(MockBackendClient.prototype)
    .filter((name) => name !== "constructor")
    .map((name) => vi.spyOn(backend, name as keyof MockBackendClient));

  await chooseWorkEnvironmentPointer("Mauszeiger");
  expect(modelViewportContent(view)?.pointer).toEqual({
    kind: "arrow",
    colour: "#000000",
    point: { x: 400, y: 330 },
  });

  await chooseWorkEnvironmentPointer("Fadenkreuz");
  expect(modelViewportContent(view)?.pointer).toMatchObject({ kind: "crosshair" });
  expect(spies.flatMap((spy) => spy.mock.calls)).toEqual([]);
});

test("while a button turns the camera of the 3D view the pointer is the system's hand, and it is none outside the view (#276)", async () => {
  await openPlan();
  const view = await openThreeD();
  fireEvent.pointerMove(view, { pointerId: 1, clientX: 400, clientY: 300 });

  fireEvent.pointerDown(view, { button: 0, buttons: 1, pointerId: 1, clientX: 400, clientY: 300 });
  fireEvent.pointerMove(view, { buttons: 1, pointerId: 1, clientX: 450, clientY: 300 });
  expect(modelViewportContent(view)?.pointer).toMatchObject({ kind: "pan" });
  expect(view.querySelector("canvas")!.style.cursor).toBe("grabbing");
  fireEvent.pointerUp(view, { button: 0, pointerId: 1, clientX: 450, clientY: 300 });
  expect(modelViewportContent(view)?.pointer).toMatchObject({ kind: "crosshair" });

  fireEvent.pointerLeave(view, { pointerId: 1 });
  expect(modelViewportContent(view)?.pointer).toBeNull();
});
