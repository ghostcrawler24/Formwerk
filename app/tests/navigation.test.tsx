import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";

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
async function openPlan(): Promise<HTMLElement> {
  render(<App backend={musterhausBackend()} />);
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

/** Moves the view with the middle button 100 px to the left. */
function moveView(plan: HTMLElement): void {
  fireEvent.pointerDown(plan, { button: 1, buttons: 4, clientX: 500, clientY: 300, pointerId: 1 });
  fireEvent.pointerMove(plan, { buttons: 4, clientX: 400, clientY: 300, pointerId: 1 });
  fireEvent.pointerUp(plan, { button: 1, clientX: 400, clientY: 300, pointerId: 1 });
}

test("the button „Alles zeigen“ at the plan and the key Pos1 show the whole scene in the middle again", async () => {
  const plan = await openPlan();
  expect(coordinatesAt(plan, 400, 300)).toBe("x 2.000 m · y 0.000 m");

  moveView(plan);
  expect(coordinatesAt(plan, 400, 300)).toBe("x 2.625 m · y 0.000 m");
  fireEvent.click(screen.getByRole("button", { name: "Alles zeigen" }));
  expect(coordinatesAt(plan, 400, 300)).toBe("x 2.000 m · y 0.000 m");

  moveView(plan);
  fireEvent.keyDown(window, { key: "Home" });
  expect(coordinatesAt(plan, 400, 300)).toBe("x 2.000 m · y 0.000 m");
});

test("Pos1 in an input field shows not all", async () => {
  const plan = await openPlan();
  const input = document.createElement("input");
  document.body.append(input);

  moveView(plan);
  fireEvent.keyDown(input, { key: "Home" });
  expect(coordinatesAt(plan, 400, 300)).toBe("x 2.625 m · y 0.000 m");
  input.remove();
});

test("with Space held a drag over the selection moves the view: the selection stays and no action starts", async () => {
  const plan = await openPlan();
  // On the body of wall-001, 5 px beside its axis.
  fireEvent.click(plan, { clientX: 240, clientY: 305 });
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);

  fireEvent.keyDown(window, { key: " " });
  fireEvent.pointerDown(plan, { button: 0, buttons: 1, clientX: 240, clientY: 305, pointerId: 1 });
  fireEvent.pointerMove(plan, { buttons: 1, clientX: 340, clientY: 305, pointerId: 1 });
  expect(viewportContent(plan)?.preview).toEqual([]);
  fireEvent.pointerUp(plan, { button: 0, buttons: 0, clientX: 340, clientY: 305, pointerId: 1 });
  fireEvent.click(plan, { button: 0, clientX: 340, clientY: 305 });
  fireEvent.keyUp(window, { key: " " });

  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(coordinatesAt(plan, 400, 300)).toBe("x 1.375 m · y 0.000 m");
});
