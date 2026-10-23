import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findToolButton, toolButton } from "./shellButtons";

/*
 * Pipette und Spritze am Zeiger (#199): sobald ein Klick sie auslösen würde, zeigt der Zeiger
 * sie, bei jeder Bewegung und bei jedem Wechsel von Alt/Strg ohne Bewegung. Die Entscheidung
 * ist die des Klicks (#155).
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

/** wall-001 on y = 0 (at y ≈ 522 px) and wall-002 on y = 3 (at y ≈ 78 px), 4 m along x. */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

const ON_WALL = { clientX: 400, clientY: 522 };
const BESIDE = { clientX: 400, clientY: 300 };

async function openPlan(): Promise<HTMLElement> {
  render(<App backend={musterhausBackend()} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

function move(plan: HTMLElement, at: { clientX: number; clientY: number }, keys = {}): void {
  fireEvent.pointerMove(plan, { ...at, pointerId: 1, ...keys });
}

function kind(plan: HTMLElement): string | undefined {
  return viewportContent(plan)?.pointer?.kind;
}

/** Picks up the wall with the Pipette, so that the Spritze has something to give. */
async function pickUp(plan: HTMLElement): Promise<void> {
  fireEvent.click(plan, { ...ON_WALL, altKey: true });
  await waitFor(() => expect(toolButton("Wand")).toHaveAttribute("aria-pressed", "true"));
  fireEvent.click(toolButton("Auswahl"));
}

test("Alt über einer Wand zeigt die Pipette, ohne Alt oder neben der Wand das Fadenkreuz", async () => {
  const plan = await openPlan();

  move(plan, ON_WALL);
  expect(kind(plan)).toBe("crosshair");
  move(plan, ON_WALL, { altKey: true });
  expect(kind(plan)).toBe("eyedropper");
  move(plan, BESIDE, { altKey: true });
  expect(kind(plan)).toBe("crosshair");
});

test("Alt drücken und loslassen ohne Bewegung wechselt den Zeiger", async () => {
  const plan = await openPlan();

  move(plan, ON_WALL);
  fireEvent.keyDown(window, { key: "Alt", altKey: true });
  expect(kind(plan)).toBe("eyedropper");
  fireEvent.keyUp(window, { key: "Alt" });
  expect(kind(plan)).toBe("crosshair");
});

test("Strg+Alt über einer Wand zeigt die Spritze erst, wenn Einstellungen aufgenommen sind", async () => {
  const plan = await openPlan();

  move(plan, ON_WALL, { altKey: true, ctrlKey: true });
  expect(kind(plan)).toBe("crosshair");

  await pickUp(plan);
  move(plan, ON_WALL, { altKey: true, ctrlKey: true });
  expect(kind(plan)).toBe("syringe");
  move(plan, ON_WALL, { altKey: true });
  expect(kind(plan)).toBe("eyedropper");
});

test("im Werkzeug „Wand“ zeigt Alt über einer Wand vor dem ersten Punkt die Pipette", async () => {
  const plan = await openPlan();
  fireEvent.click(toolButton("Wand"));

  move(plan, ON_WALL, { altKey: true });
  expect(kind(plan)).toBe("eyedropper");
  // Once a wall is being drawn, Alt only turns off the snap.
  fireEvent.click(plan, BESIDE);
  move(plan, ON_WALL, { altKey: true });
  expect(kind(plan)).toBe("crosshair");
});
