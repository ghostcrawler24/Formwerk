/**
 * Where the shell shows the buttons of the offered actions, for the tests: the only place
 * the tests know it. When an action moves (e.g. the input aids into a snap palette, or the
 * reference of „Messen“ into the infobox), only these helpers change.
 *
 * - Tools (`group: "tool"`) stand in the toolbar „Werkzeuge“ left of the middle.
 * - The input aids stand in the topbar until M4L gives them a palette of their own.
 * - The reference of „Messen“ is a button „Bezug: …“ in the topbar.
 * - Commands stay in the topbar (`getByRole("banner")`), which the tests query directly.
 */

import { fireEvent, screen, within } from "@testing-library/react";
import { expect } from "vitest";

/** The tools of the floor plan. */
export type ToolName = "Auswahl" | "Wand" | "Messen";

/** The input aids of M3.2: snapping, grid and user origin. */
export type SnapName =
  | "Fang"
  | "Raster"
  | "Rasterfang"
  | "Sonderfang"
  | "Benutzerursprung setzen"
  | "Benutzerursprung zurücksetzen";

const TOOLBAR = { name: "Werkzeuge" } as const;

/** The button of the tool `name` in the toolbar; throws if it is not there. */
export function toolButton(name: ToolName): HTMLElement {
  return within(screen.getByRole("toolbar", TOOLBAR)).getByRole("button", { name });
}

/**
 * Waits for the button of the tool `name` in the toolbar. The toolbar shows a tool only
 * once the floor plan offers it, after the plan itself.
 */
export async function findToolButton(name: ToolName): Promise<HTMLElement> {
  return within(await screen.findByRole("toolbar", TOOLBAR)).findByRole("button", { name });
}

/** The button of the tool `name` in the toolbar, or `null` (e.g. while no floor plan is shown). */
export function queryToolButton(name: ToolName): HTMLElement | null {
  const toolbar = screen.queryByRole("toolbar", TOOLBAR);
  return toolbar === null ? null : within(toolbar).queryByRole("button", { name });
}

/** The button of the input aid `name`; throws if it is not there. */
export function snapButton(name: SnapName): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name });
}

/** Waits for the button of the input aid `name`. */
export function findSnapButton(name: SnapName): Promise<HTMLElement> {
  return within(screen.getByRole("banner")).findByRole("button", { name });
}

/** The button of the input aid `name`, or `null`. */
export function querySnapButton(name: SnapName): HTMLElement | null {
  return within(screen.getByRole("banner")).queryByRole("button", { name });
}

/**
 * Waits until the reference of „Messen“ shows `name` (e.g. „Bezugslinie“) and can be
 * switched on.
 */
export async function expectMeasureReference(name: string): Promise<void> {
  expect(await measureReference(name)).toBeEnabled();
}

/** Switches the reference of „Messen“, which shows `name`, on to the next one. */
export async function switchMeasureReference(name: string): Promise<void> {
  fireEvent.click(await measureReference(name));
}

function measureReference(name: string): Promise<HTMLElement> {
  return within(screen.getByRole("banner")).findByRole("button", { name: `Bezug: ${name}` });
}
