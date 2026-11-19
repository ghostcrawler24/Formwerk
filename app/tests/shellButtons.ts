/**
 * Where the shell shows the buttons of the offered actions, for the tests: the only place
 * the tests know it. When an action moves (e.g. the input aids into a snap palette, or the
 * reference of „Messen“ into the infobox), only these helpers change.
 *
 * - Tools (`group: "tool"`) stand in the toolbar „Werkzeuge“ left of the middle.
 * - The input aids (`group: "snap"`) stand in the snap palette „Fang-Palette“ below the
 *   tools.
 * - The reference of „Messen“ is the field „Bezug“ of the infobox, only while „Messen“ is
 *   on, with the button „Bezug weiterschalten“.
 * - Commands stay in the topbar (`getByRole("banner")`), which the tests query directly.
 * - The menus „Projekt“, „Attribute“ and „Einstellungen“ stand in the title bar at the top
 *   of the window, beside the window buttons (#206); it is part of the `banner` while a
 *   project is open.
 */

import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect } from "vitest";

import type { TOOLS } from "../src/workspace/ToolRegistry";

/** The tools of the floor plan, by the names of their actions in the Tool Registry. */
export type ToolName = (typeof TOOLS)[number]["action"]["label"];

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

const SNAP_PALETTE = { name: "Fang-Palette" } as const;

/** The button of the input aid `name` in the snap palette; throws if it is not there. */
export function snapButton(name: SnapName): HTMLElement {
  return within(screen.getByRole("toolbar", SNAP_PALETTE)).getByRole("button", { name });
}

/**
 * Waits for the button of the input aid `name` in the snap palette. The user origin is
 * there only once the floor plan offers it.
 */
export async function findSnapButton(name: SnapName): Promise<HTMLElement> {
  return within(await screen.findByRole("toolbar", SNAP_PALETTE)).findByRole("button", { name });
}

/** The button of the input aid `name` in the snap palette, or `null`. */
export function querySnapButton(name: SnapName): HTMLElement | null {
  const palette = screen.queryByRole("toolbar", SNAP_PALETTE);
  return palette === null ? null : within(palette).queryByRole("button", { name });
}

/**
 * Waits until the reference of „Messen“ shows `name` (e.g. „Bezugslinie“) and can be
 * switched on.
 */
export async function expectMeasureReference(name: string): Promise<void> {
  const field = await measureReference();
  await waitFor(() => expect(within(field).getByRole("status")).toHaveTextContent(name));
  expect(within(field).getByRole("button", { name: "Bezug weiterschalten" })).toBeEnabled();
}

/** Switches the reference of „Messen“, which shows `name`, on to the next one. */
export async function switchMeasureReference(name: string): Promise<void> {
  await expectMeasureReference(name);
  const field = await measureReference();
  fireEvent.click(within(field).getByRole("button", { name: "Bezug weiterschalten" }));
}

/** The field „Bezug“ of the infobox, or `null` while it is not there (without „Messen“). */
export function queryMeasureReference(): HTMLElement | null {
  const infobox = screen.queryByRole("group", INFOBOX);
  return infobox === null ? null : within(infobox).queryByRole("group", { name: "Bezug" });
}

const INFOBOX = { name: "Infobox" } as const;

async function measureReference(): Promise<HTMLElement> {
  const infobox = await screen.findByRole("group", INFOBOX);
  return within(infobox).findByRole("group", { name: "Bezug" });
}

/** The menus of the title bar. */
export type MenuName = "Projekt" | "Attribute" | "Einstellungen";

const TITLE_BAR = { name: "Titelleiste" } as const;

/** The title bar at the top of the window (#206); throws if it is not there. */
export function titleBar(): HTMLElement {
  return screen.getByRole("group", TITLE_BAR);
}

/**
 * Opens the menu `menu` in the title bar and chooses its entry `entry`. Waits for the menu,
 * which comes with the actions of the open project.
 */
export async function chooseFromMenu(menu: MenuName, entry: string): Promise<void> {
  fireEvent.click(await within(titleBar()).findByRole("button", { name: menu }));
  fireEvent.click(
    within(screen.getByRole("menu", { name: menu })).getByRole("menuitem", { name: entry }),
  );
}

/**
 * Chooses the tab „Panels“ of the right side (#235), which holds the panels other than the
 * KI-Chat and the Bauteil-Liste; the tab „KI“ is the first one, so shown first. Waits for
 * the side to come.
 */
export async function showOtherPanels(): Promise<void> {
  const right = await screen.findByRole("complementary", { name: "Rechtes Panel" });
  fireEvent.click(await within(right).findByRole("tab", { name: "Panels" }));
}

/**
 * Chooses the tab „Panels“ of the left side (#357), which holds the panels other than the
 * panel Git, like „Ebenen“; the tab „Git“ is the first one, so shown first. Waits for the
 * side to come.
 */
export async function showLeftPanels(): Promise<void> {
  const left = await screen.findByRole("complementary", { name: "Linkes Panel" });
  fireEvent.click(await within(left).findByRole("tab", { name: "Panels" }));
}

/** Chooses the tab „KI“ of the right side (#235), with the KI-Chat and the Bauteil-Liste. */
export async function showAiTab(): Promise<void> {
  const right = await screen.findByRole("complementary", { name: "Rechtes Panel" });
  fireEvent.click(await within(right).findByRole("tab", { name: "KI" }));
}

/** The tabs of the center, without the tabs of the side panels (#235). */
export function centerTabs(): HTMLElement[] {
  return screen
    .getAllByRole("tab")
    .filter((tab) => tab.closest("aside") === null);
}

/** The selected tab of the center, without the tabs of the side panels (#235). */
export function selectedCenterTab(): HTMLElement {
  const selected = centerTabs().filter((tab) => tab.getAttribute("aria-selected") === "true");
  expect(selected).toHaveLength(1);
  return selected[0];
}

/**
 * The group „Methode“ of the infobox, with a symbol button per Konstruktionsmethode (#273);
 * waits for it, as the infobox shows it once the wall tool is on.
 */
export async function findMethodGroup(): Promise<HTMLElement> {
  const infobox = within(screen.getByRole("banner")).getByRole("group", INFOBOX);
  return within(infobox).findByRole("group", { name: "Methode" });
}

/** The group „Methode“ of the infobox, or `null` (e.g. while another tool is on). */
export function queryMethodGroup(): HTMLElement | null {
  const infobox = within(screen.getByRole("banner")).queryByRole("group", INFOBOX);
  return infobox === null ? null : within(infobox).queryByRole("group", { name: "Methode" });
}

/** The button of the method `label` (e.g. „Rechteck“) in the group „Methode“. */
export async function methodButton(label: string): Promise<HTMLElement> {
  return within(await findMethodGroup()).getByRole("button", { name: label });
}

/** Chooses the method `label` in the group „Methode“ of the infobox, as a click does. */
export async function chooseMethod(label: string): Promise<void> {
  fireEvent.click(await methodButton(label));
}

/** Waits until the method `label` is the chosen (pressed) one, and it is the only one. */
export async function expectMethod(label: string): Promise<void> {
  const group = await findMethodGroup();
  await waitFor(() => {
    const pressed = within(group)
      .getAllByRole("button")
      .filter((button) => button.getAttribute("aria-pressed") === "true");
    expect(pressed.map((button) => button.getAttribute("aria-label"))).toEqual([label]);
  });
}
