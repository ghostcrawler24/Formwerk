/**
 * Support of the UI tests for the floor plan (#238): open the project Musterhaus and find
 * the plan, and turn a point in metres into screen coordinates. The size of the viewport
 * (800 × 600 px, `VIEWPORT_SIZE` in `viewportSize.ts`) is set for every test in `setup.ts`, not by the files.
 */

import { fireEvent, render, screen, within } from "@testing-library/react";

import { App } from "../src/App";
import type { BackendClient } from "../src/backend/BackendClient";
import { viewportContent } from "../src/viewport";
import { VIEWPORT_SIZE } from "./viewportSize";

/** A point in the project, in metres. */
export interface Metres {
  readonly x: number;
  readonly y: number;
}

/**
 * Opens the project Musterhaus from the recent projects of `backend` and waits for the
 * floor plan of the Storey `storey` (default „Erdgeschoss“).
 */
export async function openFloorPlan(
  backend: BackendClient,
  storey = "Erdgeschoss",
): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  return screen.findByRole("img", { name: `Grundriss ${storey}` });
}

/**
 * Where the point `point` (metres) lies on the screen, as the `clientX`/`clientY` of a
 * pointer event on `plan`, at the scale the plan shows now. `centre` is the project point in
 * the middle of the view: the plan opens on the middle of its walls, a plan without any on
 * the origin (the default).
 */
export function clientPoint(
  plan: HTMLElement,
  point: Metres,
  centre: Metres = { x: 0, y: 0 },
): { clientX: number; clientY: number } {
  const content = viewportContent(plan);
  if (content === undefined) {
    throw new Error("There is no viewport in this element.");
  }
  const scale = content.pixelsPerMetre;
  return {
    clientX: VIEWPORT_SIZE.width / 2 + scale * (point.x - centre.x),
    clientY: VIEWPORT_SIZE.height / 2 - scale * (point.y - centre.y),
  };
}

/** The button „Darstellung“ at the floor plan (#598). */
export function viewDisplayButton(): HTMLElement {
  return within(screen.getByRole("main")).getByRole("button", { name: /^Darstellung/ });
}

/** What „Darstellung“ at the floor plan folds out; opens it if it is closed. */
export function openViewDisplay(): HTMLElement {
  if (viewDisplayButton().getAttribute("aria-expanded") !== "true") {
    fireEvent.click(viewDisplayButton());
  }
  return screen.getByRole("dialog", { name: "Darstellung" });
}

/** The choice `name` in „Darstellung“ at the floor plan, e.g. „Umbau-Filter“. */
export function choiceAtPlan(name: string): HTMLElement {
  return within(openViewDisplay()).getByRole("combobox", { name });
}
