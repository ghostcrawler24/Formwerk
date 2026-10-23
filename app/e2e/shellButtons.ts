/**
 * Where the shell shows the buttons of the offered actions, for the end-to-end tests: the
 * only place they know it (like `tests/shellButtons.ts` for the unit tests). When an action
 * moves, e.g. the reference of „Messen“ into the infobox, only these helpers change.
 */

/** The tools of the floor plan. */
export type ToolName = "Auswahl" | "Wand" | "Messen" | "Markierungsbereich";

/** The input aids of M3.2: snapping, grid and user origin. */
export type SnapName =
  | "Fang"
  | "Raster"
  | "Rasterfang"
  | "Sonderfang"
  | "Benutzerursprung setzen"
  | "Benutzerursprung zurücksetzen";

/**
 * The button of the tool `name` in the toolbar „Werkzeuge“ left of the middle: a symbol,
 * found by its accessible name.
 */
export function toolButton(browser: WebdriverIO.Browser, name: ToolName) {
  return browser.$(`[role="toolbar"][aria-label="Werkzeuge"] button[aria-label="${name}"]`);
}

/**
 * The button of the input aid `name` in the snap palette „Fang-Palette“ below the tools: a
 * symbol, found by its accessible name.
 */
export function snapButton(browser: WebdriverIO.Browser, name: SnapName) {
  return browser.$(`[role="toolbar"][aria-label="Fang-Palette"] button[aria-label="${name}"]`);
}

/**
 * The field „Bezug“ of the tool „Messen“ in the infobox, there while the tool is on: its
 * value, the name of the reference (e.g. „Bezugslinie“), and its button „Bezug
 * weiterschalten“.
 */
export function measureReference(browser: WebdriverIO.Browser) {
  const field =
    '[role="group"][aria-label="Infobox"] .infobox-field:has(> button[aria-label="Bezug weiterschalten"])';
  return { value: browser.$(`${field} > output`), next: browser.$(`${field} > button`) };
}

/**
 * The command `name` as a symbol in the topbar (#207), found by its accessible name: e.g.
 * „Rückgängig“, „Model Commit“, „Löschen“ or the panel switch „Suchen & Auswählen“.
 */
export function commandButton(browser: WebdriverIO.Browser, name: string) {
  return browser.$(`header.shell-topbar button[aria-label="${name}"]`);
}

/** The menus in the title bar at the top of the window (#206). */
export type MenuName = "Projekt" | "Attribute" | "Einstellungen";

/** The title bar at the top of the window, with the menus and the window buttons (#206). */
export function titleBar(browser: WebdriverIO.Browser) {
  return browser.$('[role="group"][aria-label="Titelleiste"]');
}

/** The button of the menu `name` in the title bar. */
export function menuButton(browser: WebdriverIO.Browser, name: MenuName) {
  return titleBar(browser).$(`button[aria-haspopup="menu"]=${name}`);
}

/** Opens the menu `menu` in the title bar and chooses its entry `entry`. */
export async function chooseFromMenu(
  browser: WebdriverIO.Browser,
  menu: MenuName,
  entry: string,
): Promise<void> {
  await menuButton(browser, menu).click();
  await browser.$(`[role="menu"][aria-label="${menu}"]`).$(`button=${entry}`).click();
}
