import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";

/*
 * Navigation im Grundriss (#86): „Alles zeigen“ als Knopf am Grundriss und mit Pos1,
 * Verschieben mit gehaltener Leertaste und linker Maustaste. Beides greift nicht im
 * Eingabefeld am Zeiger (Tracker) und nicht, solange ein Dialog offen ist.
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

/** Opens Musterhaus; returns the plan of the Erdgeschoss once its tools listen to the keys. */
async function openPlan(backend = musterhausBackend()): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await within(screen.getByRole("banner")).findByRole("button", { name: "Wand" });
  return plan;
}

/** The coordinates the status bar shows for the pointer at (`clientX`, `clientY`). */
function coordinatesAt(plan: HTMLElement, clientX: number, clientY: number): string {
  fireEvent.pointerMove(plan, { clientX, clientY, pointerId: 1 });
  return screen.getByText(/^x .* m · y .* m$/).textContent ?? "";
}

/** Moves the view with the middle button 80 px (0.5 m) to the left. */
function moveView(plan: HTMLElement): void {
  fireEvent.pointerDown(plan, { button: 1, buttons: 4, clientX: 480, clientY: 300, pointerId: 1 });
  fireEvent.pointerMove(plan, { buttons: 4, clientX: 400, clientY: 300, pointerId: 1 });
  fireEvent.pointerUp(plan, { button: 1, clientX: 400, clientY: 300, pointerId: 1 });
}

/** Drags with the primary button from (`fromX`, 305) to (`toX`, 305), as the browser reports it. */
function dragPrimary(plan: HTMLElement, fromX: number, toX: number): void {
  fireEvent.pointerDown(plan, { button: 0, buttons: 1, clientX: fromX, clientY: 305, pointerId: 1 });
  fireEvent.pointerMove(plan, { buttons: 1, clientX: toX, clientY: 305, pointerId: 1 });
  fireEvent.pointerUp(plan, { button: 0, buttons: 0, clientX: toX, clientY: 305, pointerId: 1 });
  fireEvent.click(plan, { button: 0, clientX: toX, clientY: 305 });
}

/** The pointer of the plan, as its canvas shows it: "" normal, "grab" the hand. */
function cursorOf(plan: HTMLElement): string {
  return plan.querySelector("canvas")!.style.cursor;
}

test("the button „Alles zeigen“ at the plan and the key Pos1 show the whole scene in the middle again", async () => {
  const plan = await openPlan();
  expect(coordinatesAt(plan, 400, 300)).toBe("x 2.00 m · y 0.00 m");
  expect(screen.getByRole("button", { name: "Alles zeigen" })).toHaveAttribute(
    "title",
    "Alles zeigen (Pos1)",
  );

  moveView(plan);
  expect(coordinatesAt(plan, 400, 300)).toBe("x 2.50 m · y 0.00 m");
  fireEvent.click(screen.getByRole("button", { name: "Alles zeigen" }));
  expect(coordinatesAt(plan, 400, 300)).toBe("x 2.00 m · y 0.00 m");

  moveView(plan);
  fireEvent.keyDown(window, { key: "Home" });
  expect(coordinatesAt(plan, 400, 300)).toBe("x 2.00 m · y 0.00 m");
});

test("Pos1 in the tracker of the wall tool and with a dialog open shows not all", async () => {
  const plan = await openPlan();
  moveView(plan);

  // The tracker opens with a digit; Pos1 there moves the caret in its field.
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Wand" }));
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.pointerMove(plan, { clientX: 500, clientY: 300, pointerId: 1 });
  fireEvent.keyDown(plan, { key: "3" });
  const length = await screen.findByRole("textbox", { name: "Länge" });
  fireEvent.keyDown(length, { key: "Home" });
  expect(coordinatesAt(plan, 400, 300)).toBe("x 2.50 m · y 0.00 m");
  fireEvent.keyDown(length, { key: "Escape" });
  fireEvent.keyDown(window, { key: "Escape" });

  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Projekt" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Geschosse" }));
  const dialog = screen.getByRole("dialog", { name: "Geschosse" });
  fireEvent.keyDown(dialog, { key: "Home" });
  fireEvent.keyDown(window, { key: "Home" });
  expect(coordinatesAt(plan, 400, 300)).toBe("x 2.50 m · y 0.00 m");
});

test("with Space held a drag over the selection moves the view: the selection stays and no action starts", async () => {
  const plan = await openPlan();
  // On the body of wall-001, 5 px beside its axis.
  fireEvent.click(plan, { clientX: 240, clientY: 305 });
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);

  fireEvent.keyDown(window, { key: " " });
  expect(cursorOf(plan)).toBe("grab");
  fireEvent.pointerDown(plan, { button: 0, buttons: 1, clientX: 240, clientY: 305, pointerId: 1 });
  fireEvent.pointerMove(plan, { buttons: 1, clientX: 320, clientY: 305, pointerId: 1 });
  expect(viewportContent(plan)?.preview).toEqual([]);
  fireEvent.pointerUp(plan, { button: 0, buttons: 0, clientX: 320, clientY: 305, pointerId: 1 });
  fireEvent.click(plan, { button: 0, clientX: 320, clientY: 305 });
  fireEvent.keyUp(window, { key: " " });
  expect(cursorOf(plan)).toBe("");

  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(coordinatesAt(plan, 400, 300)).toBe("x 1.50 m · y 0.00 m");
});

test("with Space held the wall tool sets no point: a drag only moves the view", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Wand" }));

  fireEvent.keyDown(window, { key: " " });
  dragPrimary(plan, 400, 320);
  dragPrimary(plan, 320, 240);
  fireEvent.keyUp(window, { key: " " });

  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(coordinatesAt(plan, 400, 300)).toBe("x 3.00 m · y 0.00 m");
  expect(createWall).not.toHaveBeenCalled();
});

test("Space typed into the tracker is a character there, no hand", async () => {
  const plan = await openPlan();
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Wand" }));
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.pointerMove(plan, { clientX: 500, clientY: 300, pointerId: 1 });
  fireEvent.keyDown(plan, { key: "3" });
  const length = await screen.findByRole("textbox", { name: "Länge" });

  expect(fireEvent.keyDown(length, { key: " " })).toBe(true);
  expect(cursorOf(plan)).toBe("");
  fireEvent.keyUp(length, { key: " " });
  await waitFor(() => expect(screen.getByRole("textbox", { name: "Länge" })).toHaveFocus());
});
